use super::{ServerCodecModeSupport, VideoFormat, VideoFormats, select_video_format};

const SERVER_ALL: ServerCodecModeSupport = ServerCodecModeSupport::H264
    .union(ServerCodecModeSupport::HEVC)
    .union(ServerCodecModeSupport::HEVC_MAIN10)
    .union(ServerCodecModeSupport::AV1_MAIN8)
    .union(ServerCodecModeSupport::AV1_MAIN10);

fn sdp_with_av1() -> VideoFormats {
    VideoFormats::MASK_H264 | VideoFormats::MASK_H265 | VideoFormats::MASK_AV1
}

#[test]
fn av1_only_client_gets_av1() {
    // Before this fix the client got H264 here and the stream failed
    assert!(matches!(
        select_video_format(SERVER_ALL, sdp_with_av1(), VideoFormats::AV1_MAIN8),
        VideoFormat::Av1Main8
    ));
}

#[test]
fn av1_main10_preferred_when_supported() {
    assert!(matches!(
        select_video_format(
            SERVER_ALL,
            sdp_with_av1(),
            VideoFormats::AV1_MAIN8 | VideoFormats::AV1_MAIN10
        ),
        VideoFormat::Av1Main10
    ));
}

#[test]
fn av1_preferred_over_hevc() {
    assert!(matches!(
        select_video_format(
            SERVER_ALL,
            sdp_with_av1(),
            VideoFormats::H264 | VideoFormats::H265 | VideoFormats::AV1_MAIN8
        ),
        VideoFormat::Av1Main8
    ));
}

#[test]
fn no_av1_in_describe_falls_back_to_hevc() {
    assert!(matches!(
        select_video_format(
            SERVER_ALL,
            VideoFormats::MASK_H264 | VideoFormats::MASK_H265,
            VideoFormats::H264 | VideoFormats::H265 | VideoFormats::AV1_MAIN8
        ),
        VideoFormat::H265
    ));
}

#[test]
fn h264_only_client_gets_h264() {
    assert!(matches!(
        select_video_format(SERVER_ALL, sdp_with_av1(), VideoFormats::H264),
        VideoFormat::H264
    ));
}
