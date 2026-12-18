use std::io::{self, Read, Write};

use bytes::Bytes;
use moonlight_common_crypto::{
    Aes128CbcProvider, Aes128GcmProvider, Aes128Provider, Certificate, CertificateProvider,
    CryptoProvider, PrivateKey, RandomProvider, RsaPkcs1Sha256Provider, Sha1Provider,
    Sha256Provider, Signature, TlsConnection, TlsProvider, round_to_pkcs7_padded_len,
};
use moonlight_common_types::error::Error;
use openssl::{
    asn1::Asn1Time,
    error::ErrorStack,
    hash::{Hasher, MessageDigest},
    pkey::PKey,
    rand::rand_priv_bytes,
    rsa::Rsa,
    sign::{Signer, Verifier},
    ssl::{ErrorCode, Ssl, SslContext, SslMethod, SslStream},
    symm::{Cipher, Crypter, Mode},
    x509::{X509, X509Builder, X509NameBuilder, store::X509StoreBuilder},
};
use tracing::trace;

pub const CRYPTO_PROVIDER: CryptoProvider = CryptoProvider {
    aes_128_provider: &Aes128Impl,
    aes_128_gcm_provider: &Aes128GcmImpl,
    aes_128_cbc_provider: &Aes128CbcImpl,
    sha1_provider: &Sha1Impl,
    sha256_provider: &Sha256Impl,
    certificate_provider: &CertificateImpl,
    signature_rsa_pkcs1_sha256_provider: &RsaPkcs1Sha256Impl,
    tls_provider: &TlsImpl,
    random_provider: &RandomImpl,
};

fn err(err: ErrorStack) -> Error {
    Error::Other(err.into())
}

fn crypt_in_place(crypter: &mut Crypter, data: &mut [u8]) -> Result<(), ErrorStack> {
    // multiple of 16, works for block_size 1 or 16
    const BUFFER_SIZE: usize = 2048;

    let mut output = [0u8; BUFFER_SIZE + 16];

    for slice in data.chunks_mut(BUFFER_SIZE) {
        let n = crypter.update(slice, &mut output)?;
        debug_assert_eq!(n, slice.len());

        slice.copy_from_slice(&output[..n]);
    }

    let n = crypter.finalize(&mut output)?;
    debug_assert_eq!(n, 0);

    Ok(())
}

#[derive(Debug)]
struct Aes128Impl;

const ERROR_AES_KEY: &str = "the aes key isn't 16 bytes long";
const ERROR_AES_DATA: &str = "the aes data isn't a multiple of 16 bytes";

impl Aes128Provider for Aes128Impl {
    fn encrypt_aes_128_in_place(&self, key: &[u8], data: &mut [u8]) -> Result<(), Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_KEY));
        }
        if !data.len().is_multiple_of(16) {
            return Err(Error::InvalidBufferSize(ERROR_AES_DATA));
        }

        let mut crypter =
            Crypter::new(Cipher::aes_128_ecb(), Mode::Encrypt, key, None).map_err(err)?;
        crypter.pad(false);
        crypt_in_place(&mut crypter, data).map_err(err)?;

        Ok(())
    }
    fn decrypt_aes_128_in_place(&self, key: &[u8], data: &mut [u8]) -> Result<(), Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_KEY));
        }
        if !data.len().is_multiple_of(16) {
            return Err(Error::InvalidBufferSize(ERROR_AES_DATA));
        }

        let mut crypter =
            Crypter::new(Cipher::aes_128_ecb(), Mode::Decrypt, key, None).map_err(err)?;
        crypter.pad(false);
        crypt_in_place(&mut crypter, data).map_err(err)?;

        Ok(())
    }
}

#[derive(Debug)]
struct Aes128GcmImpl;

const ERROR_AES_GCM_KEY: &str = "the aes gcm key isn't 16 bytes long";
const ERROR_AES_GCM_TAG: &str = "the aes gcm tag isn't 16 bytes long";
const ERROR_AES_GCM_IV: &str = "the aes gcm iv isn't 12 or 16 bytes long";
const ERROR_AES_GCM_TAG_VERIFY: &str = "failed to verify gcm data";

