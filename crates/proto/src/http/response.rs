use std::str::FromStr;

use bytes::Bytes;
use http::{HeaderName, HeaderValue, Response, StatusCode};
use moonlight_common_types::error::Error;
use tracing::{Level, debug, instrument, trace, warn};

#[instrument(level = Level::TRACE, skip(buffer), fields(buffer_len = buffer.len()), ret)]
pub fn parse_response(
    buffer: &[u8],
    response_finished: bool,
) -> Result<Option<Response<Bytes>>, Error> {
    let mut headers = [httparse::EMPTY_HEADER; 64];
    let mut response = httparse::Response::new(&mut headers);
    let httparse::Status::Complete(headers_len) = response
        .parse(buffer)
        .map_err(|err| Error::Other(err.into()))?
    else {
        return Ok(None);
    };

    trace!(buffer = ?buffer, response = ?response, headers_len = %headers_len, "successfully parsed http response");

    let mut content_len = None;
    for header in response.headers.iter() {
        if header.name.eq_ignore_ascii_case("content-length") {
            if let Some(len) = str::from_utf8(header.value)
                .ok()
                .and_then(|value| value.parse::<u32>().ok())
            {
                content_len = Some(len as usize);
            } else {
                warn!(header = ?header, "failed to parse Content-Length header");
            }
        }
    }

    let body = if let Some(content_len) = content_len {
        let Some(content) = buffer.get(headers_len..(headers_len + content_len)) else {
            return Ok(None);
        };

        content
    } else {
        // See https://github.com/MrCreativ3001/moonlight-common-rust/issues/21
        if response_finished {
            // After server disconnect without Content-Len the rest of the response should be returned as body
            &buffer[headers_len..]
        } else {
            // Wait until disconnect when no content-len header exists
            return Ok(None);
        }
    };

    // Move from httparse::Response into owned Response
    let mut out = Response::builder();

    if let Some(code) = response.code {
        match StatusCode::from_u16(code) {
            Ok(code) => {
                out = out.status(code);
            }
            Err(err) => {
                warn!(error = %err, status_code = %code, "invalid status code");
            }
        }
    }
    for header in response.headers.iter() {
        let name = match HeaderName::from_str(header.name) {
            Ok(value) => value,
            Err(err) => {
                warn!(error = %err, header_name = ?header.name, "failed to parse header name");
                continue;
            }
        };
        let value = match HeaderValue::from_bytes(header.value) {
            Ok(value) => value,
            Err(err) => {
                warn!(error = %err, header_name = ?name, header_value_raw = ?header.value, "failed to parse header value");
                continue;
            }
        };

        out = out.header(name, value);
    }

    if body.len() > 4000 {
        debug!(response = ?response, body = %"BYTES", body_len = body.len(), "parsed http response");
    } else {
        debug!(response = ?response, body = ?String::from_utf8_lossy(body), "parsed http response");
    }

    Ok(Some(
        out.body(Bytes::copy_from_slice(body))
            .expect("failed to finish response"),
    ))
}
