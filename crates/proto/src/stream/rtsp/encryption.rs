use moonlight_common_crypto::CryptoProvider;
use moonlight_common_types::{
    encryption::AesKey, error::Error, rtsp::packet::RtspEncryptionHeader,
};
use thiserror::Error;

use tracing::{Level, debug, instrument, trace};

#[cfg(test)]
#[path = "encryption_tests.rs"]
mod tests;

#[derive(Debug, Error)]
pub enum RtspEncryptionError {
    #[error("message is smaller than the required rtsp encryption header")]
    MessageTooSmallHeader,
    #[error("the received message is unencrypted!")]
    MessageUnencrypted,
    #[error("the expected message length doesn't match the content length of the message")]
    EncryptedMessageWrongSize,
    #[error("the provided output buffer is too small")]
    OutputTooSmall,
}
impl From<RtspEncryptionError> for Error {
    fn from(value: RtspEncryptionError) -> Self {
        Self::Other(value.into())
    }
}

/// References:
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L100
pub fn encrypt_client_rtsp_message_into(
    crypto_provider: &CryptoProvider,
    aes_key: AesKey,
    sequence_number: usize,
    message: &[u8],
    encrypted_message: &mut [u8],
) -> Result<usize, Error> {
    let len = RtspEncryptionHeader::SIZE + message.len();
    if encrypted_message.len() < len {
        return Err(RtspEncryptionError::OutputTooSmall.into());
    }

    let mut iv = [0; 12];
    iv[0..4].copy_from_slice(&u32::to_le_bytes(sequence_number as u32));

    iv[10] = b'C'; // Client originated
    iv[11] = b'R'; // RTSP stream

    let mut header = RtspEncryptionHeader {
        encrypted: true,
        len: message.len(),
        sequence_number,
        // Tag is assigned in encrypt
        tag: [0; 16],
    };

    crypto_provider.aes_128_gcm_provider.encrypt_aes_128_gcm(
        &aes_key,
        &iv,
        message,
        &mut encrypted_message[RtspEncryptionHeader::SIZE..],
        &mut header.tag,
    )?;

    #[allow(clippy::unwrap_used)]
    // This won't panic because we're literally using the size to get the slice
    header.serialize(
        encrypted_message[0..RtspEncryptionHeader::SIZE]
            .as_mut_array::<{ RtspEncryptionHeader::SIZE }>()
            .unwrap(),
    );

    Ok(len)
}

/// References:
/// - Sunshine:
///   - https://github.com/LizardByte/Sunshine/blob/24b66feddaf6df889dc1330a02b3289c09ec62cc/src/rtsp.cpp#L176-L239
///   - https://github.com/LizardByte/Sunshine/blob/24b66feddaf6df889dc1330a02b3289c09ec62cc/src/rtsp.cpp#L127-L174
#[allow(unused)]
#[instrument(level = Level::TRACE, skip(crypto_provider, encrypted_message, message))]
pub fn decrypt_client_rtsp_message_into(
    crypto_provider: &CryptoProvider,
    aes_key: AesKey,
    encrypted_message: &[u8],
    message: &mut [u8],
) -> Result<usize, Error> {
    if encrypted_message.len() < RtspEncryptionHeader::SIZE {
        return Err(RtspEncryptionError::MessageTooSmallHeader.into());
    }

    // We checked that the size must match
    #[allow(clippy::unwrap_used)]
    let header = RtspEncryptionHeader::deserialize(
        encrypted_message[0..RtspEncryptionHeader::SIZE]
            .try_into()
            .unwrap(),
    );
    trace!(header = ?header, "parsed encryption header");

    if !header.encrypted {
        return Err(RtspEncryptionError::MessageUnencrypted.into());
    }

    if encrypted_message.len() != RtspEncryptionHeader::SIZE + header.len {
        debug!(header = ?header, expected_len = RtspEncryptionHeader::SIZE + header.len, got_len = encrypted_message.len(), "encrypted rtsp message doesn't match expected size");
        return Err(RtspEncryptionError::EncryptedMessageWrongSize.into());
    }
    let message_len = header.len;
    let ciphertext =
        &encrypted_message[RtspEncryptionHeader::SIZE..RtspEncryptionHeader::SIZE + header.len];

    let mut iv = [0; 12];
    iv[0..4].copy_from_slice(&u32::to_le_bytes(header.sequence_number as u32));

    iv[10] = b'C'; // Client
    iv[11] = b'R'; // RTSP

    if message.len() < ciphertext.len() {
        return Err(RtspEncryptionError::OutputTooSmall.into());
    }

    crypto_provider.aes_128_gcm_provider.decrypt_aes_128_gcm(
        &aes_key,
        &iv,
        ciphertext,
        &header.tag,
        &mut message[..message_len],
    )?;

    Ok(message_len)
}

