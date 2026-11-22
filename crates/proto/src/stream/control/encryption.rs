use moonlight_common_types::{error::Error, stream::connection::AesKey};
use thiserror::Error;
use tracing::warn;

use crate::{
    crypto::CryptoBackend,
    stream::control::{
        packet::{
            ENCRYPTED_CONTROL_PACKET_AES_GCM_TAG_LENGTH, ENCRYPTED_CONTROL_PACKET_TYPE,
            EncryptedControlHeader,
        },
        peer::ControlEncryptionMethod,
    },
};

#[cfg(test)]
#[path = "encryption_tests.rs"]
mod tests;

#[derive(Debug, Error)]
pub enum ControlEncryptionError {
    #[error("packet is too small")]
    PacketTooSmall,
    #[error("invalid encryption packet type")]
    InvalidEncryptionHeaderPacketType,
    #[error("the encryption header len doesn't match the packet length")]
    EncryptionHeaderLengthMismatch,
    #[error("payload is too small")]
    PayloadTooSmall,
    #[error("payload is too small")]
    EncryptionHeaderLengthTooSmall,
}

impl From<ControlEncryptionError> for Error {
    fn from(value: ControlEncryptionError) -> Self {
        Self::Other(value.into())
    }
}

fn encrypt_control_packet_into<Crypto>(
    crypto: &Crypto,
    aes_key: AesKey,
    sequence_number: u32,
    iv: &[u8],
    unencrypted_packet: &[u8],
    encrypted_packet: &mut [u8],
) -> Result<usize, Error>
where
    Crypto: CryptoBackend,
{
    let mut header = EncryptedControlHeader {
        ty: ENCRYPTED_CONTROL_PACKET_TYPE,
        sequence_number,
        len: EncryptedControlHeader::len_with_payload_size(unencrypted_packet.len()) as u16,
        tag: [0; _],
    };

    crypto.encrypt_aes_gcm(
        &aes_key,
        iv,
        unencrypted_packet,
        &mut encrypted_packet[EncryptedControlHeader::SIZE..],
        &mut header.tag,
    )?;

    // Only serialize header after having encrypted to also serialize the tag
    // The size matches and the caller is responsible for the list being big enough
    #[allow(clippy::unwrap_used)]
    header.serialize(
        encrypted_packet[0..EncryptedControlHeader::SIZE]
            .as_mut_array()
            .unwrap(),
    );

    Ok(EncryptedControlHeader::SIZE + unencrypted_packet.len())
}

fn decrypt_control_packet_into<Crypto>(
    crypto: &Crypto,
    aes_key: AesKey,
    // u32 = sequence_number
    generate_iv: impl FnOnce(u32, &mut [u8; 16]) -> usize,
    encrypted_packet: &[u8],
    unencrypted_packet: &mut [u8],
) -> Result<usize, Error>
where
    Crypto: CryptoBackend,
{
    if encrypted_packet.len() < EncryptedControlHeader::SIZE {
        warn!(packet = ?encrypted_packet, required_len = ?EncryptedControlHeader::SIZE, "dropping packet that is smaller than the encrypted control header");
        return Err(ControlEncryptionError::PacketTooSmall.into());
    }

    // This is allowed because the size was checked
    #[allow(clippy::unwrap_used)]
    let encrypted_header = EncryptedControlHeader::deserialize(
        encrypted_packet[0..EncryptedControlHeader::SIZE]
            .try_into()
            .unwrap(),
    );

    if encrypted_header.ty != ENCRYPTED_CONTROL_PACKET_TYPE {
        warn!(encrypted_encrypted_header = ?encrypted_header, got_ty = encrypted_header.ty, expected_ty = ENCRYPTED_CONTROL_PACKET_TYPE, "dropping packet because of invalid packet type, expected encrypted header");
        return Err(ControlEncryptionError::InvalidEncryptionHeaderPacketType.into());
    }

    // 4 = sizeof(sequence_number) in EncryptedControlHeader
    const SUB_LEN: usize = 4 + ENCRYPTED_CONTROL_PACKET_AES_GCM_TAG_LENGTH;
    if encrypted_header.len < SUB_LEN as u16 {
        warn!(encrypted_header = ?encrypted_header, got_len = encrypted_header.len, required_len = SUB_LEN, "dropping packet because of invalid encryption header length");
        return Err(ControlEncryptionError::InvalidEncryptionHeaderPacketType.into());
    }

    let encrypted_payload = &encrypted_packet[EncryptedControlHeader::SIZE..];
    let expected_encrypted_payload_len = encrypted_header
        .payload_size()
        .ok_or::<Error>(ControlEncryptionError::EncryptionHeaderLengthTooSmall.into())?;

    if encrypted_payload.len() != expected_encrypted_payload_len as usize {
        return Err(ControlEncryptionError::EncryptionHeaderLengthMismatch.into());
    }

    let mut iv = [0; _];
    let iv_len = generate_iv(encrypted_header.sequence_number, &mut iv);

    crypto.decrypt_aes_gcm(
        &aes_key,
        &iv[0..iv_len],
        encrypted_payload,
        &encrypted_header.tag,
        unencrypted_packet,
    )?;

    Ok(encrypted_payload.len())
}

