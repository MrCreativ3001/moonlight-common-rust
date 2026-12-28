use std::{
    io::{self, Cursor, Read, Write},
    marker::PhantomData,
    sync::Arc,
};

use crate::{
    Certificate, CryptoSafe, PrivateKey, RsaPkcs1Sha256Provider, Signature, TlsConnection,
    TlsProvider,
};
use bytes::Bytes;
use moonlight_common_types::error::Error;
use rustls_0_23::{
    ALL_VERSIONS, CertificateError, ClientConfig, ClientConnection, DigitallySignedStruct,
    SignatureScheme,
    client::{
        Resumption,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    crypto::{WebPkiSupportedAlgorithms, verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime},
};
use thiserror::Error;

pub trait RustlsConnector: CryptoSafe {
    fn rustls_provider() -> Result<Arc<rustls_0_23::crypto::CryptoProvider>, Error>;
}

#[derive(Debug)]
pub struct RustlsCryptoProvider<T: RustlsConnector + CryptoSafe + 'static> {
    __phantom: PhantomData<T>,
}

impl<T> RustlsCryptoProvider<T>
where
    T: RustlsConnector + CryptoSafe + 'static,
{
    pub const TLS_PROVIDER: &dyn TlsProvider = &TlsImpl::<T> {
        __phantom: PhantomData,
    };
    pub const RSA_PKCS1_SHA256_PROVIDER: &dyn RsaPkcs1Sha256Provider = &RsaPkcs1Sha256Impl::<T> {
        __phantom: PhantomData,
    };
}

#[derive(Debug, Clone, Copy)]
struct TlsImpl<T> {
    __phantom: PhantomData<T>,
}

impl<T> TlsProvider for TlsImpl<T>
where
    T: RustlsConnector,
{
    fn new_client(
        &self,
        server_name: &str,
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        server_certificate: Certificate,
    ) -> Result<Box<dyn TlsConnection>, Error> {
        let tls_provider = T::rustls_provider()?;

        let server_certificate = CertificateDer::from_slice(&server_certificate.der).into_owned();
        let server_verifier = PinnedServerCertVerifier::new(
            server_certificate,
            tls_provider.signature_verification_algorithms,
        );

        let server_name = ServerName::try_from(server_name.to_string())
            .map_err(|err| Error::Other(err.into()))?;

        let client_certificate = CertificateDer::from_slice(&client_certificate.der).into_owned();
        let client_private_key = PrivateKeyDer::try_from(client_private_key.der.as_ref())
            .map_err(|err| Error::InvalidPrivateKey(err.to_string()))?
            .clone_key();

        let mut config = ClientConfig::builder_with_provider(tls_provider)
            .with_protocol_versions(ALL_VERSIONS)
            .map_err(|err| Error::Other(Box::new(err)))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(server_verifier))
            .with_client_auth_cert(vec![client_certificate], client_private_key)
            .map_err(|err| Error::InvalidPrivateKey(err.to_string()))?;

        config.alpn_protocols = vec![b"http/1.1".to_vec()];

        // Disable resumption, Sunshine cannot handle them
        config.resumption = Resumption::disabled();

        let connection = rustls_0_23::ClientConnection::new(Arc::new(config), server_name)
            .expect("failed to create new rustls connection");

        Ok(Box::new(TlsConnectionImpl { inner: connection }))
    }
}

#[derive(Debug)]
struct TlsConnectionImpl {
    inner: ClientConnection,
}

impl TlsConnection for TlsConnectionImpl {
    fn write_plaintext(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        let len = self.inner.writer().write(bytes)?;

        Ok(len)
    }
    fn read_tls(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        let mut bytes = Cursor::new(bytes);
        let len = self.inner.write_tls(&mut bytes)?;

        Ok(len)
    }

    fn write_tls(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        let mut bytes = Cursor::new(bytes);
        let len = self.inner.read_tls(&mut bytes)?;

        self.inner
            .process_new_packets()
            .map_err(|err| Error::Other(err.into()))?;
        Ok(len)
    }
    fn read_plaintext(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        let len = match self.inner.reader().read(bytes) {
            Ok(value) => value,
            Err(err)
                if matches!(
                    err.kind(),
                    // UnexpectedEof is returned when the connection closed without close_notify
                    // -> Sunshine sometimes does this
                    io::ErrorKind::WouldBlock | io::ErrorKind::UnexpectedEof
                ) =>
            {
                0
            }
            Err(err) => return Err(Error::Other(err.into())),
        };

        Ok(len)
    }
}

