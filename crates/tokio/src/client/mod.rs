use bytes::Bytes;
use moonlight_common_crypto::{Certificate, CryptoProvider, PrivateKey};
use moonlight_common_types::error::Error;

mod request;

struct ClientAuth {
    client_certificate: Certificate,
    client_private_key: PrivateKey,
    server_certificate: Certificate,
}

pub struct MoonlightClient {}

impl MoonlightClient {}
