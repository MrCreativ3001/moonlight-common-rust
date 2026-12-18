use moonlight_common_types::{
    encryption::{AesIv, AesKey},
    error::Error,
    http::pair::PairPin,
};

use crate::SharedCryptoProvider;

pub trait CryptoProviderGenRandom: Sized {
    fn new_random(crypto_provider: SharedCryptoProvider) -> Result<Self, Error>;
}

impl CryptoProviderGenRandom for AesKey {
    fn new_random(crypto_provider: SharedCryptoProvider) -> Result<Self, Error> {
        let mut key = [0; _];

        crypto_provider.random_provider.random_bytes(&mut key)?;

        Ok(Self(key))
    }
}

impl CryptoProviderGenRandom for AesIv {
    fn new_random(crypto_provider: SharedCryptoProvider) -> Result<Self, Error> {
        let mut iv = [0; _];

        crypto_provider.random_provider.random_bytes(&mut iv)?;

        Ok(Self(u32::from_ne_bytes(iv)))
    }
}

impl CryptoProviderGenRandom for PairPin {
    fn new_random(crypto_provider: SharedCryptoProvider) -> Result<Self, Error> {
        // TODO: generate a pin like this: https://github.com/moonlight-stream/moonlight-common-c/blob/97dd7dd7e84e733e4e8e618ccaef98a501f8e96c/src/Pairing.c#L1322-L1342
        let mut values = [0; 4];

        crypto_provider.random_provider.random_bytes(&mut values)?;

        #[allow(clippy::unwrap_used)]
        Ok(PairPin::new(
            values[0] % 10,
            values[1] % 10,
            values[2] % 10,
            values[3] % 10,
        )
        .unwrap())
    }
}
