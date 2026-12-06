pub mod crypto {
    pub use moonlight_common_crypto::*;

    pub use moonlight_common_rustcrypto as rustcrypto;
}

#[cfg(feature = "tokio")]
pub mod tokio {
    pub use moonlight_common_tokio::client::MoonlightClient;
    pub use moonlight_common_tokio::stream::{MoonlightStream, MoonlightStreamEvent};
}

pub use moonlight_common_proto as proto;
pub use moonlight_common_types as types;
