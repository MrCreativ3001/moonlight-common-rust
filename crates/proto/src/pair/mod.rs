use pem::Pem;

use crate::crypto::Certificate;

// TODO: use those types instead of directly using Pem
// TODO: make a from_pem_str fn, so you don't need to include the pem lib
// TODO: maybe arc the data?
// TODO: use the der data instead of the whole cert / pk

/// This is used to identify and verify a server.
#[derive(Debug, Clone, PartialEq)]
pub struct ServerIdentifier(Pem);

impl ServerIdentifier {
    pub fn from_pem(pem: Pem) -> Self {
        // TODO: check for the correct header or tag
        Self(pem)
    }

    pub fn to_pem(&self) -> Pem {
        self.0.clone()
    }

    pub fn certificate(&self) -> Certificate<&[u8]> {
        Certificate {
            der: self.0.contents(),
        }
    }
}

/// This is used to identify and verify a client.
#[derive(Debug, Clone, PartialEq)]
pub struct ClientIdentifier(Pem);

impl ClientIdentifier {
    pub fn from_pem(pem: Pem) -> Self {
        // TODO: check for the correct header or tag
        Self(pem)
    }

    pub fn to_pem(&self) -> Pem {
        self.0.clone()
    }
}

/// The secret of the client.
/// This MUST NOT be shared and MUST be kept secret.
#[derive(Clone, PartialEq)]
#[cfg_attr(feature = "__tracing_sensitive", derive(Debug))]
pub struct ClientSecret(Pem);

impl ClientSecret {
    pub fn from_pem(pem: Pem) -> Self {
        // TODO: check for the correct header or tag
        Self(pem)
    }

    pub fn to_pem(&self) -> Pem {
        self.0.clone()
    }
}

#[cfg(not(feature = "__tracing_sensitive"))]
impl Debug for ClientSecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "[ClientSecret]")
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HashAlgorithm {
    Sha1,
    Sha256,
}

impl HashAlgorithm {
    pub const MAX_HASH_LEN: usize = 32;

    pub fn hash_len(&self) -> usize {
        match self {
            Self::Sha1 => 20,
            Self::Sha256 => 32,
        }
    }
}

fn hash_algorithm_for_server(server_version: ServerVersion) -> HashAlgorithm {
    if server_version.major >= 7 {
        HashAlgorithm::Sha256
    } else {
        HashAlgorithm::Sha1
    }
}

pub trait PairingCryptoBackend {
    fn generate_client_identity(&self) -> Result<(ClientIdentifier, ClientSecret), Error>;

    /// Hashes data into the output buffer provided.
    fn hash(&self, algorithm: HashAlgorithm, data: &[u8], output: &mut [u8]) -> Result<(), Error>;

    /// Puts random bytes into data.
    fn random_bytes(&self, data: &mut [u8]) -> Result<(), Error>;

    /// Encrypts plaintext using aes 128 bit ecb with the provided key.
    fn encrypt_aes(&self, key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, Error>;

    /// Decrypts plaintext using aes 128 bit ecb with the provided key.
    fn decrypt_aes(&self, key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, Error>;

    fn client_signature(&self, client_certificate: &ClientIdentifier) -> Result<Vec<u8>, Error>;
    fn server_signature(&self, server_certificate: &ServerIdentifier) -> Result<Vec<u8>, Error>;

    /// Verifies the signature using sha256
    fn verify_signature(
        &self,
        server_secret: &[u8],
        server_signature: &[u8],
        server_certificate: &ServerIdentifier,
    ) -> Result<bool, Error>;

    /// Signs the data using sha256
    fn sign_data(&self, private_key: &ClientSecret, data: &[u8]) -> Result<Vec<u8>, Error>;
}

impl<T> PairingCryptoBackend for Arc<T>
where
    T: PairingCryptoBackend,
{
    fn generate_client_identity(&self) -> Result<(ClientIdentifier, ClientSecret), Error> {
        T::generate_client_identity(self)
    }

    fn decrypt_aes(&self, key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, Error> {
        T::decrypt_aes(self, key, ciphertext)
    }

    fn encrypt_aes(&self, key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, Error> {
        T::encrypt_aes(self, key, plaintext)
    }

    fn hash(&self, algorithm: HashAlgorithm, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        T::hash(self, algorithm, data, output)
    }

    fn random_bytes(&self, data: &mut [u8]) -> Result<(), Error> {
        T::random_bytes(self, data)
    }

    fn sign_data(&self, private_key: &ClientSecret, data: &[u8]) -> Result<Vec<u8>, Error> {
        T::sign_data(self, private_key, data)
    }

    fn client_signature(&self, client_certificate: &ClientIdentifier) -> Result<Vec<u8>, Error> {
        T::client_signature(self, client_certificate)
    }
    fn server_signature(&self, server_certificate: &ServerIdentifier) -> Result<Vec<u8>, Error> {
        T::server_signature(self, server_certificate)
    }

    fn verify_signature(
        &self,
        server_secret: &[u8],
        server_signature: &[u8],
        server_cert: &ServerIdentifier,
    ) -> Result<bool, Error> {
        T::verify_signature(self, server_secret, server_signature, server_cert)
    }
}
