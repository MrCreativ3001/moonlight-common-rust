use moonlight_common_crypto::CryptoProvider;

pub type SharedCryptoProvider = &'static CryptoProvider;

pub mod pair;

pub mod http;

pub mod stream;

#[cfg(test)]
pub(crate) mod tests {
    pub fn init() {
        let _ = tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| "trace".into()),
            )
            .with_test_writer()
            .try_init();
    }
}
