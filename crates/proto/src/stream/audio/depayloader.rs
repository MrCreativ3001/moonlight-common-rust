use std::{
    collections::{BTreeMap, VecDeque},
    time::Duration,
};

use bytes::{Bytes, BytesMut};
use fec_rs::ReedSolomon;
use moonlight_common_crypto::{
    SharedCryptoProvider, disabled::CRYPTO_PROVIDER_DISABLED, round_to_pkcs7_padded_len,
};
use moonlight_common_types::{audio::AudioFrame, encryption::SunshineEncryption, error::Error};
use thiserror::Error;

use tracing::{Level, debug_span, info, instrument, trace, warn};

use moonlight_common_types::audio::packet::{
    AudioFecHeader, INVALID_OPUS_HEADER, RTP_AUDIO_DATA_SHARDS, RTP_AUDIO_HEADER,
    RTP_AUDIO_TOTAL_SHARDS, RTP_PAYLOAD_TYPE_AUDIO, RTP_PAYLOAD_TYPE_AUDIO_FEC, RtpAudioHeader,
};

use crate::stream::audio::create_audio_reed_solomon;

#[cfg(test)]
#[path = "./depayloader_tests.rs"]
mod tests;

#[derive(Debug, Error)]
pub enum AudioDepayloaderError {
    #[error("buffer too small")]
    BufferTooSmall,
    #[error("reed solomon: {0}")]
    ReedSolomon(#[from] fec_rs::Error),
}

impl From<AudioDepayloaderError> for Error {
    fn from(value: AudioDepayloaderError) -> Self {
        Self::Other(value.into())
    }
}

#[derive(Debug)]
pub struct AudioDepayloaderConfig {
    /// See: <https://github.com/moonlight-stream/moonlight-common-c/blob/3a377e7d7be7776d68a57828ae22283144285f90/src/RtpAudioQueue.c#L28-L44>
    pub fec: bool,
    /// Use encryption if [Some].
    pub encryption: Option<SunshineEncryption>,
}

#[derive(Debug, Clone)]
struct DataPacket {
    timestamp: u32,
    payload: Bytes,
}

impl DataPacket {
    fn to_frame(&self) -> AudioFrame<Bytes> {
        AudioFrame {
            timestamp: Duration::from_millis(self.timestamp as u64),
            buffer: self.payload.clone(),
        }
    }
}

#[derive(Debug, Clone)]
struct FecPacket {
    header: AudioFecHeader,
    payload: Vec<u8>,
}

#[derive(Debug)]
pub struct AudioDepayloader {
    crypto_provider: SharedCryptoProvider,
    encryption: Option<SunshineEncryption>,
    current_sequence_number: u16,
    data_packets: BTreeMap<u16, DataPacket>,
    fec_packets: VecDeque<FecPacket>,
    fec_decoder: Option<ReedSolomon>,
}

impl AudioDepayloader {
    #[instrument(level = Level::DEBUG)]
    pub fn new_unencrypted(config: AudioDepayloaderConfig) -> Self {
        Self::new(config, &CRYPTO_PROVIDER_DISABLED)
    }

    #[instrument(level = Level::DEBUG, skip(crypto_provider))]
    pub fn new(config: AudioDepayloaderConfig, crypto_provider: SharedCryptoProvider) -> Self {
        let decoder = if config.fec {
            Some(create_audio_reed_solomon())
        } else {
            None
        };

        Self {
            crypto_provider,
            encryption: config.encryption,
            current_sequence_number: 0,
            data_packets: Default::default(),
            fec_packets: Default::default(),
            fec_decoder: decoder,
        }
    }

