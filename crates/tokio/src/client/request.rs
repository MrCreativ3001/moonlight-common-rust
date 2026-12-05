use bytes::Bytes;
use moonlight_common_proto::{SharedCryptoProvider, http::HttpsClient};
use moonlight_common_types::{
    error::Error,
    http::{ClientInfo, Endpoint, TextResponse},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpStream, lookup_host},
    select,
};

use crate::client::ClientAuth;

#[derive(Debug, thiserror::Error)]
#[error("the authority is missing from the uri")]
struct AuthorityMissing;

const RW_BUFFER: usize = 1024;

async fn make_request_response_text<E>(
    crypto_provider: SharedCryptoProvider,
    client_info: ClientInfo,
    auth: Option<&ClientAuth>,
    hostport: &str,
    request: E::Request,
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
        |client| client.poll_output_response(),
    )
    .await
}

async fn make_request_response_bytes<E>(
    crypto_provider: SharedCryptoProvider,
    client_info: ClientInfo,
    auth: Option<&ClientAuth>,
    hostport: &str,
    request: E::Request,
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
        |client| client.poll_output_bytes(),
    )
    .await
}

async fn make_request<E>(
    crypto_provider: SharedCryptoProvider,
    hostport: &str,
    client_info: ClientInfo,
    auth: Option<&ClientAuth>,
    request: E::Request,
    mut poll_fn: impl FnMut(&mut HttpsClient<E>) -> Result<Option<E::Response>, Error>,
) -> Result<E::Response, Error>
where
    E: Endpoint,
{
    // Connect via Tcp
    let mut addrs = lookup_host(hostport).await?;

    let Some(addr) = addrs.next() else {
        return Err(
            std::io::Error::other(format!("failed to resolve hostname {hostport:?}")).into(),
        );
    };

    let mut stream = TcpStream::connect(addr).await?;
    drop(addrs);

    // Handle Request
    let (mut reader, mut writer) = stream.split();

    let mut read_buffer = [0; RW_BUFFER];

    let mut write_range = 0..0;
    let mut write_buffer = [0; RW_BUFFER];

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
        if write_range.is_empty() {
            let len = client.poll_write(&mut write_buffer)?;
            write_range = 0..len;
        }

        if let Some(response) = poll_fn(&mut client)? {
            return Ok(response);
        }

        select! {
            result = reader.read(&mut read_buffer) => {
                let len = match result {
                    Ok(0) => {
                        break std::io::Error::new(
                            std::io::ErrorKind::UnexpectedEof,
                            "connection closed before response completed",
                        );
                    }
                    Ok(len) => len,
                    Err(err) => break err,
                };

                client.handle_read(&read_buffer[..len])?;
            },

            result = writer.write(&write_buffer[write_range.clone()]),
                if !write_range.is_empty() => {
                let len = match result {
                    Ok(0) => {
                        break std::io::Error::new(
                            std::io::ErrorKind::WriteZero,
                            "failed to write to socket",
                        );
                    }
                    Ok(len) => len,
                    Err(err) => break err,
                };

                write_range = (write_range.start + len)..write_range.end;
            }
        }
    };

    if let Some(response) = poll_fn(&mut client)? {
        Ok(response)
    } else {
        Err(err.into())
    }
}
