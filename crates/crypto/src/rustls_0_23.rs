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
    ALL_VERSIONS, ClientConfig, ClientConnection, DigitallySignedStruct, RootCertStore,
    SignatureScheme,
    client::{
        Resumption, WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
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

        let mut cert_store = RootCertStore::empty();

        let server_certificate = CertificateDer::from_slice(&server_certificate.der).into_owned();
        cert_store
            .add(server_certificate)
            .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        let server_verifier =
            WebPkiServerVerifier::builder_with_provider(Arc::new(cert_store), tls_provider.clone())
                .allow_unknown_revocation_status()
                .build()
                .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        let server_name = ServerName::try_from(server_name.to_string())
            .map_err(|err| Error::Other(err.into()))?;
        let server_verifier = NoServerNameVerification::new(server_verifier, server_name.clone());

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
pub struct NoServerNameVerification {
    inner: Arc<WebPkiServerVerifier>,
    server_name: ServerName<'static>,
}

impl NoServerNameVerification {
    pub fn new(inner: Arc<WebPkiServerVerifier>, server_name: ServerName<'static>) -> Self {
        Self { inner, server_name }
    }
}

impl ServerCertVerifier for NoServerNameVerification {
    fn verify_server_cert(
        &self,
        _end_entity: &CertificateDer<'_>,
        _intermediates: &[CertificateDer<'_>],
        _server_name: &ServerName<'_>,
        _ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls_0_23::Error> {
        match self
            .inner
            .verify_server_cert(_end_entity, _intermediates, _server_name, _ocsp, _now)
        {
            Ok(scv) => Ok(scv),
            Err(rustls_0_23::Error::InvalidCertificate(cert_error)) => match cert_error {
                rustls_0_23::CertificateError::NotValidForName => {
                    Ok(ServerCertVerified::assertion())
                }
                rustls_0_23::CertificateError::NotValidForNameContext { expected, .. }
                    if expected == self.server_name =>
                {
                    Ok(ServerCertVerified::assertion())
                }
                _ => Err(rustls_0_23::Error::InvalidCertificate(cert_error)),
            },
            Err(e) => Err(e),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls_0_23::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls_0_23::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls_0_23::SignatureScheme> {
        self.inner.supported_verify_schemes()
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