    /// Will try to construct the next sample using the internal buffers
    pub fn poll_frame(&mut self) -> Result<Option<AudioFrame<Bytes>>, AudioDepayloaderError> {
        let mut output = None;

        loop {
            let sequence_number = self.current_sequence_number;

            if self
                .data_packets
                .contains_key(&self.current_sequence_number)
            {
                // We've received a packet
                let packet = &self.data_packets[&self.current_sequence_number];

                output = Some(packet.to_frame());
                self.current_sequence_number = self.current_sequence_number.wrapping_add(1);
            }
            // All fec reconstruction is done in handle packet

            // Cleanup old data
            // The minimum sequence number that we need to store for fec reconstruction
            let minimum_sequence_number = self
                .current_sequence_number
                .saturating_sub(RTP_AUDIO_DATA_SHARDS as u16);

            self.data_packets
                .retain(|sequence_number, _| *sequence_number >= minimum_sequence_number);

            while self
                .fec_packets
                .pop_front_if(|packet| packet.header.base_sequence_number < minimum_sequence_number)
                .is_some()
            {}

            // -- Decrypt data if necessary
            if let Some(encrypted_output) = output.as_mut()
                && let Some(SunshineEncryption { aes_key, aes_iv }) = self.encryption
            {
                // See https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/AudioStream.c#L178-L201

                let mut iv = [0u8; 16];
                iv[0..4]
                    .copy_from_slice(&aes_iv.wrapping_add(sequence_number as u32).to_be_bytes());

                // Ensure output buffer is big enough
                let mut unencrypted_buffer =
                    BytesMut::zeroed(round_to_pkcs7_padded_len(encrypted_output.buffer.len()));

                // Decrypt
                let len = match self
                    .crypto_provider
                    .aes_128_cbc_provider
                    .decrypt_aes_128_cbc(
                        &aes_key,
                        &iv,
                        &encrypted_output.buffer,
                        &mut unencrypted_buffer,
                    ) {
                    Ok(value) => value,
                    Err(err) => {
                        warn!(
                            error = %err,
                            sequence_number = %sequence_number,
                            timestamp = ?encrypted_output.timestamp,
                            cipher_len = encrypted_output.buffer.len(),
                            cipher_first = ?&encrypted_output.buffer[..16.min(encrypted_output.buffer.len())],
                            cipher_last = ?&encrypted_output.buffer[encrypted_output.buffer.len().saturating_sub(16)..],
                            "failed to decrypt packet"
                        );
                        output = None;
                        // Try to decode next packet
                        continue;
                    }
                };

                // Swap buffers
                unencrypted_buffer.truncate(len);
                encrypted_output.buffer = unencrypted_buffer.freeze();
            }

            break;
        }

        if let Some(output) = &output {
            trace!(timestamp = ?output.timestamp, start_bytes = ?output.buffer[0..10.min(output.buffer.len())], "produced audio frame");
        }

        Ok(output)
    }

    /// Tries to skip samples until it can find a that can be constructed with the current internal buffers.
    /// This doesn't guarantee that the next call to [AudioDepayloader::poll_sample] returns a sample.
    ///
    /// IMPORTANT: After calling this function [AudioDepayloader::poll_sample] MUST be called to get the lowest packets.
    pub fn try_skip_samples(&mut self) -> Result<(), AudioDepayloaderError> {
        let Some((next_data_sequence_number, _)) = self
            .data_packets
            .iter()
            .find(|(sequence_number, _)| **sequence_number >= self.current_sequence_number)
        else {
            // We can't do anything without at least 2 data packets
            return Ok(());
        };

        self.current_sequence_number = *next_data_sequence_number;

        Ok(())
    }