impl Aes128GcmProvider for Aes128GcmImpl {
    fn encrypt_aes_128_gcm_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        tag: &mut [u8],
    ) -> Result<(), Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_KEY));
        }
        if iv.len() != 12 && iv.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_IV));
        }
        if tag.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_TAG));
        }

        let mut crypter =
            Crypter::new(Cipher::aes_128_gcm(), Mode::Encrypt, key, Some(iv)).map_err(err)?;
        crypter.pad(false);

        crypt_in_place(&mut crypter, data).map_err(err)?;

        crypter.get_tag(tag).map_err(err)?;

        Ok(())
    }
    fn decrypt_aes_128_gcm_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        tag: &[u8],
    ) -> Result<(), Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_KEY));
        }
        if iv.len() != 12 && iv.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_IV));
        }
        if tag.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_TAG));
        }

        let mut crypter =
            Crypter::new(Cipher::aes_128_gcm(), Mode::Decrypt, key, Some(iv)).map_err(err)?;
        crypter.pad(false);

        crypter.set_tag(tag).map_err(err)?;

        crypt_in_place(&mut crypter, data)
            .map_err(|_| Error::DataVerificationFailed(ERROR_AES_GCM_TAG_VERIFY))?;

        Ok(())
    }
}

#[derive(Debug)]
struct Aes128CbcImpl;

const ERROR_AES_CBC_KEY: &str = "the aes cbc key isn't 16 bytes long";
const ERROR_AES_CBC_IV: &str = "the aes cbc iv isn't 16 bytes long";
const ERROR_AES_CBC_DATA: &str = "the aes data isn't a multiple of 16 bytes";

impl Aes128CbcProvider for Aes128CbcImpl {
    fn encrypt_aes_128_cbc_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        in_len: usize,
    ) -> Result<usize, Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_CBC_KEY));
        }
        if iv.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_CBC_IV));
        }
        if in_len > data.len() {
            return Err(Error::InvalidBufferSize(ERROR_AES_CBC_DATA));
        }

        let required_padded_len = round_to_pkcs7_padded_len(in_len);
        if data.len() < required_padded_len {
            return Err(Error::InvalidBufferSize(ERROR_AES_CBC_DATA));
        }

        // Add padding
        let padded_len = if in_len.is_multiple_of(16) {
            in_len + 16
        } else {
            in_len.next_multiple_of(16)
        };
        let padding = padded_len - in_len;
        debug_assert_ne!(padding, 0);

        data[in_len..padded_len].fill(padding as u8);

        // Encrypt
        let mut crypter =
            Crypter::new(Cipher::aes_128_cbc(), Mode::Encrypt, key, Some(iv)).map_err(err)?;
        crypter.pad(false);

        crypt_in_place(&mut crypter, &mut data[0..padded_len]).map_err(err)?;

        Ok(padded_len)
    }
    fn decrypt_aes_128_cbc_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
    ) -> Result<usize, Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_CBC_KEY));
        }
        if iv.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_CBC_IV));
        }
        if !data.len().is_multiple_of(16) {
            return Err(Error::InvalidBufferSize(ERROR_AES_CBC_DATA));
        }

        // Decrypt
        let mut crypter =
            Crypter::new(Cipher::aes_128_cbc(), Mode::Decrypt, key, Some(iv)).map_err(err)?;
        crypter.pad(false);

        crypt_in_place(&mut crypter, data).map_err(err)?;

        // Remove padding
        let padding = data.last().unwrap_or(&0);
        let unpadded_len = data.len().saturating_sub(*padding as usize);

        Ok(unpadded_len)
    }
}

#[derive(Debug)]
struct Sha1Impl;

const ERROR_SHA1_OUTPUT: &str = "the output buffer isn't 20 bytes long";

impl Sha1Provider for Sha1Impl {
    fn sha1(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        let digest = MessageDigest::sha1();

        if output.len() != digest.size() {
            return Err(Error::InvalidBufferSize(ERROR_SHA1_OUTPUT));
        }

        let mut hasher = Hasher::new(digest).map_err(err)?;

        hasher.update(data).map_err(err)?;

        let bytes = hasher.finish().map_err(err)?;

        output[0..digest.size()].copy_from_slice(&bytes);

        Ok(())
    }
}

#[derive(Debug)]
struct Sha256Impl;

const ERROR_SHA256_OUTPUT: &str = "the output buffer isn't 32 bytes long";

