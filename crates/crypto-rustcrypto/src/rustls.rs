use std::sync::Arc;

use moonlight_common_crypto::rustls_0_23::{DefaultRustlsConnector, RustlsConnector};

#[derive(Debug)]
pub struct CustomConnector;

impl RustlsConnector for CustomConnector {
    #[allow(unreachable_code)]
    fn rustls_provider()
    -> Result<Arc<rustls_0_23::crypto::CryptoProvider>, moonlight_common_types::error::Error> {
        #[cfg(feature = "rustls-ring")]
        {
            #[allow(deprecated)]
            return Ok(Arc::new(rustls_0_23::crypto::ring::default_provider()));
        }

        DefaultRustlsConnector::rustls_provider()
    }
}
