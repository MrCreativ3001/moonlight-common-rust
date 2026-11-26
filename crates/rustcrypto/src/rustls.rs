use std::{
    io::{Cursor, Read, Write},
    marker::PhantomData,
    net::{IpAddr, Ipv4Addr},
    sync::Arc,
};

use bytes::Bytes;
use der::{Decode, Encode};
use moonlight_common_crypto::{
    Certificate, CryptoSafe, PrivateKey, Signature, SignatureProvider, TlsConnection, TlsProvider,
};
use moonlight_common_types::error::Error;
use pkcs8::DecodePrivateKey;
use rsa::{
    RsaPrivateKey, RsaPublicKey,
    pkcs1v15::{SigningKey, VerifyingKey},
};
use rustls::{
    ALL_VERSIONS, ClientConnection, DigitallySignedStruct, RootCertStore,
    client::{
        Resumption, WebPkiServerVerifier,
        danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    },
    pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime},
};
use sha2::Sha256;
use signature::{Signer, Verifier};
use spki::DecodePublicKey;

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
    pub const SIGNATURE_PROVIDER: &dyn SignatureProvider = &SignatureImpl::<T> {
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
        let mut cert_store = RootCertStore::empty();

        let server_certificate = CertificateDer::from_slice(&server_certificate.der).into_owned();
        cert_store.add(server_certificate).unwrap();

        let server_verifier = WebPkiServerVerifier::builder(Arc::new(cert_store))
            .allow_unknown_revocation_status()
            .build()
            .unwrap();

        // TODO: use server name
        let server_name = ServerName::IpAddress(IpAddr::V4(Ipv4Addr::new(0, 0, 0, 0)).into());
        let server_verifier = NoServerNameVerification::new(server_verifier, server_name.clone());

        let client_certificate = CertificateDer::from_slice(&client_certificate.der).into_owned();
        let client_private_key = PrivateKeyDer::try_from(client_private_key.der.as_ref())
            .unwrap()
            .clone_key();

        let mut config = rustls::ClientConfig::builder_with_provider(T::rustls_provider()?)
            .with_protocol_versions(ALL_VERSIONS)
            .unwrap()
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(server_verifier))
            .with_client_auth_cert(vec![client_certificate], client_private_key)
            .unwrap();

        // Disable resumption, Sunshine cannot handle them
        config.resumption = Resumption::disabled();

        let connection = ClientConnection::new(Arc::new(config), server_name).unwrap();

        Ok(Box::new(TlsConnectionImpl { inner: connection }))
    }
}

#[derive(Debug)]
struct TlsConnectionImpl {
    inner: rustls::ClientConnection,
}

impl TlsConnection for TlsConnectionImpl {
    fn write_plaintext(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        let len = self.inner.writer().write(&bytes).unwrap();
        Ok(len)
    }
    fn read_tls(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        let mut bytes = Cursor::new(bytes);
        let len = self.inner.write_tls(&mut bytes).unwrap();
        Ok(len)
    }

    fn write_tls(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        let mut bytes = Cursor::new(bytes);
        let len = self.inner.read_tls(&mut bytes).unwrap();
        Ok(len)
    }
    fn read_plaintext(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        let len = self.inner.reader().read(bytes).unwrap();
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

#[derive(Debug, Clone, Copy)]
struct SignatureImpl<T> {
    __phantom: PhantomData<T>,
}

impl<T> SignatureProvider for SignatureImpl<T>
where
    T: RustlsConnector,
{
    fn sign_data(&self, private_key: PrivateKey<&[u8]>, data: &[u8]) -> Result<Bytes, Error> {
        let private_key = RsaPrivateKey::from_pkcs8_der(private_key.der).unwrap();

        let signing_key = SigningKey::<Sha256>::new(private_key);

        let signature = signing_key.sign(data);
        let signature = Box::<[u8]>::from(signature);

        Ok(signature.into())
    }

    fn signature(&self, certificate: Certificate) -> Result<Signature, Error> {
        let certificate = x509_cert::Certificate::from_der(&certificate.der).unwrap();

        Ok(Signature {
            bitstring: Bytes::copy_from_slice(certificate.signature.raw_bytes()),
        })
    }

    fn verify_signature(
        &self,
        certificate: Certificate<&[u8]>,
        signature: Signature<&[u8]>,
        data: &[u8],
    ) -> Result<bool, Error> {
        let certificate = x509_cert::Certificate::from_der(certificate.der).unwrap();

        let spki = certificate.tbs_certificate.subject_public_key_info;

        let public_key = RsaPublicKey::from_public_key_der(&spki.to_der().unwrap()).unwrap();

        let verifying_key = VerifyingKey::<Sha256>::new(public_key);

        Ok(verifying_key
            .verify(
                data,
                &rsa::pkcs1v15::Signature::try_from(signature.bitstring).unwrap(),
            )
            .is_ok())
    }
}
