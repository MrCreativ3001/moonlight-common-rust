use moonlight_common_internal::parsing::parse_u32;

use crate::{
    audio::OpusMultistreamConfig,
    connection::RawHostFeatures,
    error::Error,
    sdp::{SessionDescription, client::SunshineEncryptionFlags},
    video::VideoFormats,
};

const ERROR_CONTEXT: &str = "parse server sdp";

#[derive(Debug, Default)]
pub struct ServerSessionDescription {
    /// Sample rate is always 48 KHz
    /// Stereo doesn't have any surround-params elements in the RTSP data
    ///
    /// References:
    /// - <https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L734>
    pub audio_surround_params: Vec<OpusMultistreamConfig>,
    /// The supported video formats based on the sdp.
    /// You should not only rely on this value alone and should also use the [serverCodecModeSupport](crate::http::server_info::ServerInfoResponse::server_codec_mode_support) from the serverinfo.
    ///
    /// References:
    /// - <https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1076-L1122>
    pub video_formats: VideoFormats,
    pub video_reference_frame_invalidation: Option<bool>,
    /// Sunshine extension: <https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1130>
    pub sunshine_feature_flags: Option<RawHostFeatures>,
    /// Sunshine extension: <https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1135>
    pub sunshine_encryption_supported: Option<SunshineEncryptionFlags>,
    /// Sunshine extension: <https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1139>
    pub sunshine_encryption_requested: Option<SunshineEncryptionFlags>,
}

impl ServerSessionDescription {
    pub fn parse(sdp: SessionDescription) -> Result<Self, Error> {
        let mut parsed = ServerSessionDescription {
            // H264 is support on every server by default
            // See https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1115
            video_formats: VideoFormats::MASK_H264,
            ..Default::default()
        };

        for attribute in sdp.attributes {
            if attribute.key == "x-ss-general.featureFlags"
                && let Some(value) = attribute.value
            {
                parsed.sunshine_feature_flags = Some(RawHostFeatures::from_bits_retain(parse_u32(
                    ERROR_CONTEXT,
                    "x-ss-general.featureFlags",
                    &value,
                )?));
            } else if attribute.key == "x-ss-general.encryptionSupported"
                && let Some(value) = attribute.value
            {
                parsed.sunshine_encryption_supported =
                    Some(SunshineEncryptionFlags::from_bits_truncate(parse_u32(
                        ERROR_CONTEXT,
                        "x-ss-general.encryptionSupported",
                        &value,
                    )?));
            } else if attribute.key == "x-ss-general.encryptionRequested"
                && let Some(value) = attribute.value
            {
                parsed.sunshine_encryption_requested =
                    Some(SunshineEncryptionFlags::from_bits_truncate(parse_u32(
                        ERROR_CONTEXT,
                        "x-ss-general.encryptionRequested",
                        &value,
                    )?));
            } else if attribute.key == "sprop-parameter-sets=AAAAAU" {
                // The RTSP DESCRIBE reply will contain a collection of SDP media attributes that
                // describe the various supported video stream formats and include the SPS, PPS,
                // and VPS (if applicable). We will use this information to determine whether the
                // server can support HEVC. For some reason, they still set the MIME type of the HEVC
                // format to H264, so we can't just look for the HEVC MIME type. What we'll do instead is
                // look for the base 64 encoded VPS NALU prefix that is unique to the HEVC bitstream.

                // See
                // https://github.com/LizardByte/Sunshine/blob/7228c2553c393739c3387d5a152c9b255be2328f/src/rtsp.cpp#L793
                // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1091
                parsed.video_formats |= VideoFormats::MASK_H265;
            } else if attribute.key.contains("AV1/90000")
                || attribute
                    .value
                    .as_deref()
                    .is_some_and(|value| value.contains("AV1/90000"))
            {
                // If the server supports AV1. Sunshine sends "a=rtpmap:98 AV1/90000", which parses
                // as key "rtpmap" with value "98 AV1/90000", so look at the value as well
                // (moonlight-common-c searches the whole payload).
                // See
                // https://github.com/LizardByte/Sunshine/blob/7228c2553c393739c3387d5a152c9b255be2328f/src/rtsp.cpp#L797
                // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1076C103-L1076C112
                parsed.video_formats |= VideoFormats::MASK_AV1;
            } else if attribute.key == "x-nv-video[0].refPicInvalidation" {
                parsed.video_reference_frame_invalidation = Some(true);
            } else if attribute.key == "fmtp"
                && let Some(value) = attribute.value
                && let Some(value) = value.strip_prefix("97 surround-params=")
                && let Ok(value) = value.parse::<u64>()
            {
                // fmtp line looks like this "a=fmtp:97 surround-params=%d"
                // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L759

                parsed
                    .audio_surround_params
                    .push(OpusMultistreamConfig::from_surround_param(value));
            }
        }

        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::ServerSessionDescription;
    use crate::{sdp::SessionDescription, video::VideoFormats};

    #[test]
    fn sunshine_describe_advertises_hevc_and_av1() {
        // The video lines as Sunshine writes them in its DESCRIBE response
        let sdp = "a=x-ss-general.featureFlags:3\r\nsprop-parameter-sets=AAAAAU\r\na=rtpmap:98 AV1/90000\r\n"
            .parse::<SessionDescription>()
            .unwrap();

        let parsed = ServerSessionDescription::parse(sdp).unwrap();

        assert!(parsed.video_formats.contains(VideoFormats::MASK_H264));
        assert!(parsed.video_formats.contains(VideoFormats::MASK_H265));
        assert!(parsed.video_formats.contains(VideoFormats::MASK_AV1));
    }

    #[test]
    fn describe_without_av1_line_has_no_av1() {
        let sdp = "a=x-ss-general.featureFlags:3\r\nsprop-parameter-sets=AAAAAU\r\n"
            .parse::<SessionDescription>()
            .unwrap();

        let parsed = ServerSessionDescription::parse(sdp).unwrap();

        assert!(!parsed.video_formats.intersects(VideoFormats::MASK_AV1));
    }
}
