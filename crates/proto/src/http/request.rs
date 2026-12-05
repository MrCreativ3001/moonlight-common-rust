use std::io::Write as _;

use bytes::Bytes;
use http::{HeaderValue, Method, Uri, header};
use moonlight_common_internal::serialize::u32_to_str;
use moonlight_common_types::{
    error::Error,
    http::{ClientInfo, Endpoint, QueryBuilder, QueryBuilderError, QueryParam},
};
use tracing::{Level, debug, instrument};

struct StringQueryBuilder<'a> {
    is_first: bool,
    string: &'a mut String,
}

impl QueryBuilder for StringQueryBuilder<'_> {
    fn append(&mut self, param: QueryParam) -> Result<(), QueryBuilderError> {
        if !self.is_first {
            self.string.push('&');
        }
        self.is_first = false;

        self.string.push_str(param.key);
        self.string.push('=');
        self.string.push_str(param.value);

        Ok(())
    }
}

#[instrument(level = Level::TRACE, ret)]
pub fn create_request<E>(
    https: bool,
    hostport: &str,
    client_info: ClientInfo,
    request: &E::Request,
) -> Result<Vec<u8>, Error>
where
    E: Endpoint,
{
    let scheme = if https { "https" } else { "http" };

    let mut path_and_query = format!("{}?", E::path());

    let mut query_builder = StringQueryBuilder {
        is_first: true,
        string: &mut path_and_query,
    };

    // This cannot fail
    #[allow(clippy::unwrap_used)]
    moonlight_common_types::http::Request::append_query_params(&client_info, &mut query_builder)
        .unwrap();
    #[allow(clippy::unwrap_used)]
    moonlight_common_types::http::Request::append_query_params(request, &mut query_builder)
        .unwrap();

    let uri = Uri::builder()
        .authority(hostport)
        .path_and_query(path_and_query)
        .scheme(scheme)
        .build()
        .map_err(|err| Error::Other(err.into()))?;

    let request = http::Request::builder()
        .method(Method::GET)
        .uri(uri)
        .body(Bytes::new())
        .expect("failed to create http request");

    debug!(request = ?request, "created http request");

    let request = serialize_request(request);

    Ok(request)
}

fn serialize_request(mut request: http::Request<Bytes>) -> Vec<u8> {
    let mut buffer = Vec::default();

    // Write first lne
    let _ = write!(
        &mut buffer,
        "{} {} {:?}\r\n",
        request.method(),
        request
            .uri()
            .path_and_query()
            .map(|x| x.as_str())
            .unwrap_or("/"),
        request.version()
    );

    // Write Host
    let _ = write!(
        &mut buffer,
        "Host: {}",
        request.uri().authority().expect("no authority").host()
    );

    // Write content length if necessary
    if !request.body().is_empty() {
        let mut num_buffer = [0; _];
        let num_str = u32_to_str(request.body().len() as u32, &mut num_buffer);

        request.headers_mut().insert(
            header::CONTENT_LENGTH,
            HeaderValue::from_str(num_str).expect("couldn't put u32 into Content-Length header"),
        );
    }

    // Write other headers
    for (name, value) in request.headers() {
        let _ = write!(&mut buffer, "\r\n{name}: ");
        buffer.extend_from_slice(value.as_bytes());
    }

    // Write header end
    let _ = write!(&mut buffer, "\r\n\r\n");

    // Write payload
    buffer.extend_from_slice(request.body());

    buffer
}
