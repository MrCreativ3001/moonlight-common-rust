use crate::{
    error::Error,
    rtsp::{RtspAddr, RtspCommand, RtspProtocol, RtspRequest, RtspRequestMessage, RtspResponse},
    server::ServerVersion,
};

pub struct RtspOptionsRequest {
    pub target: RtspAddr,
}

impl RtspOptionsRequest {
    pub fn into_request(self, _server_version: ServerVersion) -> RtspRequest {
        RtspRequest {
            message: RtspRequestMessage {
                command: RtspCommand::Options,
                target: self.target.to_string(),
                protocol: RtspProtocol::V1_0,
            },
            options: vec![],
            payload: None,
        }
    }
}

#[derive(Debug)]
pub struct RtspOptionsResponse {}

impl RtspOptionsResponse {
    pub fn try_from_response(response: &RtspResponse) -> Result<RtspOptionsResponse, Error> {
        let _ = response;

        if response.message.status_code / 100 != 2 {
            return Err(Error::StatusCode {
                code: response.message.status_code,
                reason: response.message.status_message.clone(),
            });
        }

        Ok(RtspOptionsResponse {})
    }
}