#[allow(unused)]
pub fn encrypt_server_rtsp_message_into(
    crypto_provider: &CryptoProvider,
    aes_key: AesKey,
    sequence_number: usize,
    message: &[u8],
    encrypted_message: &mut [u8],
) -> Result<usize, Error> {
    let len = RtspEncryptionHeader::SIZE + message.len();
    if encrypted_message.len() < len {
        return Err(RtspEncryptionError::OutputTooSmall.into());
    }

    let mut iv = [0; 12];
    iv[0..4].copy_from_slice(&u32::to_le_bytes(sequence_number as u32));

    iv[10] = b'H'; // Host
    iv[11] = b'R'; // RTSP stream

    let mut header = RtspEncryptionHeader {
        encrypted: true,
        len: message.len(),
        sequence_number,
        // Tag is assigned in encrypt
        tag: [0; 16],
    };

    crypto_provider.aes_128_gcm_provider.encrypt_aes_128_gcm(
        &aes_key,
        &iv,
        message,
        &mut encrypted_message[RtspEncryptionHeader::SIZE..],
        &mut header.tag,
    )?;

    #[allow(clippy::unwrap_used)]
    // This won't panic because we're literally using the size to get the slice
    header.serialize(
        encrypted_message[0..RtspEncryptionHeader::SIZE]
            .as_mut_array::<{ RtspEncryptionHeader::SIZE }>()
            .unwrap(),
    );

    Ok(len)
}

/// References:
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L166-L224
#[instrument(level = Level::TRACE, skip(crypto_provider, encrypted_message, message))]
pub fn decrypt_server_rtsp_message_into(
    crypto_provider: &CryptoProvider,
    aes_key: AesKey,
    encrypted_message: &[u8],
    message: &mut [u8],
) -> Result<usize, Error> {
    if encrypted_message.len() < RtspEncryptionHeader::SIZE {
        return Err(RtspEncryptionError::MessageTooSmallHeader.into());
    }

    // We checked that the size must match
    #[allow(clippy::unwrap_used)]
    let header = RtspEncryptionHeader::deserialize(
        encrypted_message[0..RtspEncryptionHeader::SIZE]
            .try_into()
            .unwrap(),
    );
    trace!(header = ?header, "parsed encryption header");

    if !header.encrypted {
        return Err(RtspEncryptionError::MessageUnencrypted.into());
    }

    if encrypted_message.len() != RtspEncryptionHeader::SIZE + header.len {
        debug!(header = ?header, expected_len = RtspEncryptionHeader::SIZE + header.len, got_len = encrypted_message.len(), "encrypted rtsp message doesn't match expected size");
        return Err(RtspEncryptionError::EncryptedMessageWrongSize.into());
    }
    let message_len = header.len;
    let ciphertext =
        &encrypted_message[RtspEncryptionHeader::SIZE..RtspEncryptionHeader::SIZE + header.len];

    let mut iv = [0; 12];
    iv[0..4].copy_from_slice(&u32::to_le_bytes(header.sequence_number as u32));

    iv[10] = b'H'; // Host
    iv[11] = b'R'; // RTSP

    if message.len() < ciphertext.len() {
        return Err(RtspEncryptionError::OutputTooSmall.into());
    }

    crypto_provider.aes_128_gcm_provider.decrypt_aes_128_gcm(
        &aes_key,
        &iv,
        ciphertext,
        &header.tag,
        &mut message[..message_len],
    )?;

    Ok(message_len)
}
