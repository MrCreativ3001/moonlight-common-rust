use moonlight_common_internal::parsing::parse_u32;

use crate::{
    error::Error,
    rtsp::{
        RtspRequest, RtspResponse,
        messages::{ERROR_CONTEXT, RtspSetupRequest, RtspSetupResponse},
    },
    server::ServerVersion,
};

pub struct RtspSetupControlRequest {
    pub session_id: Option<String>,
}

impl RtspSetupControlRequest {
    pub fn into_request(self, server_version: ServerVersion) -> RtspRequest {
        RtspSetupRequest {
            target: "streamid=control/13/0".to_string(),
            session_id: self.session_id,
        }
        .into_request(server_version)
    }
}

#[derive(Debug)]
pub struct RtspSetupControlResponse {
    pub port: Option<u16>,
    pub session_id: String,
    /// Sunshine extension
    pub sunshine_connect_data: Option<u32>,
}
impl RtspSetupControlResponse {
    pub fn try_from_response(response: &RtspResponse) -> Result<Self, Error> {
        if response.message.status_code / 100 != 2 {
            return Err(Error::StatusCode {
                code: response.message.status_code,
                reason: response.message.status_message.clone(),
            });
        }

        let setup = RtspSetupResponse::try_from_response(response)?;

        // Parse the Sunshine control connect data extension if present
        let mut sunshine_connect_data = None;
        if let Some((_, value)) = response
            .options
            .iter()
            .find(|(key, _)| key == "X-SS-Connect-Data")
        {
            sunshine_connect_data = Some(parse_u32(ERROR_CONTEXT, "X-SS-Connect-Data", value)?);
        }

        Ok(Self {
            port: setup.port,
            session_id: setup.session_id,
            sunshine_connect_data,
        })
    }
}
