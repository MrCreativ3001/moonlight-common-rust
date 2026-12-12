use std::{marker::PhantomData, str::FromStr};

use bytes::Bytes;
use moonlight_common_crypto::{Certificate, PrivateKey, TlsConnection};
use moonlight_common_types::{
    error::Error,
    http::{ClientInfo, Endpoint, TextResponse},
};
use tracing::{Level, instrument};

use crate::{
    SharedCryptoProvider,
    http::{request::create_request, response::parse_response},
};

#[cfg(test)]
mod tests;

mod request;
mod response;

pub struct HttpsClient<E> {
    tls: Option<Box<dyn TlsConnection>>,
    plaintext_request: Vec<u8>,
    plaintext_response: Vec<u8>,
    disconnected: bool,
    phantom: PhantomData<E>,
}

impl<E> HttpsClient<E>
where
    E: Endpoint,
{
    #[instrument(level = Level::DEBUG, fields(path = E::path()), err)]
    pub fn http(
        hostport: &str,
        client_info: ClientInfo,
        request: E::Request,
    ) -> Result<Self, Error> {
        let plaintext_request = create_request::<E>(false, hostport, client_info, &request)?;

        Ok(Self {
            tls: None,
            plaintext_request,
            plaintext_response: Default::default(),
            disconnected: false,
            phantom: Default::default(),
        })
    }
    #[instrument(level = Level::DEBUG, fields(path = E::path()), err)]
    pub fn https(
        hostport: &str,
        client_info: ClientInfo,
        request: E::Request,
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        server_certificate: Certificate,
        crypto_provider: SharedCryptoProvider,
    ) -> Result<Self, Error> {
        let plaintext_request = create_request::<E>(true, hostport, client_info, &request)?;

        let host = hostport
            .split_once(":")
            .map(|(host, _port)| host)
            .unwrap_or(hostport);

        let tls = crypto_provider.tls_provider.new_client(
            host,
            client_certificate,
            client_private_key,
            server_certificate,
        )?;

        Ok(Self {
            tls: Some(tls),
            plaintext_request,
            plaintext_response: Default::default(),
            disconnected: false,
            phantom: Default::default(),
        })
    }

    #[instrument(level = Level::TRACE, skip_all, fields(len = data.len()))]
    pub fn handle_read(&mut self, data: &[u8]) -> Result<usize, Error> {
        if let Some(tls) = &mut self.tls {
            let mut len = 0;
            loop {
                let add_len = tls.write_tls(&data[len..])?;
                len += add_len;

                // Try to read new plaintext
                const BUFFER_SIZE: usize = 1024;

                let mut buffer = [0; BUFFER_SIZE];
                let plaintext_len = tls.read_plaintext(&mut buffer)?;
                self.plaintext_response
                    .extend_from_slice(&buffer[0..plaintext_len]);

                if plaintext_len == BUFFER_SIZE {
                    continue;
                }

                if add_len == 0 || data.len() == len {
                    break;
                }
            }

            Ok(len)
        } else {
            self.plaintext_response.extend_from_slice(data);
            Ok(data.len())
        }
    }

    #[instrument(level = Level::TRACE, skip_all, ret)]
    pub fn poll_write(&mut self, data: &mut [u8]) -> Result<usize, Error> {
        if let Some(tls) = &mut self.tls {
            let mut len = 0;
            loop {
                // Try to push new plaintext
                if !self.plaintext_request.is_empty() {
                    let plaintext_len = tls.write_plaintext(&self.plaintext_request)?;
                    self.plaintext_request.drain(0..plaintext_len);
                }

                let add_len = tls.read_tls(&mut data[len..])?;
                len += add_len;

                if add_len == 0 {
                    break;
                }
            }

            Ok(len)
        } else {
            let len = usize::min(self.plaintext_request.len(), data.len());

            data[0..len].copy_from_slice(&self.plaintext_request[0..len]);
            self.plaintext_request.drain(0..len);

            Ok(len)
        }
    }

    #[instrument(level = Level::TRACE, skip_all)]
    pub fn handle_disconnect(&mut self) -> Result<(), Error> {
        self.disconnected = true;
        Ok(())
    }
}

impl<E> HttpsClient<E>
where
    E: Endpoint,
    E::Response: TextResponse,
{
    pub fn poll_output_response(&mut self) -> Result<Option<E::Response>, Error> {
        // Try to parse the response
        let response = match parse_response(&self.plaintext_response, self.disconnected)? {
            Some(value) => value,
            None => return Ok(None),
        };

        let text = str::from_utf8(response.body()).map_err(|err| Error::Other(err.into()))?;

        let response = E::Response::from_str(text)?;

        Ok(Some(response))
    }
}

impl<E> HttpsClient<E>
where
    E: Endpoint<Response = Bytes>,
{
    pub fn poll_output_bytes(&mut self) -> Result<Option<E::Response>, Error> {
        // Try to parse the response
        let response = match parse_response(&self.plaintext_response, self.disconnected)? {
            Some(value) => value,
            None => return Ok(None),
        };

        Ok(Some(response.into_body()))
    }
}