    fn try_reconstruct_fec_block(
        &mut self,
        base_sequence_number: u16,
    ) -> Result<bool, AudioDepayloaderError> {
        let Some(fec_decoder) = self.fec_decoder.as_mut() else {
            return Ok(false);
        };

        // because the fec packets list is in order of base sequence number the fec packets 1/2 will be ordered
        let mut fec_packets = self
            .fec_packets
            .iter()
            .skip_while(|packet| packet.header.base_sequence_number != base_sequence_number)
            .take_while(|packet| packet.header.base_sequence_number == base_sequence_number);

        let mut fec_shard1 = fec_packets.next();
        let mut fec_shard2 = fec_packets.next();

        if fec_shard1.is_none() {
            // At this point we need at least one fec shard to recover the packet, but we don't have that
            // -> It's currently impossible to reconstruct
            return Ok(false);
        }

        // At this point we have at least one fec packet
        // -> this won't panic
        #[allow(clippy::unwrap_used)]
        let some_fec_shard = fec_shard1.unwrap();
        let base_sequence_number = some_fec_shard.header.base_sequence_number;
        let base_timestamp = some_fec_shard.header.base_timestamp;

        if let Some(fec_packet) = fec_shard1
            && fec_packet.header.fec_shard_index > 0
        {
            // We need to swap the first with the second packet because the shard index doesn't match
            fec_shard2 = fec_shard1;
            fec_shard1 = None;
        }

        let fec_shards = fec_shard1.is_some() as usize + fec_shard2.is_some() as usize;

        // -- Check data shards
        let data_shard1 = self.data_packets.get(&base_sequence_number);
        let data_shard2 = self.data_packets.get(&(base_sequence_number + 1));
        let data_shard3 = self.data_packets.get(&(base_sequence_number + 2));
        let data_shard4 = self.data_packets.get(&(base_sequence_number + 3));

        let data_shards = data_shard1.is_some() as usize
            + data_shard2.is_some() as usize
            + data_shard3.is_some() as usize
            + data_shard4.is_some() as usize;

        let total_shards = data_shards + fec_shards;

        if total_shards < RTP_AUDIO_DATA_SHARDS {
            // We currently cannot reconstruct using fec because we don't have enough shards
            return Ok(false);
        }

        // No need to reconstruct data, we already have all shards
        if data_shards == RTP_AUDIO_DATA_SHARDS {
            return Ok(true);
        }

        // TODO: make this more efficient without cloning
        let mut shards = [
            data_shard1.map(|shard| shard.payload.to_vec()),
            data_shard2.map(|shard| shard.payload.to_vec()),
            data_shard3.map(|shard| shard.payload.to_vec()),
            data_shard4.map(|shard| shard.payload.to_vec()),
            fec_shard1.map(|shard| shard.payload.to_vec()),
            fec_shard2.map(|shard| shard.payload.to_vec()),
        ];

        trace!(
            base_sequence_number = %base_sequence_number, data_shards = %data_shards, fec_shards = %fec_shards,
            data_shards = ?[data_shard1.is_some(), data_shard2.is_some(), data_shard3.is_some(), data_shard4.is_some()],
            fec_shards = ?[fec_shard1.is_some(), fec_shard2.is_some()],
            "recovering data shards"
        );

        fec_decoder.reconstruct_data(&mut shards)?;

        // The timestamp increment for one audio packet
        // This won't panic because we need at least 2 data packets, excluding the first one we MUST get 1 packet
        let some_data_packets = [data_shard2, data_shard3, data_shard4];
        #[allow(clippy::unwrap_used)]
        let (some_shard_index, some_data_packet) = some_data_packets
            .iter()
            .enumerate()
            .flat_map(|(shard_index, packet)| packet.as_ref().map(|packet| (shard_index, packet)))
            .next()
            .unwrap();
        // This won't panic because sequence_number must be bigger than base_sequence_number
        #[allow(clippy::unwrap_used)]
        let timestamp_increment = some_data_packet
            .timestamp
            .saturating_sub(base_timestamp)
            // We need this one because previously we didn't include the first data shard
            .checked_div(some_shard_index as u32 + 1)
            .unwrap();

        // Store the data shards back into the lists
        for (shard_index, data_shard) in shards[0..RTP_AUDIO_DATA_SHARDS].iter_mut().enumerate() {
            self.data_packets
                .entry(base_sequence_number + shard_index as u16)
                .or_insert_with(|| DataPacket {
                    timestamp: base_timestamp + (timestamp_increment * shard_index as u32),
                    // We just reconstructed all data shards
                    // -> this won't panic
                    #[allow(clippy::unwrap_used)]
                    payload: Bytes::from(data_shard.take().unwrap()),
                });
        }

        Ok(true)
    }

