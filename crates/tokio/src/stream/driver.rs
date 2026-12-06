use std::{
    future::poll_fn,
    io,
    net::{Ipv4Addr, Ipv6Addr, SocketAddr},
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use moonlight_common_proto::stream::runtime::{Receive, Transmit, UdpStream};
use moonlight_common_types::{Instant as SansInstant, error::Error};
use pin_project_lite::pin_project;
use socket2::{Domain, Protocol, SockAddr, Socket, Type};
use tokio::{
    io::ReadBuf,
    net::UdpSocket,
    spawn,
    sync::mpsc::{self, Receiver},
    task::JoinHandle,
    time::{Instant, Sleep, sleep_until},
};
use tracing::{Instrument, debug, debug_span, trace_span, warn};

#[cfg(test)]
#[path = "driver_tests.rs"]
mod tests;

pub struct StreamDriver<Stream> {
    name: &'static str,
    pub(crate) base_time: Instant,
    pub(crate) inner: Stream,
    pub(crate) socket: UdpSocket,
    pub(crate) transmit: Option<Transmit>,
    pub(crate) recv_buffer: Vec<u8>,
}

impl<Stream> StreamDriver<Stream>
where
    Stream: UdpStream,
{
    pub async fn new(
        name: &'static str,
        base_time: Instant,
        stream: Stream,
    ) -> Result<Self, Error> {
        let socket = new_udp_socket(false, stream.recv_buffer_hint())?;

        socket.set_nonblocking(true)?;
        let socket = UdpSocket::from_std(socket)?;

        Ok(Self {
            name,
            base_time,
            inner: stream,
            socket,
            transmit: None,
            recv_buffer: vec![0; 4096],
        })
    }

    pub fn drive(&mut self) -> impl Future<Output = Result<Stream::Event, Error>> + '_ {
        let deadline = self
            .inner
            .poll_timeout()
            .map(|x| x.to_std(self.base_time.into_std()).into())
            .unwrap_or_else(|| Instant::now() + Duration::from_secs(1));

        let span_name = self.name;
        DriveFuture {
            driver: self,
            old_deadline: deadline,
            sleep: sleep_until(deadline),
        }
        .instrument(debug_span!("{}", span_name))
    }

    pub fn stream(&self) -> &Stream {
        &self.inner
    }
    pub fn stream_mut(&mut self) -> &mut Stream {
        &mut self.inner
    }
}

pin_project! {
    pub struct DriveFuture<'a, Stream> {
        driver: &'a mut StreamDriver<Stream>,
        old_deadline: Instant,
        #[pin]
        sleep: Sleep,
    }
}

/// The maximum amount of time the drive loop is allowed to loop
const MAX_LOOP: usize = 300;

impl<'a, Stream> Future for DriveFuture<'a, Stream>
where
    Stream: UdpStream,
{
    type Output = Result<Stream::Event, Error>;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Self::Output> {
        let mut this = self.project();
        let mut loops = 0;

        loop {
            if loops > MAX_LOOP {
                warn!(
                    "tokio driver looped more than {MAX_LOOP} times. This hints at a performance issue or a bug!"
                );
                break;
            }
            loops += 1;

            // -- Write
            // Try to get next packet and write
            if this.driver.transmit.is_none()
                && let Some(new_transmit) = this.driver.inner.poll_transmit()
            {
                this.driver.transmit = Some(new_transmit);
            }

            // Try to write the available packet
            #[allow(clippy::collapsible_if)]
            if let Some(transmit) = this.driver.transmit.as_mut() {
                if this.driver.socket.poll_send_ready(cx).is_ready() {
                    loop {
                        // Try to write
                        match this
                            .driver
                            .socket
                            .try_send_to(&transmit.data, transmit.destination)
                        {
                            Ok(_) => {
                                // fallthrough
                            }
                            Err(err) if matches!(err.kind(), io::ErrorKind::WouldBlock) => {
                                // We cannot send anymore
                                break;
                            }
                            Err(err) => return Poll::Ready(Err(err.into())),
                        }

                        if let Some(new_transmit) = this.driver.inner.poll_transmit() {
                            // Try to get next packet and write
                            *transmit = new_transmit;
                        } else {
                            // No next packet, remove it
                            this.driver.transmit.take();
                            break;
                        }
                    }
                }
            }

            // Deliver queued events before another receive or timeout can fail
            if let Some(event) = this.driver.inner.poll_event() {
                return Poll::Ready(Ok(event));
            }

            // -- Read
            let mut recv_buffer = ReadBuf::new(&mut this.driver.recv_buffer);
            match this.driver.socket.poll_recv_from(cx, &mut recv_buffer) {
                Poll::Ready(Ok(addr)) => {
                    this.driver.inner.handle_receive(
                        SansInstant::from_std(this.driver.base_time.into_std()),
                        Receive {
                            source: addr,
                            data: recv_buffer.filled(),
                        },
                    )?;
                    // Flush any response and deliver events before reading again.
                    continue;
                }
                Poll::Ready(Err(err)) => return Poll::Ready(Err(err.into())),
                Poll::Pending => {}
            }

            // -- Timeout
            let deadline = this
                .driver
                .inner
                .poll_timeout()
                .map(|x| x.to_std(this.driver.base_time.into_std()).into());

            if let Some(deadline) = deadline {
                // Set new timeout if needed
                if *this.old_deadline != deadline {
                    *this.old_deadline = deadline;
                    this.sleep.as_mut().reset(deadline);
                }

                // Poll Timeout
                if this.sleep.as_mut().poll(cx).is_ready() {
                    this.driver
                        .inner
                        .handle_timeout(SansInstant::from_std(this.driver.base_time.into_std()))?;

                    continue;
                }
            }

            break;
        }

        if let Some(event) = this.driver.inner.poll_event() {
            return Poll::Ready(Ok(event));
        }

        Poll::Pending
    }
}

