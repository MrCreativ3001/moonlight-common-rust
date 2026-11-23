use std::{fmt, fmt::Write as _, net::Ipv4Addr, str::FromStr};

use crate::{
    error::Error,
    http::helper::parse_doc,
    mac::MacAddress,
    server::{ServerState, ServerType, ServerVersion, apollo::ApolloPermissions},
    video::ServerCodecModeSupport,
};
use moonlight_common_internal::parsing::{
    parse_ipv4, parse_number_as_bool, parse_u16, parse_u32, parse_uuid,
};
use roxmltree::Document;
use tracing::warn;
use uuid::Uuid;

use crate::http::{
    Endpoint, QueryBuilder, QueryBuilderError, QueryMap, Request, TextResponse,
    helper::{fmt_write_to_buffer, parse_xml_child_text, parse_xml_root_node, serialize_text_xml},
};

/// Queries information about the host.
///
/// Some information might be hidden if the client is not authenticated over https.
/// This might include:
/// - mac address
pub struct ServerInfoEndpoint;

impl Endpoint for ServerInfoEndpoint {
    type Request = ServerInfoRequest;
    type Response = ServerInfoResponse;

    fn path() -> &'static str {
        "/serverinfo"
    }

    fn https_required() -> bool {
        false
    }
}

#[derive(Debug, PartialEq)]
pub struct ServerInfoRequest {}

impl Request for ServerInfoRequest {
    fn append_query_params(
        &self,
        _query_builder: &mut impl QueryBuilder,
    ) -> Result<(), QueryBuilderError> {
        Ok(())
    }
    fn from_query_params<Q>(_query_map: &Q) -> Result<Self, Error>
    where
        Q: QueryMap,
    {
        Ok(Self {})
    }
}

/// References:
/// - Moonlight Embedded: <https://github.com/moonlight-stream/moonlight-embedded/blob/775444287305849ebdf4736c75298ad0713e2d5d/libgamestream/client.c#L167-L269>
#[derive(Debug, Clone, PartialEq)]
pub struct ServerInfoResponse {
    pub host_name: String,
    pub app_version: ServerVersion,
    pub gfe_version: String,
    pub unique_id: Uuid,
    pub https_port: u16,
    /// The external port of the server.
    ///
    /// References:
    /// - Moonshine is empty: <https://github.com/hgaiser/moonshine/blob/91602b5bcfed0a5189d97ed3e8ca6bf6bcae0ca0/moonshine-core/src/webserver/mod.rs#L576>
    pub external_port: Option<u16>,
    pub max_luma_pixels_hevc: u32,
    pub mac: Option<MacAddress>,
    pub local_ip: Ipv4Addr,
    pub server_codec_mode_support: ServerCodecModeSupport,
    pub paired: bool,
    pub current_game: u32,
    pub state: ServerState,
    /// Apollo Extension
    ///
    /// Permissions this client has.
    pub apollo_permissions: Option<ApolloPermissions>,
    /// Apollo Extension
    ///
    /// The first option means that it is supported and the second inner option says if the value is present.
    ///
    /// TODO: figure out what this is
    pub apollo_game_uuid: Option<Option<Uuid>>,
    /// Foundation Extension
    ///
    /// The version of Foundation Sunshine
    ///
    /// References:
    /// - <https://github.com/AlkaidLab/foundation-sunshine/blob/798d57e693f14769533abd8be43c2b82f5ca0957/src/nvhttp.cpp#L988>
    pub foundation_sunshine_version: Option<String>,
    /// Foundation Extension
    ///
    /// A version identifier for the current app list.
    ///
    /// This value is used for cache validation: if the ETag matches the
    /// client’s cached value, the app list has not changed and does not
    /// need to be re-fetched.
    ///
    /// References:
    /// - <https://github.com/AlkaidLab/foundation-sunshine/blob/798d57e693f14769533abd8be43c2b82f5ca0957/src/nvhttp.cpp#L1053>
    pub foundation_app_list_etag: Option<String>,
}

