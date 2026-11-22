use std::ops::Deref;

#[cfg(test)]
#[path = "packet_tests.rs"]
mod tests;

// https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/Video.h#L48
pub const SUNSHINE_PING_PAYLOAD_SIZE: usize = 16;

#[derive(Debug, Clone)]
pub struct SunshinePing(pub [u8; SUNSHINE_PING_PAYLOAD_SIZE]);

impl Deref for SunshinePing {
    type Target = [u8];

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

#[derive(Debug)]
pub struct SunshinePingPacket {
    pub payload: SunshinePing,
    pub sequence_number: u32,
}

impl SunshinePingPacket {
    pub const SIZE: usize = 20;

    #[allow(unused)]
    pub fn deserialize(data: &[u8; Self::SIZE]) -> Self {
        let mut payload = [0; 16];
        payload.copy_from_slice(&data[0..16]);

        // Won't panic because 20-16=4
        #[allow(clippy::unwrap_used)]
        let sequence_number = u32::from_be_bytes(*data[16..20].as_array::<4>().unwrap());

        Self {
            payload: SunshinePing(payload),
            sequence_number,
        }
    }

    pub fn serialize(&self, data: &mut [u8; Self::SIZE]) {
        data[0..16].copy_from_slice(&self.payload);
        data[16..20].copy_from_slice(&self.sequence_number.to_be_bytes());
    }
}
