use std::fmt::{self, Debug};

use bytes::Bytes;
use moonlight_common_types::error::Error;
use pem::Pem;
use thiserror::Error;

#[path = "tests.rs"]
#[doc(hidden)]
pub mod __tests;

pub mod disabled;

#[cfg(feature = "rustls_0_23")]
pub mod rustls_0_23;

pub mod random;

pub type SharedCryptoProvider = &'static CryptoProvider;

#[derive(Clone, Copy)]
pub struct CryptoProvider {
    pub aes_128_provider: &'static dyn Aes128Provider,
    pub aes_128_gcm_provider: &'static dyn Aes128GcmProvider,
    pub aes_128_cbc_provider: &'static dyn Aes128CbcProvider,
    pub sha1_provider: &'static dyn Sha1Provider,
    pub sha256_provider: &'static dyn Sha256Provider,
    pub certificate_provider: &'static dyn CertificateProvider,
    pub signature_rsa_pkcs1_sha256_provider: &'static dyn RsaPkcs1Sha256Provider,
    pub tls_provider: &'static dyn TlsProvider,
    pub random_provider: &'static dyn RandomProvider,
}

impl Debug for CryptoProvider {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CryptoProvider").finish_non_exhaustive()
    }
}

pub trait CryptoSafe: Sync + Send + Debug {}
impl<T> CryptoSafe for T where T: Sync + Send + Debug {}

pub trait Aes128Provider: CryptoSafe {
    fn encrypt_aes_128_in_place(&self, key: &[u8], data: &mut [u8]) -> Result<(), Error>;
    fn decrypt_aes_128_in_place(&self, key: &[u8], data: &mut [u8]) -> Result<(), Error>;

    fn encrypt_aes_128(&self, key: &[u8], input: &[u8], output: &mut [u8]) -> Result<(), Error> {
        output[0..input.len()].copy_from_slice(input);

        self.encrypt_aes_128_in_place(key, &mut output[0..input.len()])
    }

    fn decrypt_aes_128(&self, key: &[u8], input: &[u8], output: &mut [u8]) -> Result<(), Error> {
        output[0..input.len()].copy_from_slice(input);

        self.decrypt_aes_128_in_place(key, &mut output[0..input.len()])
    }
}

pub trait Aes128GcmProvider: CryptoSafe {
    fn encrypt_aes_128_gcm_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        tag: &mut [u8],
    ) -> Result<(), Error>;

    fn decrypt_aes_128_gcm_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        tag: &[u8],
    ) -> Result<(), Error>;

    fn encrypt_aes_128_gcm(
        &self,
        key: &[u8],
        iv: &[u8],
        input: &[u8],
        output: &mut [u8],
        tag: &mut [u8],
    ) -> Result<(), Error> {
        output[0..input.len()].copy_from_slice(input);

        self.encrypt_aes_128_gcm_in_place(key, iv, &mut output[0..input.len()], tag)
    }

    fn decrypt_aes_128_gcm(
        &self,
        key: &[u8],
        iv: &[u8],
        input: &[u8],
        tag: &[u8],
        output: &mut [u8],
    ) -> Result<(), Error> {
        output[0..input.len()].copy_from_slice(input);

        self.decrypt_aes_128_gcm_in_place(key, iv, &mut output[0..input.len()], tag)
    }
}

/// AES-CBC with PKCS7 padding
pub trait Aes128CbcProvider: CryptoSafe {
    /// Encrypt using AES-CBC with PKCS7 padding.
    /// Returns number of bytes written after adding padding.
    ///
    /// The buffer must at least have the size returned from [round_to_pkcs7_safe_len](crate::crypto::round_to_pkcs7_safe_len) with the `in_len`.
    fn encrypt_aes_128_cbc_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        in_len: usize,
    ) -> Result<usize, Error>;

    /// Decrypt using AES-CBC with PKCS7 padding.
    /// Returns number of bytes written after unpadding.
    ///
    /// The output buffer must at least have the size returned from [round_to_pkcs7_safe_len](crate::crypto::round_to_pkcs7_safe_len).
    fn decrypt_aes_128_cbc_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
    ) -> Result<usize, Error>;

    /// See [Self::encrypt_aes_128_cbc_in_place]
    fn encrypt_aes_128_cbc(
        &self,
        key: &[u8],
        iv: &[u8],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<usize, Error> {
        output[0..input.len()].copy_from_slice(input);

        self.encrypt_aes_128_cbc_in_place(key, iv, output, input.len())
    }

    /// See [Self::decrypt_aes_128_cbc_in_place]
    fn decrypt_aes_128_cbc(
        &self,
        key: &[u8],
        iv: &[u8],
        input: &[u8],
        output: &mut [u8],
    ) -> Result<usize, Error> {
        output[0..input.len()].copy_from_slice(input);
        output[input.len()..].fill(0);

        self.decrypt_aes_128_cbc_in_place(key, iv, &mut output[0..input.len()])
    }
}

const BLOCK_SIZE: usize = 16;

