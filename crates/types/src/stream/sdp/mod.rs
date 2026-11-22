use std::{
    fmt::{self, Display, Formatter},
    net::IpAddr,
    str::FromStr,
};

use moonlight_common_types::error::Error;
use tracing::warn;

use crate::parse::{parse_ipv4, parse_ipv6, parse_u16, parse_u32};

pub mod client;
pub mod server;

const ERROR_CONTEXT: &str = "sdp";

#[derive(Debug, PartialEq)]
pub struct SdpAttribute {
    pub key: String,
    pub value: Option<String>,
}

pub fn sdp_attr(key: impl ToString, value: impl ToString) -> SdpAttribute {
    SdpAttribute {
        key: key.to_string(),
        value: Some(value.to_string()),
    }
}

#[derive(Debug, PartialEq)]
pub enum SdpNetworkType {
    In,
}

impl Display for SdpNetworkType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let str = match self {
            Self::In => "IN",
        };

        write!(f, "{}", str)
    }
}

impl FromStr for SdpNetworkType {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "IN" => Ok(Self::In),
            _ => Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "a network type (e.g. IN)",
                got: s.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SdpMediaType {
    Video,
    Audio,
}

impl Display for SdpMediaType {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        let s = match self {
            Self::Video => "video",
            Self::Audio => "audio",
        };
        write!(f, "{s}")
    }
}

impl FromStr for SdpMediaType {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s {
            "video" => Ok(Self::Video),
            "audio" => Ok(Self::Audio),
            _ => Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "a valid media type",
                got: s.to_string(),
            }),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SdpMedia {
    pub media_type: SdpMediaType,
    pub port: u16,
}

/// `o=<username> <session_id> <session_version> <network_type> <ip.type> <ip.address>`
#[derive(Debug, PartialEq)]
pub struct SdpOrigin {
    pub username: String,
    pub session_id: usize,
    pub session_version: usize,
    pub network_type: SdpNetworkType,
    pub ip: IpAddr,
}

impl Display for SdpOrigin {
    fn fmt(&self, f: &mut Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} {} {} {} ",
            self.username, self.session_id, self.session_version, self.network_type,
        )?;

        match self.ip {
            IpAddr::V4(v4) => write!(f, "IPv4 {}", v4)?,
            IpAddr::V6(v6) => write!(f, "IPv6 {}", v6)?,
        }

        Ok(())
    }
}

impl FromStr for SdpOrigin {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let mut split = s.split(" ");
        let Some(username) = split.next() else {
            return Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "a username in the origin line",
                got: s.to_string(),
            });
        };

        let Some(session_id_str) = split.next() else {
            return Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "a session id in the origin line",
                got: s.to_string(),
            });
        };
        let session_id = parse_u32(ERROR_CONTEXT, None, session_id_str)?;

        let Some(session_version_str) = split.next() else {
            return Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "a session id in the origin line",
                got: s.to_string(),
            });
        };
        let session_version = parse_u32(ERROR_CONTEXT, None, session_version_str)?;

        let Some(network_type_str) = split.next() else {
            return Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "a network type in the origin line",
                got: s.to_string(),
            });
        };
        let network_type = network_type_str.parse()?;

        let Some(ip_type_str) = split.next() else {
            return Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "an ip type in the origin line",
                got: s.to_string(),
            });
        };
        let Some(ip_str) = split.next() else {
            return Err(Error::InvalidValue {
                context: ERROR_CONTEXT,
                expected: "an ip in the origin line",
                got: s.to_string(),
            });
        };

        let ip = match ip_type_str {
            "IPv4" => parse_ipv4(ERROR_CONTEXT, None, ip_str)?.into(),
            "IPv6" => parse_ipv6(ERROR_CONTEXT, None, ip_str)?.into(),
            _ => {
                return Err(Error::InvalidValue {
                    context: ERROR_CONTEXT,
                    expected: "a valid ip type in the origin line (e.g. IPv4 or IPv6)",
                    got: s.to_string(),
                });
            }
        };

        Ok(Self {
            username: username.to_string(),
            session_id: session_id as usize,
            session_version: session_version as usize,
            network_type,
            ip,
        })
    }
}

/// A SessionDescription.
///
/// References:
/// - [SessionDescription](https://docs.rs/sdp/0.10.0/sdp/description/session/struct.SessionDescription.html)
#[derive(Debug, Default, PartialEq)]
pub struct Sdp {
    pub version: Option<usize>,
    pub origin: Option<SdpOrigin>,
    pub session: Option<String>,
    pub attributes: Vec<SdpAttribute>,
    pub media: Vec<SdpMedia>,
    pub time: Option<(u32, u32)>,
}

impl FromStr for Sdp {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let lines = s.lines();

        let mut sdp = Sdp::default();

