use std::str::FromStr;

use crate::{
    error::Error,
    rtsp::{
        RtspAddr, RtspCommand, RtspProtocol, RtspRequest, RtspRequestMessage, RtspResponse,
        messages::ERROR_CONTEXT,
    },
    sdp::{SessionDescription, server::ServerSessionDescription},
    server::ServerVersion,
};

pub struct RtspDescribeRequest {
    pub target: RtspAddr,
}

impl RtspDescribeRequest {
    pub fn into_request(self, _server_version: ServerVersion) -> RtspRequest {
        RtspRequest {
            message: RtspRequestMessage {
                command: RtspCommand::Describe,
                target: self.target.to_string(),
                protocol: RtspProtocol::V1_0,
            },
            options: vec![
                ("Accept".to_string(), "application/sdp".to_string()),
                (
                    "If-Modified-Since".to_string(),
                    "Thu, 01 Jan 1970 00:00:00 GMT".to_string(),
                ),
            ],
            payload: None,
        }
    }
}

// https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L1057
#[derive(Debug)]
pub struct RtspDescribeResponse {
    pub sdp: ServerSessionDescription,
}

impl RtspDescribeResponse {
    pub fn try_from_response(response: &RtspResponse) -> Result<Self, Error> {
        if response.message.status_code / 100 != 2 {
            return Err(Error::StatusCode {
                code: response.message.status_code,
                reason: response.message.status_message.clone(),
            });
        }

        let Some(sdp) = &response.payload else {
            return Err(Error::MissingPayload {
                context: ERROR_CONTEXT,
            });
        };

        let sdp = SessionDescription::from_str(sdp)?;
        let sdp = ServerSessionDescription::parse(sdp)?;

        Ok(Self { sdp })
    }
}
