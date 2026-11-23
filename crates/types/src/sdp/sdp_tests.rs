use std::net::Ipv4Addr;

use super::{Attribute, Media, MediaType, NetworkType, Origin, SessionDescription, sdp_attr};

fn assert_sdp_eq(sdp: SessionDescription, text: &str, test_display: bool) {
    if test_display {
        let test_sdp = format!("{}", sdp);
        assert_eq!(test_sdp.as_str(), text, "Display fail: \n{test_sdp}");
    }

    let test_sdp = text.parse::<SessionDescription>().unwrap();
    assert_eq!(test_sdp, sdp, "Parse fail: \n{test_sdp:#?}");
}

#[test]
fn test_server_sdp() {
    assert_sdp_eq(
        SessionDescription {
            version: None,
            origin: None,
            session: None,
            attributes: vec![
                Attribute {
                    key: "x-ss-general.featureFlags".into(),
                    value: Some("3".into()),
                },
                Attribute {
                    key: "x-ss-general.encryptionSupported".into(),
                    value: Some("5".into()),
                },
                Attribute {
                    key: "x-ss-general.encryptionRequested".into(),
                    value: Some("1".into()),
                },
                Attribute {
                    key: "fmtp".into(),
                    value: Some("97 surround-params=21101".into()),
                },
                Attribute {
                    key: "fmtp".into(),
                    value: Some("97 surround-params=21101".into()),
                },
                Attribute {
                    key: "fmtp".into(),
                    value: Some("97 surround-params=642012453".into()),
                },
                Attribute {
                    key: "fmtp".into(),
                    value: Some("97 surround-params=660012345".into()),
                },
                Attribute {
                    key: "fmtp".into(),
                    value: Some("97 surround-params=85301245367".into()),
                },
                Attribute {
                    key: "fmtp".into(),
                    value: Some("97 surround-params=88001234567".into()),
                },
            ],
            media: vec![],
            time: None,
        },
        &r#"a=x-ss-general.featureFlags:3
a=x-ss-general.encryptionSupported:5
a=x-ss-general.encryptionRequested:1
a=fmtp:97 surround-params=21101
a=fmtp:97 surround-params=21101
a=fmtp:97 surround-params=642012453
a=fmtp:97 surround-params=660012345
a=fmtp:97 surround-params=85301245367
a=fmtp:97 surround-params=88001234567
"#
        .replace("\n", "\r\n"),
        true,
    );
}

