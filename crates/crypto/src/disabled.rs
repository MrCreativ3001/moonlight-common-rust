use bytes::Bytes;
use moonlight_common_types::error::Error;
use thiserror::Error;

use crate::{
    Aes128CbcProvider, Aes128GcmProvider, Aes128Provider, Certificate, CertificateProvider,
    CryptoProvider, PrivateKey, RandomProvider, RsaPkcs1Sha256Provider, Sha1Provider,
    Sha256Provider, Signature, TlsConnection, TlsProvider,
};

#[derive(Debug, Error)]
#[error("the cryptography operations have been disabled")]
struct CryptoProviderDisabledError;

impl From<CryptoProviderDisabledError> for Error {
    fn from(value: CryptoProviderDisabledError) -> Self {
        Self::Other(value.into())
    }
}

fn err<T>() -> Result<T, Error> {
    Err(CryptoProviderDisabledError.into())
}

pub const CRYPTO_PROVIDER_DISABLED: CryptoProvider = CryptoProvider {
    aes_128_provider: &DisabledProvider,
    aes_128_gcm_provider: &DisabledProvider,
    aes_128_cbc_provider: &DisabledProvider,
    sha1_provider: &DisabledProvider,
    sha256_provider: &DisabledProvider,
    certificate_provider: &DisabledProvider,
    signature_rsa_pkcs1_sha256_provider: &DisabledProvider,
    tls_provider: &DisabledProvider,
    random_provider: &DisabledProvider,
};

#[derive(Debug, Clone, Copy)]
struct DisabledProvider;

impl Aes128Provider for DisabledProvider {
    fn decrypt_aes_128_in_place(&self, _key: &[u8], _data: &mut [u8]) -> Result<(), Error> {
        err()
    }
    fn encrypt_aes_128_in_place(&self, _key: &[u8], _data: &mut [u8]) -> Result<(), Error> {
        err()
    }
}

impl Aes128GcmProvider for DisabledProvider {
    fn encrypt_aes_128_gcm_in_place(
        &self,
        _key: &[u8],
        _iv: &[u8],
        _data: &mut [u8],
        _tag: &mut [u8],
    ) -> Result<(), Error> {
        err()
    }
    fn decrypt_aes_128_gcm_in_place(
        &self,
        _key: &[u8],
        _iv: &[u8],
        _data: &mut [u8],
        _tag: &[u8],
    ) -> Result<(), Error> {
        err()
    }
}

impl Aes128CbcProvider for DisabledProvider {
    fn encrypt_aes_128_cbc_in_place(
        &self,
        _key: &[u8],
        _iv: &[u8],
        _data: &mut [u8],
        _in_len: usize,
    ) -> Result<usize, Error> {
        err()
    }
    fn decrypt_aes_128_cbc_in_place(
        &self,
        _key: &[u8],
        _iv: &[u8],
        _data: &mut [u8],
    ) -> Result<usize, Error> {
        err()
    }
}

impl Sha1Provider for DisabledProvider {
    fn sha1(&self, _data: &[u8], _output: &mut [u8]) -> Result<(), Error> {
        err()
    }
}

impl Sha256Provider for DisabledProvider {
    fn sha256(&self, _data: &[u8], _output: &mut [u8]) -> Result<(), Error> {
        err()
    }
}

impl CertificateProvider for DisabledProvider {
    fn generate_new_client_certificate(&self) -> Result<(Certificate, PrivateKey), Error> {
        err()
    }

    fn signature(&self, _certificate: Certificate) -> Result<Signature, Error> {
        err()
    }
}

impl RsaPkcs1Sha256Provider for DisabledProvider {
    fn sign_data(&self, _private_key: PrivateKey<&[u8]>, _data: &[u8]) -> Result<Bytes, Error> {
        err()
    }

    fn verify_signature(
        &self,
        _certificate: Certificate<&[u8]>,
        _signature: Signature<&[u8]>,
        _data: &[u8],
    ) -> Result<(), Error> {
        err()
    }
}

impl TlsProvider for DisabledProvider {
    fn new_client(
        &self,
        _server_name: &str,
        _client_certificate: Certificate,
        _client_private_key: PrivateKey,
        _server_certificate: Certificate,
    ) -> Result<Box<dyn TlsConnection>, Error> {
        err()
    }
}

impl RandomProvider for DisabledProvider {
    fn random_bytes(&self, _output: &mut [u8]) -> Result<(), Error> {
        err()
    }
}
