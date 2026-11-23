use tracing::warn;

use crate::{
    rtsp::{RtspCommand, RtspProtocol, RtspRequest, RtspRequestMessage},
    server::ServerVersion,
};

pub struct RtspPlayRequest {
    pub session_id: String,
}

impl RtspPlayRequest {
    pub fn into_request(self, server_version: ServerVersion) -> RtspRequest {
        if server_version.is_nvidia_software() && server_version < ServerVersion::new(7, 1, 431, 0)
        {
            // See
            // https://github.com/moonlight-stream/moonlight-common-c/blob/3a377e7d7be7776d68a57828ae22283144285f90/src/RtspConnection.c#L1330-L1390
            warn!(
                "The stream might not fully start because this implementation doesn't support this version of nvidia game stream."
            );
        }

        RtspRequest {
            message: RtspRequestMessage {
                command: RtspCommand::Play,
                target: "/".to_string(),
                protocol: RtspProtocol::V1_0,
            },
            options: vec![("Session".to_string(), self.session_id)],
            payload: None,
        }
    }
}
