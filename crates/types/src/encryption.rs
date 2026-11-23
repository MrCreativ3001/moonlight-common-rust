use std::fmt::{self, Debug, Formatter};
use std::ops::Deref;

#[derive(Clone, Copy, PartialEq)]
pub struct AesKey(pub [u8; 16]);

impl Deref for AesKey {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[cfg(not(feature = "__tracing_sensitive"))]
impl Debug for AesKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "[AesKey]")
    }
}

#[cfg(feature = "__tracing_sensitive")]
impl Debug for AesKey {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "AesKey({:?})", self.0)
    }
}

#[derive(Clone, Copy, PartialEq)]
pub struct AesIv(pub u32);

#[cfg(not(feature = "__tracing_sensitive"))]
impl Debug for AesIv {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "[AesIv]")
    }
}

#[cfg(feature = "__tracing_sensitive")]
impl Debug for AesIv {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(f, "AesIv({:?})", self.0)
    }
}

impl Deref for AesIv {
    type Target = u32;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SunshineEncryption {
    /// AES encryption data for the remote input stream. This must be
    /// the same as what was passed as rikey and rikeyid
    /// in `/launch` and `/resume` requests.
    pub aes_key: AesKey,
    /// AES encryption data for the remote input stream. This must be
    /// the same as what was passed as rikey and rikeyid
    /// in `/launch` and `/resume` requests.
    pub aes_iv: AesIv,
}
