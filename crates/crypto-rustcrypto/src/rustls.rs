use std::{
    io::{self, Cursor, Read, Write},
    marker::PhantomData,
    sync::Arc,
};

use moonlight_common_crypto::{Certificate, CryptoSafe, PrivateKey, TlsConnection, TlsProvider};
use moonlight_common_types::error::Error;
use rustls::{
    ALL_VERSIONS, ClientConnection, DigitallySignedStruct, RootCertStore,
    client::{
        Resumption, WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime},
};

pub trait RustlsConnector: CryptoSafe {
    fn rustls_provider() -> Result<Arc<rustls::crypto::CryptoProvider>, Error>;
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

        let mut config = rustls::ClientConfig::builder_with_provider(tls_provider)
            .with_protocol_versions(ALL_VERSIONS)
            .map_err(|err| Error::Other(Box::new(err)))?
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(server_verifier))
            .with_client_auth_cert(vec![client_certificate], client_private_key)
            .map_err(|err| Error::InvalidPrivateKey(err.to_string()))?;

        config.alpn_protocols = vec![b"http/1.1".to_vec()];

        // Disable resumption, Sunshine cannot handle them
        config.resumption = Resumption::disabled();

        let connection = ClientConnection::new(Arc::new(config), server_name)
            .expect("failed to create new rustls connection");

        Ok(Box::new(TlsConnectionImpl { inner: connection }))
    }
}

#[derive(Debug)]
struct TlsConnectionImpl {
    inner: rustls::ClientConnection,
}

impl TlsConnection for TlsConnectionImpl {
    fn write_plaintext(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        let len = self
            .inner
            .writer()
            .write(bytes)
            .map_err(|err| Error::Other(Box::new(err)))?;

        self.inner
            .process_new_packets()
            .map_err(|err| Error::Other(Box::new(err)))?;

        Ok(len)
    }
    fn read_tls(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        let mut bytes = Cursor::new(bytes);
        let len = self
            .inner
            .write_tls(&mut bytes)
            .map_err(|err| Error::Other(Box::new(err)))?;

        Ok(len)
    }

    fn write_tls(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        let mut bytes = Cursor::new(bytes);
        let len = self
            .inner
            .read_tls(&mut bytes)
            .map_err(|err| Error::Other(Box::new(err)))?;

        self.inner
            .process_new_packets()
            .map_err(|err| Error::Other(Box::new(err)))?;
        Ok(len)
    }
    fn read_plaintext(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        let len = match self.inner.reader().read(bytes) {
            Ok(value) => value,
            Err(err) if err.kind() == io::ErrorKind::WouldBlock => 0,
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
    ) -> Result<ServerCertVerified, rustls::Error> {
        match self
            .inner
            .verify_server_cert(_end_entity, _intermediates, _server_name, _ocsp, _now)
        {
            Ok(scv) => Ok(scv),
            Err(rustls::Error::InvalidCertificate(cert_error)) => match cert_error {
                rustls::CertificateError::NotValidForName => Ok(ServerCertVerified::assertion()),
                rustls::CertificateError::NotValidForNameContext { expected, .. }
                    if expected == self.server_name =>
                {
                    Ok(ServerCertVerified::assertion())
                }
                _ => Err(rustls::Error::InvalidCertificate(cert_error)),
            },
            Err(e) => Err(e),
        }
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.inner.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        self.inner.supported_verify_schemes()
    }
}

#[cfg(feature = "rustls-ring")]
pub mod ring {
    pub fn install_default() {
        #[allow(deprecated)]
        ::rustls::crypto::ring::default_provider()
            .install_default()
            .expect("failed to install rustls-ring crypto provider");
    }
}
