use std::{fmt, str::FromStr};

use bytes::Bytes;
use moonlight_common_crypto::{
    Certificate, CryptoProvider, PrivateKey, TlsConnection, TlsProvider,
    disabled::CRYPTO_PROVIDER_DISABLED,
};
use moonlight_common_types::{
    error::Error,
    http::{
        ClientInfo, DEFAULT_UNIQUE_ID, Endpoint, QueryBuilder, QueryBuilderError, QueryMap,
        QueryParam, Request, TextResponse,
    },
};

use crate::{http::HttpsClient, tests::init};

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

#[derive(Debug)]
struct PlaintextTlsProvider;

impl TlsProvider for PlaintextTlsProvider {
    fn new_client(
        &self,
        _server_name: &str,
        _client_certificate: Certificate,
        _client_private_key: PrivateKey,
        _server_certificate: Certificate,
    ) -> Result<Box<dyn TlsConnection>, Error> {
        Ok(Box::new(PlaintextTls {
            max_chunk_len: 8,
            pending_read: Default::default(),
            pending_write: Default::default(),
        }))
    }
}

#[derive(Debug)]
struct PlaintextTls {
    max_chunk_len: usize,
    pending_read: Vec<u8>,
    pending_write: Vec<u8>,
}

impl TlsConnection for PlaintextTls {
    fn write_tls(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        // Force smaller chunks
        let len = usize::min(bytes.len(), self.max_chunk_len);

        self.pending_read.extend_from_slice(&bytes[0..len]);
        Ok(len)
    }
    fn read_plaintext(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        // Force smaller chunks
        let len = usize::min(
            usize::min(bytes.len(), self.pending_read.len()),
            self.max_chunk_len,
        );

        bytes[0..len].copy_from_slice(&self.pending_read[0..len]);
        self.pending_read.drain(0..len);

        Ok(len)
    }

    fn write_plaintext(&mut self, bytes: &[u8]) -> Result<usize, Error> {
        // Force smaller chunks
        let len = usize::min(bytes.len(), self.max_chunk_len);

        self.pending_write.extend_from_slice(&bytes[0..len]);
        Ok(len)
    }
    fn read_tls(&mut self, bytes: &mut [u8]) -> Result<usize, Error> {
        // Force smaller chunks
        let len = usize::min(
            usize::min(bytes.len(), self.pending_write.len()),
            self.max_chunk_len,
        );

        bytes[0..len].copy_from_slice(&self.pending_write[0..len]);
        self.pending_write.drain(0..len);

        Ok(len)
    }
}

const CLEAR_TEXT_CRYPTO_PROVIDER: CryptoProvider = CryptoProvider {
    aes_128_provider: CRYPTO_PROVIDER_DISABLED.aes_128_provider,
    aes_128_gcm_provider: CRYPTO_PROVIDER_DISABLED.aes_128_gcm_provider,
    aes_128_cbc_provider: CRYPTO_PROVIDER_DISABLED.aes_128_cbc_provider,
    sha1_provider: CRYPTO_PROVIDER_DISABLED.sha1_provider,
    sha256_provider: CRYPTO_PROVIDER_DISABLED.sha256_provider,
    certificate_provider: CRYPTO_PROVIDER_DISABLED.certificate_provider,
    signature_rsa_pkcs1_sha256_provider: CRYPTO_PROVIDER_DISABLED
        .signature_rsa_pkcs1_sha256_provider,
    tls_provider: &PlaintextTlsProvider,
    random_provider: CRYPTO_PROVIDER_DISABLED.random_provider,
};

fn plaintext_request_text(
    mut create_client: impl FnMut(&str, ClientInfo, TestRequest) -> HttpsClient<TestEndpoint>,
) {
    let request = TestRequest {
        data: "PING".to_string(),
    };
    let expected_text_request = "GET /test?uniqueid=0123456789ABCDEF&uuid=00000000-0000-4000-8000-000000000000&data=PING HTTP/1.1\r\nHost: sunshine\r\n\r\n";

    let client_info = ClientInfo {
        unique_id: DEFAULT_UNIQUE_ID.to_string(),
        uuid: uuid::Builder::from_random_bytes([0; _]).into_uuid(),
    };

    let mut client = create_client(HOSTPORT, client_info, request);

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
fn http_request_text() {
    init();

    plaintext_request_text(|hostport, client_info, request| {
        HttpsClient::<TestEndpoint>::http(hostport, client_info, request).unwrap()
    });
}

#[test]
fn https_request_text() {
    init();

    plaintext_request_text(|hostport, client_info, request| {
        HttpsClient::<TestEndpoint>::https(
            hostport,
            client_info.clone(),
            request,
            Certificate { der: Bytes::new() },
            PrivateKey { der: Bytes::new() },
            Certificate { der: Bytes::new() },
            &CLEAR_TEXT_CRYPTO_PROVIDER,
        )
        .unwrap()
    });
}

fn plaintext_response_text(
    mut create_client: impl FnMut(&str, ClientInfo, TestRequest) -> HttpsClient<TestEndpoint>,
) {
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

    let mut client = create_client(HOSTPORT, client_info, request);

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
fn http_response_text() {
    init();

    plaintext_response_text(|hostport, client_info, request| {
        HttpsClient::http(hostport, client_info, request).unwrap()
    });
}

#[test]
fn https_response_text() {
    init();

    plaintext_response_text(|hostport, client_info, request| {
        HttpsClient::<TestEndpoint>::https(
            hostport,
            client_info.clone(),
            request,
            Certificate { der: Bytes::new() },
            PrivateKey { der: Bytes::new() },
            Certificate { der: Bytes::new() },
            &CLEAR_TEXT_CRYPTO_PROVIDER,
        )
        .unwrap()
    });
}

fn plaintext_response_text_without_content_length(
    mut create_client: impl FnMut(&str, ClientInfo, TestRequest) -> HttpsClient<TestEndpoint>,
) {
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

    let mut client = create_client(HOSTPORT, client_info, request);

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

#[test]
fn http_response_text_without_content_length() {
    init();

    plaintext_response_text_without_content_length(|hostport, client_info, request| {
        HttpsClient::http(hostport, client_info, request).unwrap()
    });
}

#[test]
fn https_response_text_without_content_length() {
    init();

    plaintext_response_text_without_content_length(|hostport, client_info, request| {
        HttpsClient::<TestEndpoint>::https(
            hostport,
            client_info.clone(),
            request,
            Certificate { der: Bytes::new() },
            PrivateKey { der: Bytes::new() },
            Certificate { der: Bytes::new() },
            &CLEAR_TEXT_CRYPTO_PROVIDER,
        )
        .unwrap()
    });
}