#[derive(Debug)]
pub struct PinnedServerCertVerifier {
    expected_cert: CertificateDer<'static>,
    supported_algs: WebPkiSupportedAlgorithms,
}

impl PinnedServerCertVerifier {
    pub fn new(
        expected_cert: CertificateDer<'static>,
        supported_algs: WebPkiSupportedAlgorithms,
    ) -> Self {
        Self {
            expected_cert,
            supported_algs,
        }
    }
}

impl ServerCertVerifier for PinnedServerCertVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls_0_23::Error> {
        if end_entity.as_ref() == self.expected_cert.as_ref() {
            Ok(ServerCertVerified::assertion())
        } else {
            Err(rustls_0_23::Error::InvalidCertificate(
                CertificateError::UnknownIssuer,
            ))
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls_0_23::Error> {
        verify_tls12_signature(message, cert, dss, &self.supported_algs)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls_0_23::Error> {
        verify_tls13_signature(message, cert, dss, &self.supported_algs)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.supported_algs.supported_schemes()
    }
}

#[derive(Debug)]
struct RsaPkcs1Sha256Impl<T> {
    __phantom: PhantomData<T>,
}

impl<T> RsaPkcs1Sha256Provider for RsaPkcs1Sha256Impl<T>
where
    T: RustlsConnector,
{
    fn sign_data(&self, private_key: PrivateKey<&[u8]>, data: &[u8]) -> Result<Bytes, Error> {
        let provider = T::rustls_provider()?;

        let signing_key = provider
            .key_provider
            .load_private_key(
                PrivateKeyDer::try_from(private_key.der)
                    .map_err(|err| Error::InvalidPrivateKey(err.to_string()))?
                    .clone_key(),
            )
            .map_err(|err| Error::Other(err.into()))?;

        let signer = signing_key
            .choose_scheme(&[SignatureScheme::RSA_PKCS1_SHA256])
            .ok_or_else(|| {
                Error::Other(
                    "rustls crypto provider doesn't support rsa-pkcs1-sha256 signature scheme"
                        .into(),
                )
            })?;

        let output = signer.sign(data).map_err(|err| Error::Other(err.into()))?;

        Ok(output.into())
    }

    fn verify_signature(
        &self,
        certificate: Certificate<&[u8]>,
        signature: Signature<&[u8]>,
        data: &[u8],
    ) -> Result<(), Error> {
        let provider = T::rustls_provider()?;

        let algorithm = provider
            .signature_verification_algorithms
            .mapping
            .iter()
            .find(|(scheme, _)| *scheme == SignatureScheme::RSA_PKCS1_SHA256)
            .and_then(|(_, algorithm)| algorithm.first())
            .ok_or_else(|| {
                Error::Other(
                    "rustls crypto provider doesn't support rsa-pkcs1-sha256 signature scheme"
                        .into(),
                )
            })?;

        algorithm
            .verify_signature(certificate.der, data, signature.bitstring)
            .map_err(|_| Error::DataVerificationFailed("failed to verify signature"))?;

        Ok(())
    }
}

#[derive(Debug, Error)]
#[error(
    "no rustls backend was found.\nTry specifying a rustls backend by for example enabling the `rustls-ring` feature."
)]
struct NoRustlsBackend;

#[derive(Debug)]
pub struct DefaultRustlsConnector;

impl RustlsConnector for DefaultRustlsConnector {
    fn rustls_provider() -> Result<Arc<rustls_0_23::crypto::CryptoProvider>, Error> {
        rustls_0_23::crypto::CryptoProvider::get_default()
            .cloned()
            .ok_or_else(|| Error::Other(NoRustlsBackend.into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pinned_verifier_accepts_matching_der_and_rejects_mismatch() {
        let expected = CertificateDer::from(vec![0x30, 0x82, 0x01, 0x0a]);
        let other = CertificateDer::from(vec![0x30, 0x82, 0x01, 0x0b]);
        let verifier = PinnedServerCertVerifier::new(
            expected.clone(),
            WebPkiSupportedAlgorithms {
                all: &[],
                mapping: &[],
            },
        );
        let server_name = ServerName::try_from("127.0.0.1".to_string()).unwrap();

        assert!(
            verifier
                .verify_server_cert(&expected, &[], &server_name, &[], UnixTime::now())
                .is_ok()
        );

        let err = verifier
            .verify_server_cert(&other, &[], &server_name, &[], UnixTime::now())
            .unwrap_err();
        assert_eq!(
            err,
            rustls_0_23::Error::InvalidCertificate(CertificateError::UnknownIssuer)
        );
    }
}
