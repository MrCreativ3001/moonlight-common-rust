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

pub const CRYPTO_PROVIDER_DISABLED: &'static CryptoProvider = todo!();