impl Sha256Provider for Sha256Impl {
    fn sha256(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        let digest = MessageDigest::sha256();

        if output.len() != digest.size() {
            return Err(Error::InvalidBufferSize(ERROR_SHA256_OUTPUT));
        }

        let mut hasher = Hasher::new(digest).map_err(err)?;

        hasher.update(data).map_err(err)?;

        let bytes = hasher.finish().map_err(err)?;

        output[0..digest.size()].copy_from_slice(&bytes);

        Ok(())
    }
}

#[derive(Debug)]
struct CertificateImpl;

impl CertificateProvider for CertificateImpl {
    fn generate_new_client_certificate(&self) -> Result<(Certificate, PrivateKey), Error> {
        let rsa = Rsa::generate(2048).map_err(err)?;
        let key = PKey::from_rsa(rsa).map_err(err)?;

        // Build X.509 Name
        let mut name = X509NameBuilder::new().map_err(err)?;
        name.append_entry_by_text("C", "US").map_err(err)?;
        name.append_entry_by_text("ST", "CA").map_err(err)?;
        name.append_entry_by_text("L", "San Francisco")
            .map_err(err)?;
        name.append_entry_by_text("O", "Example Corp")
            .map_err(err)?;
        name.append_entry_by_text("CN", "example.com")
            .map_err(err)?;
        let name = name.build();

        // Build certificate
        let mut builder = X509Builder::new().map_err(err)?;
        builder.set_version(2).map_err(err)?; // X509 v3
        builder.set_subject_name(&name).map_err(err)?;
        builder.set_issuer_name(&name).map_err(err)?;
        builder.set_pubkey(&key).map_err(err)?;
        builder
            .set_not_before(Asn1Time::days_from_now(0).map_err(err)?.as_ref())
            .map_err(err)?;
        builder
            .set_not_after(Asn1Time::days_from_now(365).map_err(err)?.as_ref())
            .map_err(err)?;
        builder.sign(&key, MessageDigest::sha256()).map_err(err)?;
        let certificate = builder.build();

        Ok((
            // We're trusting openssl to give us correct values
            #[allow(clippy::unwrap_used)]
            Certificate {
                der: certificate.to_der().unwrap().into(),
            },
            #[allow(clippy::unwrap_used)]
            PrivateKey {
                der: key.private_key_to_der().unwrap().into(),
            },
        ))
    }

    fn signature(&self, certificate: Certificate) -> Result<Signature, Error> {
        let certificate = X509::from_der(&certificate.der)
            .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        let bitstring = Bytes::copy_from_slice(certificate.signature().as_slice());
        Ok(Signature { bitstring })
    }
}

#[derive(Debug)]
struct RsaPkcs1Sha256Impl;

impl RsaPkcs1Sha256Provider for RsaPkcs1Sha256Impl {
    fn sign_data(&self, private_key: PrivateKey<&[u8]>, data: &[u8]) -> Result<Bytes, Error> {
        let private_key = PKey::private_key_from_der(private_key.der)
            .map_err(|err| Error::InvalidPrivateKey(err.to_string()))?;

        let mut signer = Signer::new(MessageDigest::sha256(), &private_key).map_err(err)?;

        signer.update(data).map_err(err)?;
        let vec = signer.sign_to_vec().map_err(err)?;

        Ok(vec.into())
    }

    fn verify_signature(
        &self,
        certificate: Certificate<&[u8]>,
        signature: Signature<&[u8]>,
        data: &[u8],
    ) -> Result<(), Error> {
        let public_key = PKey::public_key_from_der(certificate.der)
            .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        let mut verifier = Verifier::new(MessageDigest::sha256(), &public_key).map_err(err)?;
        verifier.update(data).map_err(err)?;
        if let Err(err) = verifier.verify(signature.bitstring) {
            trace!(error = %err, "failed to verify data");
            Err(Error::DataVerificationFailed(
                "failed to verify data with certificate",
            ))
        } else {
            Ok(())
        }
    }
}

#[derive(Debug)]
struct TlsImpl;