/// The caller must ensure that encrypted_packet is big enough.
pub fn encrypt_clientbound_control_packet_into<Crypto>(
    crypto: &Crypto,
    encryption_method: ControlEncryptionMethod,
    aes_key: AesKey,
    sequence_number: u32,
    unencrypted_packet: &[u8],
    encrypted_packet: &mut [u8],
) -> Result<usize, Error>
where
    Crypto: CryptoBackend,
{
    let mut iv = [0; _];
    let iv_len = generate_iv(encryption_method, true, sequence_number, &mut iv);

    encrypt_control_packet_into(
        crypto,
        aes_key,
        sequence_number,
        &iv[0..iv_len],
        unencrypted_packet,
        encrypted_packet,
    )
}

/// The encrypted_packet is the full encrypted packet.
///
/// References:
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/ControlStream.c#L1219-L1253
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/ControlStream.c#L593-L663
pub fn decrypt_clientbound_control_packet_into<Crypto>(
    crypto: &Crypto,
    encryption_method: ControlEncryptionMethod,
    aes_key: AesKey,
    encrypted_packet: &[u8],
    unencrypted_packet: &mut [u8],
) -> Result<usize, Error>
where
    Crypto: CryptoBackend,
{
    decrypt_control_packet_into(
        crypto,
        aes_key,
        |sequence_number, iv| generate_iv(encryption_method, true, sequence_number, iv),
        encrypted_packet,
        unencrypted_packet,
    )
}

/// The caller must ensure that encrypted_packet is big enough.
///
/// References:
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/ControlStream.c#L703-L740
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/ControlStream.c#L548-L591
pub fn encrypt_serverbound_control_packet_into<Crypto>(
    crypto: &Crypto,
    encryption_method: ControlEncryptionMethod,
    aes_key: AesKey,
    sequence_number: u32,
    unencrypted_packet: &[u8],
    encrypted_packet: &mut [u8],
) -> Result<usize, Error>
where
    Crypto: CryptoBackend,
{
    let mut iv = [0; _];
    let iv_len = generate_iv(encryption_method, false, sequence_number, &mut iv);

    encrypt_control_packet_into(
        crypto,
        aes_key,
        sequence_number,
        &iv[0..iv_len],
        unencrypted_packet,
        encrypted_packet,
    )
}

/// The encrypted_packet is the full encrypted packet.
///
/// References:
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/ControlStream.c#L1219-L1253
/// - https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/ControlStream.c#L593-L663
pub fn decrypt_serverbound_control_packet_into<Crypto>(
    crypto: &Crypto,
    encryption_method: ControlEncryptionMethod,
    aes_key: AesKey,
    encrypted_packet: &[u8],
    unencrypted_packet: &mut [u8],
) -> Result<usize, Error>
where
    Crypto: CryptoBackend,
{
    decrypt_control_packet_into(
        crypto,
        aes_key,
        |sequence_number, iv| generate_iv(encryption_method, false, sequence_number, iv),
        encrypted_packet,
        unencrypted_packet,
    )
}

/// Returns the iv length
///
/// References:
/// - Clientoriginated iv: https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/ControlStream.c#L617-L637
fn generate_iv(
    encryption: ControlEncryptionMethod,
    is_clientbound: bool,
    sequence_number: u32,
    iv: &mut [u8; 16],
) -> usize {
    match encryption {
        ControlEncryptionMethod::Nvidia => {
            iv[0] = sequence_number as u8;

            16
        }
        ControlEncryptionMethod::Sunshine => {
            iv[0..4].copy_from_slice(&sequence_number.to_le_bytes());

            if !is_clientbound {
                iv[10] = b'C';
            } else {
                iv[10] = b'H';
            }
            iv[11] = b'C';

            12
        }
    }
}
