use moonlight_common_crypto::CryptoProvider;

pub type SharedCryptoProvider = &'static CryptoProvider;

pub mod pair;

pub mod http;

pub mod stream;
