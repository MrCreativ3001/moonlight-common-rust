use crate::{
    rtsp::{RtspCommand, RtspProtocol, RtspRequest, RtspRequestMessage},
    sdp::client::ClientSessionDescription,
    server::ServerVersion,
};

pub struct RtspAnnounceRequest {
    pub sdp: ClientSessionDescription,
    pub session_id: String,
}

impl RtspAnnounceRequest {
    pub fn into_request(self, server_version: ServerVersion) -> RtspRequest {
        RtspRequest {
            message: RtspRequestMessage {
                command: RtspCommand::Announce,
                // See
                // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L939
                // https://github.com/moonlight-stream/moonlight-common-c/blob/b126e481a195fdc7152d211def17190e3434bcce/src/RtspConnection.c#L633-L634
                target: (if server_version >= ServerVersion::new(7, 1, 431, 0) {
                    "streamid=control/13/0"
                } else {
                    "streamid=video"
                })
                .to_string(),
                protocol: RtspProtocol::V1_0,
            },
            options: vec![
                ("Session".to_string(), self.session_id),
                ("Content-Type".to_string(), "application/sdp".to_string()),
            ],
            payload: Some(format!("{}", self.sdp.into_sdp())),
        }
    }
}