    /// Will insert this packet into internal buffers
    pub fn handle_packet(&mut self, packet: &[u8]) -> Result<(), AudioDepayloaderError> {
        if packet.len() < RtpAudioHeader::SIZE {
            return Err(AudioDepayloaderError::BufferTooSmall);
        }

        let packet_span = debug_span!("audio packet");
        let _enter = packet_span.enter();

        #[allow(clippy::unwrap_used)]
        let rtp_header = RtpAudioHeader::deserialize(
            packet[0..RtpAudioHeader::SIZE]
                .as_array::<{ RtpAudioHeader::SIZE }>()
                .unwrap(),
        );
        trace!(rtp_header = ?rtp_header, "audio packet header");

        if rtp_header.header != RTP_AUDIO_HEADER {
            warn!("received packet on audio port without standard audio header!");
        }

        if rtp_header.packet_type == INVALID_OPUS_HEADER {
            warn!(
                got_ty = rtp_header.packet_type,
                "dropping packet because it has an invalid opus header"
            );
            return Ok(());
        }

        let payload_start = match rtp_header.packet_type {
            RTP_PAYLOAD_TYPE_AUDIO => RtpAudioHeader::SIZE,
            RTP_PAYLOAD_TYPE_AUDIO_FEC => RtpAudioHeader::SIZE + AudioFecHeader::SIZE,
            _ => {
                warn!(rtp_header = ?rtp_header, packet_type = ?rtp_header.packet_type, "received unknown audio packet type");
                return Ok(());
            }
        };

        // Check size for fec packets
        if packet.len() < payload_start {
            warn!(rtp_header = ?rtp_header, packet = ?packet, "received a too small packet");
            return Ok(());
        }

        let payload = &packet[payload_start..];

        // -- Handle packet
        if rtp_header.packet_type == RTP_PAYLOAD_TYPE_AUDIO {
            if rtp_header.sequence_number < self.current_sequence_number {
                // Drop the packet because it is too old
                return Ok(());
            }

            let packet = DataPacket {
                timestamp: rtp_header.timestamp,
                payload: Bytes::copy_from_slice(payload),
            };

            // Insert it into the queue
            self.data_packets.insert(rtp_header.sequence_number, packet);

            // Maybe this is a late data packet -> try fec recovery
            let fec_packet = self.fec_packets.iter().find(|packet| {
                let sequence_number_range = packet.header.base_sequence_number
                    ..(packet
                        .header
                        .base_sequence_number
                        .saturating_add(RTP_AUDIO_DATA_SHARDS as u16));

                sequence_number_range.contains(&rtp_header.sequence_number)
            });
            if let Some(packet) = fec_packet {
                self.try_reconstruct_fec_block(packet.header.base_sequence_number)?;
            }
        } else if rtp_header.packet_type == RTP_PAYLOAD_TYPE_AUDIO_FEC {
            if self.fec_decoder.is_none() {
                warn!("Received audio fec packet even though fec was disabled");
                // fec disabled
                return Ok(());
            }

            // We checked the size beforehand
            #[allow(clippy::unwrap_used)]
            let fec_header = AudioFecHeader::deserialize(
                packet[RtpAudioHeader::SIZE..(RtpAudioHeader::SIZE + AudioFecHeader::SIZE)]
                    .as_array::<{ AudioFecHeader::SIZE }>()
                    .unwrap(),
            );
            trace!(fec_header = ?fec_header, "audio packet fec header");

            // https://github.com/moonlight-stream/moonlight-common-c/blob/7b026e77be62175104640e7e722b758df6d3d0d7/src/RtpAudioQueue.c#L267-L278
            // The FEC blocks must start on a RTPA_DATA_SHARDS boundary for our queuing logic to work. This isn't
            // the case for older versions of GeForce Experience (at least 3.13). Disable the FEC logic if this
            // invariant is validated.
            if !fec_header
                .base_sequence_number
                .is_multiple_of(RTP_AUDIO_DATA_SHARDS as u16)
            {
                warn!(
                    got = fec_header.base_sequence_number,
                    expected = (fec_header.base_sequence_number / RTP_AUDIO_DATA_SHARDS as u16)
                        * RTP_AUDIO_DATA_SHARDS as u16,
                    "Invalid FEC block base sequence number"
                );

                self.fec_decoder = None;
                info!(
                    "Audio FEC has been disabled due to an incompatibility with your host's old software!"
                );
            }

            let base_sequence_number = fec_header.base_sequence_number;
            if self.current_sequence_number
                > (base_sequence_number.saturating_add(RTP_AUDIO_TOTAL_SHARDS as u16))
            {
                // Drop the packet because it is too old
                return Ok(());
            }

            let packet = FecPacket {
                header: fec_header,
                payload: payload.to_vec(),
            };

            // Insert it into the queue ordered by base_sequence_number and fec_shard_index
            match self.fec_packets.binary_search_by(|packet| {
                packet
                    .header
                    .base_sequence_number
                    .cmp(&base_sequence_number)
            }) {
                Ok(index) => {
                    // Element already in vec, look at shard index for correct insertion
                    let other_fec_shard_index = self.fec_packets[index].header.fec_shard_index;

                    if fec_header.fec_shard_index > other_fec_shard_index {
                        self.fec_packets.insert(index + 1, packet);
                    } else {
                        self.fec_packets.insert(index, packet);
                    }
                }
                Err(pos) => self.fec_packets.insert(pos, packet),
            };

            // Try to reconstruct data packets using fec
            self.try_reconstruct_fec_block(base_sequence_number)?;
        } else {
            warn!(
                got_ty = rtp_header.packet_type,
                "received unknown audio packet type"
            );
        }

        Ok(())
    }
}
