use tracing::warn;

use crate::{
    error::Error,
    ping::packet::{SUNSHINE_PING_PAYLOAD_SIZE, SunshinePing},
    rtsp::{RtspCommand, RtspProtocol, RtspRequest, RtspRequestMessage, RtspResponse},
    server::ServerVersion,
};

const ERROR_CONTEXT: &str = "rtsp";

pub mod announce;
pub mod describe;
pub mod options;
pub mod play;
pub mod setup_audio;
pub mod setup_control;
pub mod setup_video;

pub(crate) struct RtspSetupRequest {
    pub target: String,
    pub session_id: Option<String>,
}

impl RtspSetupRequest {
    pub fn into_request(self, server_version: ServerVersion) -> RtspRequest {
        let mut request = RtspRequest {
            message: RtspRequestMessage {
                command: RtspCommand::Setup,
                target: self.target,
                protocol: RtspProtocol::V1_0,
            },
            options: vec![
                (
                    "Transport".to_string(),
                    if server_version.major >= 6 {
                        // It looks like GFE doesn't care what we say our port is but
                        // we need to give it some port to successfully complete the
                        // handshake process.
                        "unicast;X-GS-ClientPort=50000-50001"
                    } else {
                        " "
                    }
                    .to_string(),
                ),
                (
                    "If-Modified-Since".to_string(),
                    "Thu, 01 Jan 1970 00:00:00 GMT".to_string(),
                ),
            ],
            payload: None,
        };

        if let Some(session_id) = self.session_id {
            request.options.push(("Session".to_string(), session_id));
        }

        request
    }
}

#[derive(Debug)]
pub(crate) struct RtspSetupResponse {
    pub port: Option<u16>,
    pub session_id: String,
    /// Sunshine extension
    pub sunshine_ping: Option<SunshinePing>,
}

impl RtspSetupResponse {
    pub fn try_from_response(response: &RtspResponse) -> Result<RtspSetupResponse, Error> {
        // Parse the server port from the Transport header
        // Example: unicast;server_port=48000-48001;source=192.168.35.177
        // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L705
        let mut port = None;
        if let Some((_, attributes)) = response.options.iter().find(|(key, _)| key == "Transport") {
            for attribute in attributes.split(':') {
                if let Some(value) = attribute.trim().strip_prefix("server_port=") {
                    port = match value.parse::<u16>() {
                        Ok(value) => Some(value),
                        Err(err) => {
                            warn!(error = ?err, "failed to parse port in a audio/video/control stream setup response");

                            None
                        }
                    };
                }
            }
        }

        // Parse session id:
        // Given there is a non-null session id, get the
        // first token of the session until ";", which
        // resolves any 454 session not found errors on
        // standard RTSP server implementations.
        // (i.e - sessionId = "DEADBEEFCAFE;timeout = 90")
        // Timeout doesn't seem to be used
        let session_value = response
            .options
            .iter()
            .find(|(key, _)| key == "Session")
            .map(|(_, value)| value)
            .ok_or(Error::MissingAttribute {
                context: ERROR_CONTEXT,
                attribute: "Session",
            })?
            .clone();
        // This unwrap won't panic because it splitn always returns at least on element
        #[allow(clippy::unwrap_used)]
        let session_id = session_value.split(';').next().unwrap().to_string();

        // Parse sunshine ping payload
        // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1187
        let mut sunshine_ping = None;
        if let Some((_, payload_str)) = response
            .options
            .iter()
            .find(|(key, _)| key == "X-SS-Ping-Payload")
        {
            let payload_bytes = payload_str.as_bytes();

            let mut payload = [0; SUNSHINE_PING_PAYLOAD_SIZE];
            if payload_bytes.len() == SUNSHINE_PING_PAYLOAD_SIZE {
                payload.copy_from_slice(&payload_bytes[0..SUNSHINE_PING_PAYLOAD_SIZE]);
            } else {
                warn!(
                    got_ping_payload = ?payload_bytes,
                    got_len = payload_bytes.len(),
                    expected_len = SUNSHINE_PING_PAYLOAD_SIZE,
                    "X-SS-Ping-Payload length invalid"
                );
            }

            sunshine_ping = Some(SunshinePing(payload));
        }

        Ok(RtspSetupResponse {
            port,
            session_id,
            sunshine_ping,
        })
    }
}
