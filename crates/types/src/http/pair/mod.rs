//! Moonlilght Pairing
//!
//! References:
//! - <https://games-on-whales.github.io/wolf/stable/protocols/http-pairing.html>
//! - Moonlight-Embedded: <https://github.com/moonlight-stream/moonlight-embedded/blob/master/libgamestream/client.c#L426>

use std::{
    fmt::{self, Debug, Display},
    str::FromStr,
};

use crate::error::Error;
use moonlight_common_internal::parsing::parse_i32;
use roxmltree::Node;

use crate::http::{
    Endpoint, QueryBuilder, QueryBuilderError, QueryMap, Request, TextResponse,
    helper::parse_xml_child_text,
    pair::{
        phase1::{PairPhase1Request, PairPhase1Response},
        phase2::{PairPhase2Request, PairPhase2Response},
        phase3::{PairPhase3Request, PairPhase3Response},
        phase4::{PairPhase4Request, PairPhase4Response},
        phase5::PairPhase5Request,
    },
};

pub mod phase1;
pub mod phase2;
pub mod phase3;
pub mod phase4;
pub mod phase5;

#[cfg(test)]
mod tests;

/// A pin which contains four values in the range 0..10
#[derive(Clone, Copy)]
pub struct PairPin {
    numbers: [u8; 4],
}

impl PairPin {
    pub fn new(n1: u8, n2: u8, n3: u8, n4: u8) -> Option<Self> {
        let range = 0..10;

        if range.contains(&n1) && range.contains(&n2) && range.contains(&n3) && range.contains(&n4)
        {
            return Some(Self {
                numbers: [n1, n2, n3, n4],
            });
        }

        None
    }

    pub fn from_array(numbers: [u8; 4]) -> Option<Self> {
        Self::new(numbers[0], numbers[1], numbers[2], numbers[3])
    }

    pub fn n(&self, index: usize) -> Option<u8> {
        self.numbers.get(index).copied()
    }
    pub fn n1(&self) -> u8 {
        self.numbers[0]
    }
    pub fn n2(&self) -> u8 {
        self.numbers[1]
    }
    pub fn n3(&self) -> u8 {
        self.numbers[2]
    }
    pub fn n4(&self) -> u8 {
        self.numbers[3]
    }

    pub fn array(&self) -> [u8; 4] {
        self.numbers
    }
}

impl Display for PairPin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}{}{}", self.n1(), self.n2(), self.n3(), self.n4())
    }
}
impl Debug for PairPin {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "PairPin(")?;
        Display::fmt(&self, f)?;
        write!(f, ")")?;

        Ok(())
    }
}

pub const SALT_LENGTH: usize = 16;
pub const CHALLENGE_LENGTH: usize = 16;

///
/// The [Endpoint] used for pairing.
///
/// This endpoint will be called multiple times from the same client for pairing in different phases.
///
/// The last request (pairing phase 5) MUST be made over https in order to make sure that the certificate can make https requests.
///
/// References:
/// - Wolf: <https://games-on-whales.github.io/wolf/stable/protocols/http-pairing.html>
pub struct PairEndpoint;

impl Endpoint for PairEndpoint {
    type Request = PairRequest;
    type Response = PairResponse;

    fn https_required() -> bool {
        false
    }

    fn path() -> &'static str {
        "/pair"
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PairRequest {
    Phase1(PairPhase1Request),
    Phase2(PairPhase2Request),
    Phase3(PairPhase3Request),
    Phase4(PairPhase4Request),
    Phase5(PairPhase5Request),
}

impl Request for PairRequest {
    fn append_query_params(
        &self,
        query_builder: &mut impl QueryBuilder,
    ) -> Result<(), QueryBuilderError> {
        match self {
            PairRequest::Phase1(request) => request.append_query_params(query_builder),
            PairRequest::Phase2(request) => request.append_query_params(query_builder),
            PairRequest::Phase3(request) => request.append_query_params(query_builder),
            PairRequest::Phase4(request) => request.append_query_params(query_builder),
            PairRequest::Phase5(request) => request.append_query_params(query_builder),
        }
    }

    fn from_query_params<Q>(query_map: &Q) -> Result<Self, Error>
    where
        Q: QueryMap,
    {
        let phrase = query_map.get("phrase").ok();
        let phrase = phrase.as_deref();

        if phrase == Some("getservercert") {
            PairPhase1Request::from_query_params(query_map).map(Self::Phase1)
        } else if query_map.has("clientchallenge") {
            PairPhase2Request::from_query_params(query_map).map(Self::Phase2)
        } else if query_map.has("serverchallengeresp") {
            PairPhase3Request::from_query_params(query_map).map(Self::Phase3)
        } else if query_map.has("clientpairingsecret") {
            PairPhase4Request::from_query_params(query_map).map(Self::Phase4)
        } else if phrase == Some("pairchallenge") {
            PairPhase5Request::from_query_params(query_map).map(Self::Phase5)
        } else {
            Err(Error::InvalidValue {
                context: "http query: pair (no phase)",
                expected: "any important attribute that relates to the phase",
                got: phrase.unwrap_or("none").to_string(),
            })
        }
    }
}

#[derive(Debug)]
pub enum PairResponse {
    Phase1(PairPhase1Response),
    Phase2(PairPhase2Response),
    Phase3(PairPhase3Response),
    /// Phase 5 is also Phase 4 because both have the same structure and data
    Phase4(PairPhase4Response),
}

impl TextResponse for PairResponse {
    fn serialize_into(&self, body_writer: &mut impl fmt::Write) -> fmt::Result {
        match self {
            PairResponse::Phase1(response) => response.serialize_into(body_writer),
            PairResponse::Phase2(response) => response.serialize_into(body_writer),
            PairResponse::Phase3(response) => response.serialize_into(body_writer),
            PairResponse::Phase4(response) => response.serialize_into(body_writer),
        }
    }
}

impl FromStr for PairResponse {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        if s.contains("plaincert") {
            PairPhase1Response::from_str(s).map(Self::Phase1)
        } else if s.contains("challengeresponse") {
            PairPhase2Response::from_str(s).map(Self::Phase2)
        } else if s.contains("pairingsecret") {
            PairPhase3Response::from_str(s).map(Self::Phase3)
        } else {
            PairPhase4Response::from_str(s).map(Self::Phase4)
        }
    }
}

fn parse_xml_child_paired<'doc, 'node>(
    context: &'static str,
    list_node: Node<'node, 'doc>,
) -> Result<bool, Error> {
    let paired: i32 = parse_i32(
        context,
        "paired",
        parse_xml_child_text(list_node, "paired")?,
    )?;
    Ok(paired == 1)
}