const RCV_BUFFER_SIZE_MIN: usize = 32767;
const RCV_BUFFER_SIZE_STEP: usize = 16384;

pub fn new_udp_socket(
    ipv6: bool,
    recv_buffer_size: Option<usize>,
) -> io::Result<std::net::UdpSocket> {
    let domain = if ipv6 { Domain::IPV6 } else { Domain::IPV4 };

    let socket = Socket::new(domain, Type::DGRAM, Some(Protocol::UDP))?;

    // Try to set the recv buffer size
    // https://github.com/moonlight-stream/moonlight-common-c/blob/e41355ea01670fd4c830b384009d31dd0339a705/src/PlatformSockets.c#L365-L404
    if let Some(mut buffer_size) = recv_buffer_size {
        loop {
            match socket.set_recv_buffer_size(buffer_size) {
                Ok(()) => {
                    debug!(requested = buffer_size, "selected receive buffer size");
                    break;
                }

                Err(err) if buffer_size <= RCV_BUFFER_SIZE_MIN => {
                    warn!(
                        requested = buffer_size,
                        error = %err,
                        "unable to set receive buffer size"
                    );
                    break;
                }

                Err(_)
                    if buffer_size.saturating_sub(RCV_BUFFER_SIZE_STEP) <= RCV_BUFFER_SIZE_MIN =>
                {
                    // Last: try the minimum.
                    buffer_size = RCV_BUFFER_SIZE_MIN;
                }

                Err(_) => {
                    buffer_size -= RCV_BUFFER_SIZE_STEP;
                }
            }
        }
    }

    if ipv6 {
        socket.bind(&SockAddr::from(SocketAddr::new(
            Ipv6Addr::UNSPECIFIED.into(), // equivalent to [::] or "0:0:0:0:0:0:0:0"
            0,
        )))?;
    } else {
        socket.bind(&SockAddr::from(SocketAddr::new(
            Ipv4Addr::UNSPECIFIED.into(),
            0,
        )))?;
    }

    Ok(socket.into())
}

pub struct RemoteStreamDriver<Stream>
where
    Stream: UdpStream,
{
    receiver: Receiver<Result<Stream::Event, Error>>,
    handle: JoinHandle<()>,
}

impl<Stream> RemoteStreamDriver<Stream>
where
    Stream: UdpStream + 'static,
{
    pub async fn new(name: &'static str, base_time: Instant, stream: Stream) -> Result<Self, Error>
    where
        Stream: Send,
        Stream::Event: Send,
    {
        let mut stream = StreamDriver::new(name, base_time, stream).await?;

        let (sender, receiver) = mpsc::channel(20);

        let handle = spawn(
            async move {
                loop {
                    match stream.drive().await {
                        Ok(value) => match sender.send(Ok(value)).await {
                            Ok(_) => {}
                            Err(_) => {
                                warn!("failed to send event to main thread");
                                break;
                            }
                        },
                        Err(err) => {
                            let _ = sender.send(Err(err)).await;
                            break;
                        }
                    }
                }
            }
            .instrument(trace_span!("remote driver: {name}")),
        );

        Ok(Self { receiver, handle })
    }

    pub async fn drive(&mut self) -> Result<Stream::Event, Error> {
        match self.receiver.recv().await {
            None => {
                let result = poll_fn(|cx| match Pin::new(&mut self.handle).poll(cx) {
                    Poll::Ready(res) => Poll::Ready(Some(res)),
                    Poll::Pending => Poll::Ready(None),
                })
                .await;

                match result {
                    Some(Err(err)) => Err(Error::ThreadPanic(err.to_string())),
                    Some(_) | None => Err(Error::Other(
                        "failed to poll remote driver because the remote task closed the sender"
                            .to_string()
                            .into(),
                    )),
                }
            }
            Some(value) => value,
        }
    }
}

impl<Stream> Drop for RemoteStreamDriver<Stream>
where
    Stream: UdpStream,
{
    fn drop(&mut self) {
        self.handle.abort();
    }
}
