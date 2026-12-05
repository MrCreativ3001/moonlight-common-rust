use std::{fmt, str::FromStr};

use moonlight_common_types::{
    error::Error,
    http::{
        ClientInfo, DEFAULT_UNIQUE_ID, Endpoint, QueryBuilder, QueryBuilderError, QueryMap,
        QueryParam, Request, TextResponse,
    },
};

use crate::http::HttpsClient;

const HOSTPORT: &str = "sunshine";

struct TestEndpoint;

impl Endpoint for TestEndpoint {
    type Request = TestRequest;
    type Response = TestResponse;

    fn path() -> &'static str {
        "/test"
    }
    fn https_required() -> bool {
        false
    }
}

#[derive(Debug)]
struct TestRequest {
    data: String,
}

impl Request for TestRequest {
    fn append_query_params(
        &self,
        query_builder: &mut impl QueryBuilder,
    ) -> Result<(), QueryBuilderError> {
        query_builder.append(QueryParam {
            key: "data",
            value: &self.data,
        })?;
        Ok(())
    }
    fn from_query_params<Q>(query_map: &Q) -> Result<Self, Error>
    where
        Q: QueryMap,
    {
        let value = query_map.get("data")?;

        Ok(TestRequest {
            data: value.into_owned(),
        })
    }
}

#[derive(Debug, PartialEq)]
struct TestResponse {
    data: String,
}

impl FromStr for TestResponse {
    type Err = Error;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Ok(TestResponse {
            data: s.to_string(),
        })
    }
}

impl TextResponse for TestResponse {
    fn serialize_into(&self, body_writer: &mut impl fmt::Write) -> fmt::Result {
        body_writer.write_str(&self.data)?;
        Ok(())
    }
}

#[test]
fn http_request_text() {
    let request = TestRequest {
        data: "PING".to_string(),
    };
    let expected_text_request = "GET /test?uniqueid=0123456789ABCDEF&uuid=00000000-0000-4000-8000-000000000000&data=PING HTTP/1.1\r\nHost: sunshine\r\n\r\n";

    let client_info = ClientInfo {
        unique_id: DEFAULT_UNIQUE_ID.to_string(),
        uuid: uuid::Builder::from_random_bytes([0; _]).into_uuid(),
    };

    let mut client =
        HttpsClient::<TestEndpoint>::http(HOSTPORT, client_info.clone(), request).unwrap();

    let mut outgoing_data_len = 0;
    let mut outgoing_data = Vec::new();

    for _ in 0..1000 {
        outgoing_data.resize(outgoing_data_len + 1024, 0);
        let written = client
            .poll_write(&mut outgoing_data[outgoing_data_len..])
            .unwrap();
        outgoing_data_len += written;

        if written == 0 {
            break;
        }
    }

    // Truncate server send data
    outgoing_data.truncate(outgoing_data_len);

    assert_eq!(
        String::from_utf8(outgoing_data).unwrap(),
        expected_text_request,
        "Http Request didn't match"
    );
}

#[test]
fn http_response_text() {
    let expected_response = TestResponse {
        data: "PONG".to_string(),
    };
    let response = "HTTP/1.1 200 OK\r\nContent-Length: 4\r\n\r\nPONG";

    let client_info = ClientInfo {
        unique_id: DEFAULT_UNIQUE_ID.to_string(),
        uuid: uuid::Builder::from_random_bytes([0; _]).into_uuid(),
    };

    let request = TestRequest {
        data: "PING".to_string(),
    };

    let mut client =
        HttpsClient::<TestEndpoint>::http(HOSTPORT, client_info.clone(), request).unwrap();

    let mut outgoing_data = [0; 1024];
    let mut incoming_data = response.to_string().into_bytes();

    for _ in 0..1000 {
        client.poll_write(&mut outgoing_data).unwrap();

        let read_len = client.handle_read(&incoming_data).unwrap();
        incoming_data.drain(..read_len);

        if incoming_data.is_empty() {
            break;
        }
    }

    let response = client.poll_output_response().unwrap();

    assert_eq!(response, Some(expected_response), "Responses didn't match");
}

#[test]
fn http_response_text_without_content_length() {
    // See https://github.com/MrCreativ3001/moonlight-common-rust/issues/21

    let expected_response = TestResponse {
        data: "PONG".to_string(),
    };
    let response = "HTTP/1.1 200 OK\r\n\r\nPONG";

    let client_info = ClientInfo {
        unique_id: DEFAULT_UNIQUE_ID.to_string(),
        uuid: uuid::Builder::from_random_bytes([0; _]).into_uuid(),
    };

    let request = TestRequest {
        data: "PING".to_string(),
    };

    let mut client =
        HttpsClient::<TestEndpoint>::http(HOSTPORT, client_info.clone(), request).unwrap();

    let mut outgoing_data = [0; 1024];
    let mut incoming_data = response.to_string().into_bytes();

    for _ in 0..1000 {
        client.poll_write(&mut outgoing_data).unwrap();

        let read_len = client.handle_read(&incoming_data).unwrap();
        incoming_data.drain(..read_len);

        if incoming_data.is_empty() {
            break;
        }
    }
    client.handle_disconnect().unwrap();

    let response = client.poll_output_response().unwrap();

    assert_eq!(response, Some(expected_response), "Responses didn't match");
}
