use crate::{
    error::Error,
    ping::packet::SunshinePing,
    rtsp::{
        RtspAddr, RtspRequest, RtspResponse,
        messages::{RtspSetupRequest, RtspSetupResponse},
    },
    server::ServerVersion,
};

pub struct RtspSetupAudioRequest {
    #[allow(unused)]
    pub target: RtspAddr,
    pub session_id: Option<String>,
}

impl RtspSetupAudioRequest {
    pub fn into_request(self, server_version: ServerVersion) -> RtspRequest {
        RtspSetupRequest {
            // See
            // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1160-L1162
            target: if server_version >= ServerVersion::new(5, 0, 0, 0) {
                "streamid=audio/0/0"
            } else {
                "streamid=audio"
            }
            .to_string(),
            session_id: self.session_id,
        }
        .into_request(server_version)
    }
}

#[derive(Debug)]
pub struct RtspSetupAudioResponse {
    pub port: Option<u16>,
    pub session_id: String,
    /// Sunshine extension
    pub sunshine_ping: Option<SunshinePing>,
}

impl RtspSetupAudioResponse {
    pub fn try_from_response(response: &RtspResponse) -> Result<Self, Error> {
        if response.message.status_code / 100 != 2 {
            return Err(Error::StatusCode {
                code: response.message.status_code,
                reason: response.message.status_message.clone(),
            });
        }

        let response = RtspSetupResponse::try_from_response(response)?;

        Ok(Self {
            port: response.port,
            session_id: response.session_id,
            sunshine_ping: response.sunshine_ping,
        })
    }
}
