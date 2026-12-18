pub mod crypto {
    pub use moonlight_common_crypto::*;

    #[cfg(feature = "crypto-rustcrypto")]
    pub use moonlight_common_rustcrypto as rustcrypto;

    #[cfg(feature = "crypto-openssl")]
    pub use moonlight_common_openssl as openssl;
}

#[cfg(feature = "tokio")]
pub mod tokio {
    pub use moonlight_common_tokio::client::MoonlightClient;
    pub use moonlight_common_tokio::client::magic_packet;
    pub use moonlight_common_tokio::stream::{MoonlightStream, MoonlightStreamEvent};
}

#[cfg(feature = "common-c")]
pub mod common_c {
    pub use moonlight_common_c::client::MoonlightClient;
    pub use moonlight_common_c::magic_packet;
}

pub use moonlight_common_proto as proto;
pub use moonlight_common_types as types;

#[cfg(feature = "webrtc")]
pub use moonlight_common_webrtc as webrtc;
