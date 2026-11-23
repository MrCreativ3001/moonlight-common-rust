use std::{fmt, str::FromStr};

use crate::{
    app::{App, AppId},
    error::Error,
    http::helper::parse_doc,
};
use moonlight_common_internal::parsing::parse_u32;
use roxmltree::Document;

use crate::http::{
    Endpoint, QueryBuilder, QueryBuilderError, QueryMap, Request, TextResponse,
    helper::{parse_xml_child_text, parse_xml_root_node},
};

pub struct AppListEndpoint;

impl Endpoint for AppListEndpoint {
    type Request = AppListRequest;
    type Response = AppListResponse;

    fn path() -> &'static str {
        "/applist"
    }

    fn https_required() -> bool {
        true
    }
}

#[derive(Debug, PartialEq)]
pub struct AppListRequest {}

impl Request for AppListRequest {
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

#[derive(Debug, Clone, PartialEq)]
pub struct AppListResponse {
    pub apps: Vec<App>,
}

impl TextResponse for AppListResponse {
    fn serialize_into(&self, body_writer: &mut impl fmt::Write) -> fmt::Result {
        // XML header + root
        body_writer.write_str(r#"<?xml version="1.0" encoding="utf-8"?>"#)?;
        body_writer.write_str(r#"<root status_code="200">"#)?;

        for app in &self.apps {
            // open app
            write!(body_writer, "<App>")?;

            // <IsHdrSupported>
            write!(
                body_writer,
                "<IsHdrSupported>{}</IsHdrSupported>",
                if app.is_hdr_supported { 1 } else { 0 }
            )?;

            // <AppTitle>
            write!(body_writer, "<AppTitle>{}</AppTitle>", app.title)?;

            // <ID>
            write!(body_writer, "<ID>{}</ID>", app.id.0)?;

            // close app
            write!(body_writer, "</App>")?;
        }

        // close root
        body_writer.write_str("</root>")?;

        Ok(())
    }
}

impl FromStr for AppListResponse {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        const ERROR_CONTEXT: &str = "http xml: app list";

        let doc = parse_doc(s)?;
        let root = parse_xml_root_node(&doc)?;

        let mut apps = Vec::new();

        for app_node in root
            .children()
            .filter(|node| node.tag_name().name() == "App")
        {
            let title = parse_xml_child_text(app_node, "AppTitle")?.to_string();

            let id = parse_u32(
                ERROR_CONTEXT,
                "App.ID",
                parse_xml_child_text(app_node, "ID")?,
            )
            .map(AppId)?;

            let is_hdr_supported = parse_u32(
                ERROR_CONTEXT,
                "App.IsHdrSupported",
                parse_xml_child_text(app_node, "IsHdrSupported").unwrap_or("0"),
            )? != 0;

            let app = App {
                id,
                title,
                is_hdr_supported,
            };
            apps.push(app);
        }

        Ok(AppListResponse { apps })
    }
}
