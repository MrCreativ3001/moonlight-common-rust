use moonlight_common_crypto::{CryptoProvider, disabled::CRYPTO_PROVIDER_DISABLED};

pub const CRYPTO_PROVIDER: CryptoProvider = CRYPTO_PROVIDER_DISABLED;

#[cfg(test)]
mod tests {
    use moonlight_common_crypto::generate_crypto_tests;

    use crate::CRYPTO_PROVIDER;

    generate_crypto_tests!(CRYPTO_PROVIDER);
}