impl TextResponse for ServerInfoResponse {
    fn serialize_into(&self, body_writer: &mut impl fmt::Write) -> fmt::Result {
        // XML header + root
        body_writer.write_str(r#"<?xml version="1.0" encoding="utf-8"?>"#)?;
        body_writer.write_str(r#"<root status_code="200">"#)?;

        // <hostname>
        body_writer.write_str("<hostname>")?;
        serialize_text_xml(body_writer, &self.host_name)?;
        body_writer.write_str("</hostname>")?;

        // <appversion>
        body_writer.write_str("<appversion>")?;
        write!(body_writer, "{}", self.app_version)?;
        body_writer.write_str("</appversion>")?;

        // <GfeVersion>
        body_writer.write_str("<GfeVersion>")?;
        serialize_text_xml(body_writer, &self.gfe_version)?;
        body_writer.write_str("</GfeVersion>")?;

        // <SunshineVersion> (Foundation Extension)
        if let Some(foundation_sunshine_version) = &self.foundation_sunshine_version {
            body_writer.write_str("<SunshineVersion>")?;
            serialize_text_xml(body_writer, foundation_sunshine_version)?;
            body_writer.write_str("</SunshineVersion>")?;
        }

        // <uniqueid>
        body_writer.write_str("<uniqueid>")?;
        write!(body_writer, "{:X}", self.unique_id)?;
        body_writer.write_str("</uniqueid>")?;

        // <HttpsPort>
        write!(body_writer, "<HttpsPort>{}</HttpsPort>", self.https_port)?;

        // <ExternalPort>
        if let Some(external_port) = self.external_port {
            write!(
                body_writer,
                "<ExternalPort>{}</ExternalPort>",
                external_port
            )?;
        }

        // <MaxLumaPixelsHEVC>
        write!(
            body_writer,
            "<MaxLumaPixelsHEVC>{}</MaxLumaPixelsHEVC>",
            self.max_luma_pixels_hevc
        )?;

        // <mac>
        body_writer.write_str("<mac>")?;
        match &self.mac {
            Some(mac) => write!(body_writer, "{mac:X}")?,
            None => body_writer.write_str("00:00:00:00:00:00")?,
        }
        body_writer.write_str("</mac>")?;

        // <Permission> (Apollo extension)
        if let Some(permissions) = &self.apollo_permissions {
            write!(
                body_writer,
                "<Permission>{}</Permission>",
                permissions.bits()
            )?;
        }

        // <LocalIP>
        body_writer.write_str("<LocalIP>")?;
        // max ip characters, "255.255.255.255", len = 16
        let mut buffer = [0; 16];
        let ip = fmt_write_to_buffer(&mut buffer, |f| {
            write!(f, "{}", self.local_ip).expect("failed to write ip")
        });

        serialize_text_xml(body_writer, ip)?;
        body_writer.write_str("</LocalIP>")?;

        // <ServerCodecModeSupport>
        write!(
            body_writer,
            "<ServerCodecModeSupport>{}</ServerCodecModeSupport>",
            self.server_codec_mode_support.bits()
        )?;

        // <PairStatus>
        let pair_value = if self.paired { 1 } else { 0 };
        write!(body_writer, "<PairStatus>{pair_value}</PairStatus>")?;

        // <currentgame>
        write!(
            body_writer,
            "<currentgame>{}</currentgame>",
            self.current_game
        )?;

        // <currentgameuuid>
        if let Some(game_uuid) = self.apollo_game_uuid {
            match game_uuid {
                None => {
                    body_writer.write_str("<currentgameuuid/>")?;
                }
                Some(game_uuid) => {
                    write!(
                        body_writer,
                        "<currentgameuuid>{:X}</currentgameuuid>",
                        game_uuid
                    )?;
                }
            }
        }

        // <state>
        body_writer.write_str("<state>")?;
        serialize_text_xml(body_writer, self.state.as_str())?;
        body_writer.write_str("</state>")?;

        // <appListEtag> (Foundation Extension)
        if let Some(foundation_app_list_etag) = &self.foundation_app_list_etag {
            body_writer.write_str("<appListEtag>")?;
            serialize_text_xml(body_writer, foundation_app_list_etag)?;
            body_writer.write_str("</appListEtag>")?;
        }

        // close root
        body_writer.write_str("</root>")?;

        Ok(())
    }
}

impl FromStr for ServerInfoResponse {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const ERROR_CONTEXT: &str = "http xml: server info";

        let doc = parse_doc(s)?;
        let root = parse_xml_root_node(&doc)?;

        let state_string = parse_xml_child_text(root, "state")?.to_string();

        let mac = match parse_xml_child_text(root, "mac") {
            Ok(mac) => match mac.parse::<MacAddress>() {
                Ok(mac) if mac == MacAddress::from_bytes([0u8; 6]) => None,
                Ok(mac) => Some(mac),
                Err(err) => return Err(err.with_context(ERROR_CONTEXT, "mac", mac)),
            },
            Err(_) => {
                warn!("failed to get mac from host response");
                None
            }
        };

        let external_port = match parse_xml_child_text(root, "ExternalPort") {
            Ok(external_port) => {
                if external_port.is_empty() {
                    None
                } else {
                    let external_port: u16 =
                        parse_u16(ERROR_CONTEXT, "ExternalPort", external_port)?;

                    Some(external_port)
                }
            }
            Err(err) => {
                warn!(error = %err, "failed to get external port from host response");
                None
            }
        };

        let app_version = parse_xml_child_text(root, "appversion")?;
        let mut app_version = app_version
            .parse::<ServerVersion>()
            .map_err(|err| err.with_context(ERROR_CONTEXT, "appversion", app_version))?;

        let apollo_game_uuid = match parse_xml_child_text(root, "currentgameuuid") {
            Ok(value) => Some(Some(parse_uuid(ERROR_CONTEXT, "currentgameuuid", value)?)),
            Err(Error::InvalidValue { .. }) => Some(None),
            Err(_) => None,
        };
        // https://github.com/ClassicOldSong/Apollo/blob/a40b179886856bba1dfe311f430a25b9f3c44390/src/nvhttp.cpp#L931
        let apollo_permissions = match parse_xml_child_text(root, "Permission") {
            Ok(permissions) => Some(ApolloPermissions::from_bits_truncate(parse_u32(
                ERROR_CONTEXT,
                "Permission",
                permissions,
            )?)),
            Err(_) => None,
        };
        if apollo_permissions.is_some() || apollo_game_uuid.is_some() {
            app_version.server_type = ServerType::Apollo;
        }

        // https://github.com/AlkaidLab/foundation-sunshine/blob/798d57e693f14769533abd8be43c2b82f5ca0957/src/nvhttp.cpp#L988
        let foundation_sunshine_version = match parse_xml_child_text(root, "SunshineVersion") {
            Ok(foundation_sunshine_version) => Some(foundation_sunshine_version.to_owned()),
            Err(_) => None,
        };
        let foundation_app_list_etag = match parse_xml_child_text(root, "appListEtag") {
            Ok(foundation_sunshine_app_list_etag) => {
                Some(foundation_sunshine_app_list_etag.to_owned())
            }
            Err(_) => None,
        };
        if foundation_sunshine_version.is_some() || foundation_app_list_etag.is_some() {
            if apollo_permissions.is_some() {
                warn!(
                    "Got a \"/serverinfo\" response that could both match an Apollo host and Sunshine Foundation host. This could lead to incorrect feature detection."
                );
            }

            app_version.server_type = ServerType::FoundationSunshine;
        }

        // Real Nvidia host software (GeForce Experience and RTX Experience) both use the 'Mjolnir'
        // codename in the state field and no version of Sunshine does.
        if state_string.contains("Mjolnir") {
            app_version.server_type = ServerType::NvidiaGameStream;
        }

        let state = state_string
            .parse::<ServerState>()
            .map_err(|err| err.with_context(ERROR_CONTEXT, "state", &state_string))?;

        Ok(ServerInfoResponse {
            host_name: parse_xml_child_text(root, "hostname")?.to_string(),
            app_version,
            gfe_version: parse_xml_child_text(root, "GfeVersion")?.to_string(),
            foundation_sunshine_version,
            unique_id: parse_uuid(
                ERROR_CONTEXT,
                "unique_id",
                parse_xml_child_text(root, "uniqueid")?,
            )?,
            https_port: parse_u16(
                ERROR_CONTEXT,
                "HttpsPort",
                parse_xml_child_text(root, "HttpsPort")?,
            )?,
            external_port,
            max_luma_pixels_hevc: parse_u32(
                ERROR_CONTEXT,
                "MaxLumaPixelsHEVC",
                parse_xml_child_text(root, "MaxLumaPixelsHEVC")?,
            )?,
            mac,
            local_ip: parse_ipv4(
                ERROR_CONTEXT,
                "LocalIP",
                parse_xml_child_text(root, "LocalIP")?,
            )?,
            server_codec_mode_support: ServerCodecModeSupport::from_bits_retain(parse_u32(
                ERROR_CONTEXT,
                "ServerCodecModeSupport",
                parse_xml_child_text(root, "ServerCodecModeSupport")?,
            )?),
            paired: parse_number_as_bool(
                ERROR_CONTEXT,
                "paired",
                parse_xml_child_text(root, "PairStatus")?,
            )?,
            current_game: parse_u32(
                ERROR_CONTEXT,
                "currentgame",
                parse_xml_child_text(root, "currentgame")?,
            )?,
            // TODO: moonshine can be detected like that: https://github.com/hgaiser/moonshine/blob/91602b5bcfed0a5189d97ed3e8ca6bf6bcae0ca0/moonshine-core/src/webserver/mod.rs#L591-L596
            state,
            apollo_permissions,
            apollo_game_uuid,
            foundation_app_list_etag,
        })
    }
}