        for line in lines {
            if let Some(version) = line.strip_prefix("v=") {
                let version = parse_u32(ERROR_CONTEXT, "version", version)?;

                sdp.version = Some(version as usize);
            } else if let Some(origin) = line.strip_prefix("o=") {
                let origin = SdpOrigin::from_str(origin)?;

                sdp.origin = Some(origin);
            } else if let Some(session) = line.strip_prefix("s=") {
                sdp.session = Some(session.trim().to_string());
            } else if let Some(attribute) = line.strip_prefix("a=") {
                let (key, value) = match attribute.trim().split_once(":") {
                    Some((key, value)) => (key, Some(value)),
                    None => (attribute, None),
                };

                sdp.attributes.push(SdpAttribute {
                    key: key.to_string(),
                    value: value.map(str::trim).map(str::to_string),
                });
            } else if let Some(media) = line.strip_prefix("m=") {
                let mut split = media.split(" ");
                let Some(type_str) = split.next() else {
                    return Err(Error::InvalidValue {
                        context: ERROR_CONTEXT,
                        expected: "a media type",
                        got: s.to_string(),
                    });
                };
                let media_type = SdpMediaType::from_str(type_str)?;

                let Some(port_str) = split.next() else {
                    return Err(Error::InvalidValue {
                        context: ERROR_CONTEXT,
                        expected: "a port in the media line",
                        got: s.to_string(),
                    });
                };
                let port = parse_u16(ERROR_CONTEXT, None, port_str)?;

                sdp.media.push(SdpMedia { media_type, port });
            } else if let Some(time) = line.strip_prefix("t=") {
                let mut split = time.split(" ");

                let Some(t0_str) = split.next() else {
                    return Err(Error::InvalidValue {
                        context: ERROR_CONTEXT,
                        expected: "a timestamp 0 in the media line",
                        got: s.to_string(),
                    });
                };
                let t0 = parse_u32(ERROR_CONTEXT, None, t0_str)?;

                let Some(t1_str) = split.next() else {
                    return Err(Error::InvalidValue {
                        context: ERROR_CONTEXT,
                        expected: "a timestamp 1 in the media line",
                        got: s.to_string(),
                    });
                };
                let t1 = parse_u32(ERROR_CONTEXT, None, t1_str)?;

                sdp.time = Some((t0, t1));
            } else {
                // ignore

                // https://github.com/LizardByte/Sunshine/blob/25c06d79b54f3d092d3fedd5f5ba44989f394692/src/rtsp.cpp#L952-L954
                // The `sprop-parameter-sets` is just send as a string without the `a=` prefix
                // -> Add this as an attribute key
                warn!(line = ?line, "incorrect sdp line, adding to sdp as attribute key");
                sdp.attributes.push(SdpAttribute {
                    key: line.trim().to_string(),
                    value: None,
                });
            }
        }

        Ok(sdp)
    }
}

impl Display for Sdp {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        if let Some(version) = self.version {
            write!(f, "v={version}\r\n")?;
        }
        if let Some(origin) = &self.origin {
            write!(f, "o={origin}\r\n")?;
        }
        if let Some(session) = &self.session {
            write!(f, "s={session}\r\n")?;
        }

        for attribute in &self.attributes {
            write!(
                f,
                "a={}:{}\r\n",
                attribute.key,
                attribute.value.as_deref().unwrap_or("")
            )?;
        }

        if let Some((a, b)) = self.time {
            write!(f, "t={a} {b}\r\n")?;
        }

        for media in &self.media {
            // two spaces are important, the moonshine parser requires them: https://github.com/moonlight-stream/moonlight-common-c/blob/62e066388f1a1b133e0bee947b9a374311a3354b/src/SdpGenerator.c#L558-L564
            write!(f, "m={} {}  \r\n", media.media_type, media.port)?;
        }

        Ok(())
    }
}

#[cfg(test)]
mod test {
    use std::net::Ipv4Addr;

    use crate::stream::sdp::{
        Sdp, SdpAttribute, SdpMedia, SdpMediaType, SdpNetworkType, SdpOrigin, sdp_attr,
    };

    fn assert_sdp_eq(sdp: Sdp, text: &str, test_display: bool) {
        if test_display {
            let test_sdp = format!("{}", sdp);
            assert_eq!(test_sdp.as_str(), text, "Display fail: \n{test_sdp}");
        }

        let test_sdp = text.parse::<Sdp>().unwrap();
        assert_eq!(test_sdp, sdp, "Parse fail: \n{test_sdp:#?}");
    }

    #[test]
    fn test_server_sdp() {
        assert_sdp_eq(
            Sdp {
                version: None,
                origin: None,
                session: None,
                attributes: vec![
                    SdpAttribute {
                        key: "x-ss-general.featureFlags".into(),
                        value: Some("3".into()),
                    },
                    SdpAttribute {
                        key: "x-ss-general.encryptionSupported".into(),
                        value: Some("5".into()),
                    },
                    SdpAttribute {
                        key: "x-ss-general.encryptionRequested".into(),
                        value: Some("1".into()),
                    },
                    SdpAttribute {
                        key: "fmtp".into(),
                        value: Some("97 surround-params=21101".into()),
                    },
                    SdpAttribute {
                        key: "fmtp".into(),
                        value: Some("97 surround-params=21101".into()),
                    },
                    SdpAttribute {
                        key: "fmtp".into(),
                        value: Some("97 surround-params=642012453".into()),
                    },
                    SdpAttribute {
                        key: "fmtp".into(),
                        value: Some("97 surround-params=660012345".into()),
                    },
                    SdpAttribute {
                        key: "fmtp".into(),
                        value: Some("97 surround-params=85301245367".into()),
                    },
                    SdpAttribute {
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
            Sdp {
                version: Some(0),
                origin: Some(SdpOrigin {
                    username: "android".to_string(),
                    session_id: 0,
                    session_version: 14,
                    network_type: SdpNetworkType::In,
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
                media: vec![SdpMedia {
                    media_type: SdpMediaType::Video,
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
            Sdp {
                version: None,
                origin: None,
                session: None,
                attributes: vec![
                    SdpAttribute {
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
}
