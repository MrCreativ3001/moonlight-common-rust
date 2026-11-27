use moonlight_common_types::video::packet::{EncryptedVideoHeader, RtpVideoHeader};

pub mod depayloader;
pub mod payloader;
pub mod stream;

pub(crate) fn sdp_packet_size_into_actual_packet_size(
    encrypted: bool,
    packet_size: usize,
) -> usize {
    packet_size
        + if encrypted {
            EncryptedVideoHeader::SIZE + RtpVideoHeader::SIZE
        } else {
            RtpVideoHeader::SIZE
        }
}