impl TlsProvider for TlsImpl {
    fn new_client(
        &self,
        server_name: &str,
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        server_certificate: Certificate,
    ) -> Result<Box<dyn TlsConnection>, Error> {
        let client_certificate = X509::from_der(&client_certificate.der)
            .map_err(|err| Error::InvalidCertificate(err.to_string()))?;
        let client_private_key = PKey::private_key_from_der(&client_private_key.der)
            .map_err(|err| Error::InvalidPrivateKey(err.to_string()))?;
        let server_certificate = X509::from_der(&server_certificate.der)
            .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        let mut context = SslContext::builder(SslMethod::tls_client()).map_err(err)?;

        // Set Client Certificate and Private Key
        context.set_certificate(&client_certificate).map_err(err)?;
        context.set_private_key(&client_private_key).map_err(err)?;

        // Set Server Certificate
        let mut cert_store = X509StoreBuilder::new().map_err(err)?;
        cert_store.add_cert(server_certificate).map_err(err)?;
        let cert_store = cert_store.build();

        context.set_cert_store(cert_store);

        let context = context.build();
        let mut ssl = Ssl::new(&context).map_err(err)?;

        // Set SNI
        ssl.set_hostname(server_name).map_err(err)?;

        let stream = SslStream::new(ssl, ReadWriteStream::default()).map_err(err)?;

        Ok(Box::new(TlsConnectionImpl {
            connected: false,
            stream,
        }))
    }
}

#[derive(Debug, Default)]
struct ReadWriteStream {
    written_to: Vec<u8>,
    read_from: Vec<u8>,
    closed: bool,
}

impl Write for ReadWriteStream {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.written_to.extend(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

impl Read for ReadWriteStream {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let len = usize::min(buf.len(), self.read_from.len());
        buf[0..len].copy_from_slice(&self.read_from[0..len]);

        self.read_from.drain(0..len);

        if self.closed && self.read_from.is_empty() {
            return Ok(0);
        } else if len == 0 {
            return Err(io::ErrorKind::WouldBlock.into());
        }

        Ok(len)
    }
}

struct TlsConnectionImpl {
    connected: bool,
    stream: SslStream<ReadWriteStream>,
}

fn ssl_res<T>(result: Result<T, openssl::ssl::Error>) -> Result<Option<T>, Error> {
    match result.map_err(openssl::ssl::Error::into_io_error) {
        Ok(value) => Ok(Some(value)),
        Err(Ok(err)) => {
            debug_assert_eq!(
                err.kind(),
                io::ErrorKind::WouldBlock,
                "got unknown io error: {err}"
            );

            Ok(None)
        }
        Err(Err(err)) if matches!(err.code(), ErrorCode::WANT_READ | ErrorCode::WANT_WRITE) => {
            Ok(None)
        }
        Err(Err(err)) => Err(Error::Other(err.into())),
    }
}

impl TlsConnectionImpl {
    fn do_handshake(&mut self) -> Result<bool, Error> {
        if self.connected {
            return Ok(true);
        }

        match ssl_res(self.stream.connect())? {
            Some(_) => Ok(true),
            None => Ok(false),
        }
    }
}

impl TlsConnection for TlsConnectionImpl {
    fn write_tls(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        let stream = self.stream.get_mut();

        stream.read_from.extend_from_slice(bytes);

        Ok(bytes.len())
    }
    fn read_plaintext(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        if !self.do_handshake()? {
            return Ok(0);
        }

        let written = ssl_res(self.stream.ssl_read(bytes))?.unwrap_or(0);

        Ok(written)
    }

    fn write_plaintext(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        if !self.do_handshake()? {
            return Ok(0);
        }

        let written = ssl_res(self.stream.ssl_write(bytes))?.unwrap_or(0);

        Ok(written)
    }
    fn read_tls(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        let stream = self.stream.get_mut();

        let len = usize::min(stream.written_to.len(), bytes.len());
        bytes[0..len].copy_from_slice(&stream.written_to[0..len]);
        stream.written_to.drain(0..len);

        Ok(len)
    }
}

#[derive(Debug)]
struct RandomImpl;

impl RandomProvider for RandomImpl {
    fn random_bytes(&self, output: &mut [u8]) -> Result<(), Error> {
        rand_priv_bytes(output).map_err(err)?;

        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use moonlight_common_crypto::generate_crypto_tests;

    use crate::CRYPTO_PROVIDER;

    generate_crypto_tests!(CRYPTO_PROVIDER);
}