/// References:
/// - <https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/PlatformCrypto.h#L22>
pub const fn round_to_pkcs7_padded_len(x: usize) -> usize {
    (x.div_ceil(BLOCK_SIZE) + 1) * BLOCK_SIZE
}

pub trait Sha1Provider: CryptoSafe {
    fn sha1(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error>;
}

pub trait Sha256Provider: CryptoSafe {
    fn sha256(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error>;
}

/// A DER-encoded X.509 certificate.
#[derive(Clone, PartialEq)]
pub struct Certificate<Buf = Bytes> {
    pub der: Buf,
}

#[derive(Debug, Error)]
#[error("failed to convert pem into certificate")]
pub struct CertificateFromPemError {
    __priv: (),
}

impl TryFrom<Pem> for Certificate {
    type Error = CertificateFromPemError;

    fn try_from(value: Pem) -> Result<Self, Self::Error> {
        Ok(Self {
            der: value.into_contents().into(),
        })
    }
}

impl<Buf> From<Certificate<Buf>> for Pem
where
    Buf: Into<Vec<u8>>,
{
    fn from(value: Certificate<Buf>) -> Self {
        Self::new("CERTIFICATE", value.der)
    }
}

impl<Buf> Certificate<Buf> {
    pub fn as_ref<T>(&self) -> Certificate<&T>
    where
        Buf: AsRef<T>,
        T: ?Sized,
    {
        Certificate {
            der: self.der.as_ref(),
        }
    }
}

impl Debug for Certificate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Certificate").finish_non_exhaustive()?;
        Ok(())
    }
}

/// A DER-encoded private key.
#[derive(Clone, PartialEq)]
pub struct PrivateKey<Buf = Bytes> {
    pub der: Buf,
}

#[derive(Debug, Error)]
#[error("failed to convert pem into private key")]
pub struct PrivateKeyFromPemError {
    __priv: (),
}

impl TryFrom<Pem> for PrivateKey {
    type Error = CertificateFromPemError;

    fn try_from(value: Pem) -> Result<Self, Self::Error> {
        Ok(Self {
            der: value.into_contents().into(),
        })
    }
}

impl<Buf> From<PrivateKey<Buf>> for Pem
where
    Buf: Into<Vec<u8>>,
{
    fn from(value: PrivateKey<Buf>) -> Self {
        Self::new("PRIVATE KEY", value.der)
    }
}

impl<Buf> PrivateKey<Buf> {
    pub fn as_ref<T>(&self) -> PrivateKey<&T>
    where
        Buf: AsRef<T>,
        T: ?Sized,
    {
        PrivateKey {
            der: self.der.as_ref(),
        }
    }
}

impl Debug for PrivateKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PrivateKey").finish_non_exhaustive()?;
        Ok(())
    }
}

/// A DER-encoded X.509 certificate signature (`signatureValue`).
///
/// Wraps the raw cryptographic signature bytes extracted from the certificate's
#[derive(Debug, Clone, PartialEq)]
pub struct Signature<Buf = Bytes> {
    pub bitstring: Buf,
}

impl<Buf> Signature<Buf> {
    pub fn as_ref<T>(&self) -> Signature<&T>
    where
        Buf: AsRef<T>,
        T: ?Sized,
    {
        Signature {
            bitstring: self.bitstring.as_ref(),
        }
    }
}

pub trait CertificateProvider: CryptoSafe {
    fn generate_new_client_certificate(&self) -> Result<(Certificate, PrivateKey), Error>;

    fn signature(&self, certificate: Certificate) -> Result<Signature, Error>;
}

pub trait RsaPkcs1Sha256Provider: CryptoSafe {
    fn sign_data(&self, private_key: PrivateKey<&[u8]>, data: &[u8]) -> Result<Bytes, Error>;

    /// Returns `Err(Error::DataVerificationFailed)` on error.
    fn verify_signature(
        &self,
        certificate: Certificate<&[u8]>,
        signature: Signature<&[u8]>,
        data: &[u8],
    ) -> Result<(), Error>;
}

pub trait TlsProvider: CryptoSafe {
    fn new_client(
        &self,
        server_name: &str,
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        server_certificate: Certificate,
    ) -> Result<Box<dyn TlsConnection>, Error>;
}

// TODO: also send close notify?
pub trait TlsConnection: Send {
    /// Write tls data that was received
    ///
    /// If bytes is zero it means that the connection was closed.
    fn write_tls(&mut self, bytes: &[u8]) -> Result<usize, Error>;
    /// Read tls data that should be send
    fn read_tls(&mut self, bytes: &mut [u8]) -> Result<usize, Error>;

    fn write_plaintext(&mut self, bytes: &[u8]) -> Result<usize, Error>;
    fn read_plaintext(&mut self, bytes: &mut [u8]) -> Result<usize, Error>;
}

pub trait RandomProvider: CryptoSafe {
    fn random_bytes(&self, output: &mut [u8]) -> Result<(), Error>;
}
