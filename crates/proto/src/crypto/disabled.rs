use moonlight_common_types::error::Error;
use thiserror::Error;

use crate::crypto::CryptoProvider;

#[derive(Debug, Error)]
#[error("the cryptography operations have been disabled")]
struct CryptoProviderDisabledError;

impl From<CryptoProviderDisabledError> for Error {
    fn from(value: CryptoProviderDisabledError) -> Self {
        Self::Other(value.into())
    }
}

pub fn disabled_provider() -> CryptoProvider {
    todo!()
}
