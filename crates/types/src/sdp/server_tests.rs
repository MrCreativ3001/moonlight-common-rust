use crate::{
    sdp::{SessionDescription, server::ServerSessionDescription},
    video::VideoFormats,
};

#[test]
fn sunshine_describe_advertises_hevc_and_av1() {
    // The video lines as Sunshine writes them in its DESCRIBE response
    let sdp =
        "a=x-ss-general.featureFlags:3\r\nsprop-parameter-sets=AAAAAU\r\na=rtpmap:98 AV1/90000\r\n"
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
