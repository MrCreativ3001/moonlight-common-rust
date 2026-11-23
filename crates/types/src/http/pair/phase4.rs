use std::{fmt, str::FromStr};

use crate::{error::Error, http::helper::parse_doc};
use moonlight_common_internal::parsing::parse_hex;
use roxmltree::Document;

use crate::http::{
    QueryBuilder, QueryBuilderError, QueryMap, QueryParam, Request, TextResponse,
    helper::parse_xml_root_node, pair::parse_xml_child_paired,
};

#[derive(Debug, Clone, PartialEq)]
pub struct PairPhase4Request {
    pub device_name: String,
    pub client_pairing_secret: Vec<u8>,
}

impl Request for PairPhase4Request {
    fn append_query_params(
        &self,
        query_builder: &mut impl QueryBuilder,
    ) -> Result<(), QueryBuilderError> {
        query_builder.append(QueryParam {
            key: "devicename",
            value: &self.device_name,
        })?;
        query_builder.append(QueryParam {
            key: "updateState",
            value: "1",
        })?;

        let client_pairing_secret_str = hex::encode_upper(&self.client_pairing_secret);
        query_builder.append(QueryParam {
            key: "clientpairingsecret",
            value: &client_pairing_secret_str,
        })?;

        Ok(())
    }

    fn from_query_params<Q>(query_map: &Q) -> Result<Self, Error>
    where
        Q: QueryMap,
    {
        const ERROR_CONTEXT: &str = "http query: pair 4";

        let device_name = query_map.get("devicename")?;

        // TODO: check update_state?
        // let update_state: i32 = query_map.get("updateState")?.parse()?;

        let client_pairing_secret_hex = query_map.get("clientpairingsecret")?;
        let client_pairing_secret = parse_hex(
            ERROR_CONTEXT,
            "clientpairingsecret",
            &client_pairing_secret_hex,
        )?;

        Ok(Self {
            device_name: device_name.into_owned(),
            client_pairing_secret,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PairPhase4Response {
    pub paired: bool,
}

impl TextResponse for PairPhase4Response {
    fn serialize_into(&self, body_writer: &mut impl fmt::Write) -> fmt::Result {
        // XML header + root
        body_writer.write_str(r#"<?xml version="1.0" encoding="utf-8"?>"#)?;
        body_writer.write_str(r#"<root status_code="200">"#)?;

        // <paired>
        write!(
            body_writer,
            "<paired>{}</paired>",
            if self.paired { 1 } else { 0 }
        )?;

        // close root
        body_writer.write_str("</root>")?;

        Ok(())
    }
}

impl FromStr for PairPhase4Response {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const ERROR_CONTEXT: &str = "http xml: pair 4";

        let doc = parse_doc(s)?;
        let root = parse_xml_root_node(&doc)?;

        let paired = parse_xml_child_paired(ERROR_CONTEXT, root)?;

        Ok(Self { paired })
    }
}
