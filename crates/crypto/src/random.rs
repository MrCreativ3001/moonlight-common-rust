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
        let mut bytes = [0u8; 2];
        let pin = loop {
            crypto_provider.random_provider.random_bytes(&mut bytes)?;
            let sample = u16::from_ne_bytes(bytes);

            // Reject values >= 60_000 so the accepted range (0..60_000) is
            // evenly divisible by 10_000, avoiding modulo bias.
            if sample < 60_000 {
                break sample % 10_000;
            }
        };

        let d0 = (pin / 1_000) as u8;
        let d1 = ((pin / 100) % 10) as u8;
        let d2 = ((pin / 10) % 10) as u8;
        let d3 = (pin % 10) as u8;

        #[allow(clippy::unwrap_used)]
        Ok(PairPin::new(d0, d1, d2, d3).unwrap())
    }
}
