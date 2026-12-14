use std::{
    io::{Read, Write},
    net::{TcpStream, ToSocketAddrs},
    time::{Duration, Instant},
};

use bytes::Bytes;
use moonlight_common_crypto::SharedCryptoProvider;
use moonlight_common_proto::http::HttpsClient;
use moonlight_common_types::{
    error::Error,
    http::{ClientInfo, Endpoint, TextResponse},
};

use crate::client::ClientAuth;

const RW_BUFFER: usize = 1024;

pub fn make_request_response_text<E>(
    crypto_provider: SharedCryptoProvider,
    client_info: ClientInfo,
    auth: Option<&ClientAuth>,
    hostport: &str,
    request: E::Request,
    timeout: Duration,
) -> Result<E::Response, Error>
where
    E: Endpoint,
    E::Response: TextResponse,
{
    make_request::<E>(
        crypto_provider,
        hostport,
        client_info,
        auth,
        request,
        Instant::now() + timeout,
        |client| client.poll_output_response(),
    )
}

pub fn make_request_response_bytes<E>(
    crypto_provider: SharedCryptoProvider,
    client_info: ClientInfo,
    auth: Option<&ClientAuth>,
    hostport: &str,
    request: E::Request,
    timeout: Duration,
) -> Result<E::Response, Error>
where
    E: Endpoint<Response = Bytes>,
{
    make_request::<E>(
        crypto_provider,
        hostport,
        client_info,
        auth,
        request,
        Instant::now() + timeout,
        |client| client.poll_output_bytes(),
    )
}

fn make_request<E>(
    crypto_provider: SharedCryptoProvider,
    hostport: &str,
    client_info: ClientInfo,
    auth: Option<&ClientAuth>,
    request: E::Request,
    deadline: Instant,
    mut poll_fn: impl FnMut(&mut HttpsClient<E>) -> Result<Option<E::Response>, Error>,
) -> Result<E::Response, Error>
where
    E: Endpoint,
{
    // Connect via Tcp
    let mut addrs = hostport.to_socket_addrs()?;

    let Some(addr) = addrs.next() else {
        return Err(
            std::io::Error::other(format!("failed to resolve hostname {hostport:?}")).into(),
        );
    };

    let timeout = || {
        deadline
            .checked_duration_since(Instant::now())
            .ok_or(Error::ConnectionTimeout)
    };
    let mut stream = TcpStream::connect_timeout(&addr, timeout()?)?;
    drop(addrs);

    // Handle Request
    let mut write_buffer = [0; RW_BUFFER];
    let mut read_stream_start = 0;
    let mut read_buffer = [0; RW_BUFFER];

    let mut client = match auth {
        None => HttpsClient::<E>::http(hostport, client_info, request)?,
        Some(auth) => HttpsClient::<E>::https(
            hostport,
            client_info,
            request,
            auth.client_certificate.clone(),
            auth.client_private_key.clone(),
            auth.server_certificate.clone(),
            crypto_provider,
        )?,
    };

    let err = loop {
        let write_len = client.poll_write(&mut write_buffer)?;

        if write_len > 0 {
            stream.set_write_timeout(Some(timeout()?))?;
            let written = match stream.write(&write_buffer[0..write_len]) {
                Ok(0) => {
                    break std::io::Error::new(
                        std::io::ErrorKind::WriteZero,
                        "failed to write to socket",
                    );
                }
                Ok(len) => len,
                Err(err) => break err,
            };
            assert_eq!(written, write_len);

            if write_len == RW_BUFFER {
                continue;
            }
        }

        if let Some(response) = poll_fn(&mut client)? {
            return Ok(response);
        }

        stream.set_read_timeout(Some(timeout()?))?;
        read_stream_start += match stream.read(&mut read_buffer[read_stream_start..]) {
            Ok(0) => {
                client.handle_disconnect()?;

                break std::io::Error::new(
                    std::io::ErrorKind::UnexpectedEof,
                    "connection closed before response completed",
                );
            }
            Ok(len) => len,
            Err(err) => break err,
        };

        let read_accepted = client.handle_read(&read_buffer[0..read_stream_start])?;

        read_buffer.copy_within(read_accepted..read_stream_start, 0);
        read_stream_start -= read_accepted;
    };

    if let Some(response) = poll_fn(&mut client)? {
        Ok(response)
    } else {
        Err(err.into())
    }
}
