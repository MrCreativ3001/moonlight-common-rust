use std::{
    net::{Ipv4Addr, Ipv6Addr},
    str::FromStr,
};

use moonlight_common_types::{
    error::Error,
    mac::MacAddress,
    server::{ServerState, ServerVersion},
};
use pem::Pem;
use uuid::Uuid;

pub(crate) fn parse_error(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    expected: &'static str,
    value: String,
) -> Error {
    if let Some(attribute) = attribute.into() {
        Error::InvalidAttribute {
            context,
            attribute,
            expected,
            got: value,
        }
    } else {
        Error::InvalidValue {
            context,
            expected,
            got: value,
        }
    }
}

pub(crate) fn parse_u32(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<u32, Error> {
    value.parse().map_err(|_| {
        parse_error(
            context,
            attribute,
            "a valid positive integer or 0 (u32)",
            value.to_string(),
        )
    })
}
pub(crate) fn parse_u16(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<u16, Error> {
    value.parse().map_err(|_| {
        parse_error(
            context,
            attribute,
            "a valid positive integer or 0 (u16)",
            value.to_string(),
        )
    })
}

pub(crate) fn parse_i32(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<i32, Error> {
    value.parse().map_err(|_| {
        parse_error(
            context,
            attribute,
            "a valid integer (i32)",
            value.to_string(),
        )
    })
}

pub(crate) fn parse_number_as_bool(
    context: &'static str,
    attribute: &'static str,
    value: &str,
) -> Result<bool, Error> {
    match value {
        "0" => Ok(false),
        "1" => Ok(true),
        _ => Err(Error::InvalidAttribute {
            context,
            attribute,
            expected: "0 or 1",
            got: value.to_string(),
        }),
    }
}

pub(crate) fn parse_ipv4(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<Ipv4Addr, Error> {
    value.parse().map_err(|_| {
        parse_error(
            context,
            attribute,
            "a valid ipv4 address",
            value.to_string(),
        )
    })
}

pub(crate) fn parse_ipv6(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<Ipv6Addr, Error> {
    value.parse().map_err(|_| {
        parse_error(
            context,
            attribute,
            "a valid ipv6 address",
            value.to_string(),
        )
    })
}

pub(crate) fn parse_mac(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<MacAddress, Error> {
    value
        .parse()
        .map_err(|_| parse_error(context, attribute, "a valid mac address", value.to_string()))
}

pub(crate) fn parse_uuid(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<Uuid, Error> {
    value
        .parse()
        .map_err(|_| parse_error(context, attribute, "a valid uuid", value.to_string()))
}

pub(crate) fn parse_server_version(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<ServerVersion, Error> {
    value.parse().map_err(|_| {
        parse_error(
            context,
            attribute,
            "a valid sunshine server version",
            value.to_string(),
        )
    })
}

pub(crate) fn parse_hex(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<Vec<u8>, Error> {
    hex::decode(value)
        .map_err(|_| parse_error(context, attribute, "valid hex bytes", value.to_string()))
}

pub(crate) fn parse_pem(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<Pem, Error> {
    Pem::from_str(value)
        .map_err(|_| parse_error(context, attribute, "a valid pem string", value.to_string()))
}

pub(crate) fn parse_server_state(
    context: &'static str,
    attribute: impl Into<Option<&'static str>>,
    value: &str,
) -> Result<ServerState, Error> {
    ServerState::from_str(value).map_err(|_| {
        parse_error(
            context,
            attribute,
            "a valid server state",
            value.to_string(),
        )
    })
}