#[test]
fn test_client_sdp() {
    // test client sdp
    assert_sdp_eq(
        SessionDescription {
            version: Some(0),
            origin: Some(Origin {
                username: "android".to_string(),
                session_id: 0,
                session_version: 14,
                network_type: NetworkType::In,
                ip: Ipv4Addr::new(192, 168, 178, 140).into(),
            }),
            session: Some("NVIDIA Streaming Client".to_string()),
            attributes: vec![
                sdp_attr("x-ml-general.featureFlags", "3"),
                sdp_attr("x-ss-general.encryptionEnabled", "5"),
                sdp_attr("x-ss-video[0].chromaSamplingType", "1"),
                sdp_attr("x-nv-video[0].clientViewportWd", "1920"),
                sdp_attr("x-nv-video[0].clientViewportHt", "1080"),
                sdp_attr("x-nv-video[0].maxFPS", "60"),
                sdp_attr("x-nv-video[0].packetSize", "1024"),
                sdp_attr("x-nv-video[0].rateControlMode", "4"),
                sdp_attr("x-nv-video[0].timeoutLengthMs", "7000"),
                sdp_attr("x-nv-video[0].framesWithInvalidRefThreshold", "0"),
                sdp_attr("x-nv-video[0].initialBitrateKbps", "3200"),
                sdp_attr("x-nv-video[0].initialPeakBitrateKbps", "3200"),
                sdp_attr("x-nv-vqos[0].bw.minimumBitrateKbps", "3200"),
                sdp_attr("x-nv-vqos[0].bw.maximumBitrateKbps", "3200"),
                sdp_attr("x-ml-video.configuredBitrateKbps", "4000"),
                sdp_attr("x-nv-vqos[0].fec.enable", "1"),
                sdp_attr("x-nv-vqos[0].videoQualityScoreUpdateTime", "5000"),
                sdp_attr("x-nv-vqos[0].qosTrafficType", "5"),
                sdp_attr("x-nv-aqos.qosTrafficType", "4"),
                sdp_attr("x-nv-general.featureFlags", "167"),
                sdp_attr("x-ny-general.useReliableUdp", "13"),
                sdp_attr("x-nv-vqos[0].fec.minRequiredFecPackets", "2"),
                sdp_attr("x-nv-vqos[0].bllFec.enable", "0"),
                sdp_attr("x-nv-vqos[0].drc.enable", "0"),
                sdp_attr("x-nv-general.enableRecoveryMode", "0"),
                sdp_attr("x-nv-video[0].videoEncoderSlicesPerFrame", "1"),
                sdp_attr("x-nv-clientSupportHevc", "0"),
                sdp_attr("x-nv-vqos[0].bitStreamFormat", "0"),
                sdp_attr("x-nv-video[0].dynamic RangeMode", "0"),
                sdp_attr("x-nv-video[0].maxNumReferenceFrames", "1"),
                sdp_attr("x-nv-video[0].clientRefreshRateX100", "6000"),
                sdp_attr("x-nv-audio.surround.numChannels", "2"),
                sdp_attr("x-nv-audio.surround.channelMask", "3"),
                sdp_attr("x-nv-audio.surround.enable", "0"),
                sdp_attr("x-nv-audio.surround.AudioQuality", "0"),
                sdp_attr("x-nv-aqos.packetDuration", "5"),
                sdp_attr("x-nv-video[0].encoderCscMode", "5"),
            ],
            media: vec![Media {
                media_type: MediaType::Video,
                port: 47998,
            }],
            time: Some((0, 0)),
        },
        &r#"v=0
o=android 0 14 IN IPv4 192.168.178.140
s=NVIDIA Streaming Client
a=x-ml-general.featureFlags:3
a=x-ss-general.encryptionEnabled:5
a=x-ss-video[0].chromaSamplingType:1
a=x-nv-video[0].clientViewportWd:1920
a=x-nv-video[0].clientViewportHt:1080
a=x-nv-video[0].maxFPS:60
a=x-nv-video[0].packetSize:1024
a=x-nv-video[0].rateControlMode:4
a=x-nv-video[0].timeoutLengthMs:7000
a=x-nv-video[0].framesWithInvalidRefThreshold:0
a=x-nv-video[0].initialBitrateKbps:3200
a=x-nv-video[0].initialPeakBitrateKbps:3200
a=x-nv-vqos[0].bw.minimumBitrateKbps:3200
a=x-nv-vqos[0].bw.maximumBitrateKbps:3200
a=x-ml-video.configuredBitrateKbps:4000
a=x-nv-vqos[0].fec.enable:1
a=x-nv-vqos[0].videoQualityScoreUpdateTime:5000
a=x-nv-vqos[0].qosTrafficType:5
a=x-nv-aqos.qosTrafficType:4
a=x-nv-general.featureFlags:167
a=x-ny-general.useReliableUdp:13
a=x-nv-vqos[0].fec.minRequiredFecPackets:2
a=x-nv-vqos[0].bllFec.enable:0
a=x-nv-vqos[0].drc.enable:0
a=x-nv-general.enableRecoveryMode:0
a=x-nv-video[0].videoEncoderSlicesPerFrame:1
a=x-nv-clientSupportHevc:0
a=x-nv-vqos[0].bitStreamFormat:0
a=x-nv-video[0].dynamic RangeMode:0
a=x-nv-video[0].maxNumReferenceFrames:1
a=x-nv-video[0].clientRefreshRateX100:6000
a=x-nv-audio.surround.numChannels:2
a=x-nv-audio.surround.channelMask:3
a=x-nv-audio.surround.enable:0
a=x-nv-audio.surround.AudioQuality:0
a=x-nv-aqos.packetDuration:5
a=x-nv-video[0].encoderCscMode:5
t=0 0
m=video 47998  
"#
        .replace("\n", "\r\n"),
        true,
    );
}

#[test]
fn test_wolf_sdp() {
    assert_sdp_eq(
        SessionDescription {
            version: None,
            origin: None,
            session: None,
            attributes: vec![
                Attribute {
                    key: "sprop-parameter-sets=AAAAAU".to_string(),
                    value: None,
                },
                sdp_attr("fmtp", "97 surround-params=21101"),
                sdp_attr("fmtp", "97 surround-params=642014235"),
                sdp_attr("fmtp", "97 surround-params=85301423675"),
                sdp_attr("x-ss-general.featureFlags", "3"),
            ],
            media: vec![],
            time: None,
        },
        r"sprop-parameter-sets=AAAAAU
a=fmtp:97 surround-params=21101
a=fmtp:97 surround-params=642014235
a=fmtp:97 surround-params=85301423675
a=x-ss-general.featureFlags: 3",
        false,
    );
}
