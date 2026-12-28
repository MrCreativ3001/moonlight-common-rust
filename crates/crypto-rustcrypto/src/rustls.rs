use std::sync::Arc;

use moonlight_common_crypto::rustls_0_23::{DefaultRustlsConnector, RustlsConnector};

#[derive(Debug)]
pub struct CustomConnector;

impl RustlsConnector for CustomConnector {
    #[allow(unreachable_code)]
    fn rustls_provider()
    -> Result<Arc<rustls_0_23::crypto::CryptoProvider>, moonlight_common_types::error::Error> {
        #[cfg(feature = "rustls-ring")]
        {
            #[allow(deprecated)]
            return Ok(Arc::new(rustls_0_23::crypto::ring::default_provider()));
        }

        DefaultRustlsConnector::rustls_provider()
    }
}

#[cfg(all(test, feature = "rustls-ring"))]
#[allow(deprecated, clippy::unwrap_used)]
mod tests {
    use std::{
        io::{Cursor, Read},
        str::FromStr,
        sync::{Arc, LazyLock},
        time::Duration,
    };

    use bytes::Bytes;
    use der::{Decode, Encode};
    use moonlight_common_crypto::{Certificate, PrivateKey};
    use moonlight_common_types::error::Error;
    use pkcs8::{DecodePrivateKey, EncodePrivateKey};
    use rsa::{RsaPrivateKey, pkcs1v15::SigningKey};
    use rustls_0_23::{
        CertificateError, RootCertStore,
        client::{WebPkiServerVerifier, danger::ServerCertVerifier},
        pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime},
    };
    use sha2::Sha256;
    use x509_cert::{
        builder::{Builder, CertificateBuilder, Profile},
        ext::pkix::BasicConstraints,
        name::Name,
        serial_number::SerialNumber,
        time::Validity,
    };

    // Pre-generated test-only 2048-bit RSA keys so tests don't spend minutes generating primes
    // in unoptimized debug builds.
    const TEST_KEY_1_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIIEvgIBADANBgkqhkiG9w0BAQEFAASCBKgwggSkAgEAAoIBAQDaaZSg+rJsdNJE
/LSx3N8CR/4mDemz82vM69pwLjJK0mcxojeYgeINDOYerRtmeNeJziuRZ61kgoQf
+vNxZHCb9ts4jRu7Y4OYwf9mDoJ5F6xTsgzwZ0pFjgxEyo0NTT/BveDkc49eQhHS
8Wjkf4lm1ac6hOR/u9gBq/H/b2hbHVn7u6jL//NiSf5YhPGsyzd5LuMgmoyvaejs
YJ8ePUKcNrHjIqDKg5rvBv7k0LPWXMBHVonPXQpfxP/l+3O/U5/6B1gpM5lHnoVr
Ukyco/5Uc6dAi+Tm4nuEsCe3U7wgvDFRLLZIjnkz8qfZIOJQGkxJzHLM+TLaG/Ow
nBTw1837AgMBAAECggEAY+cxVeT2IgfZejbBDC5ET43QoWVxxZ8NayFivDdVR8Yv
75MMrRST6nZA+D0kMF4L8Pu+D/eFZ1kPyHUIT5CqtZxXr+lTiwY81m2+PddbNLpw
V6Q0qO4GGgScdgbUOAZiqGMK8FQveuTrtDo6SXJQzhniMTFCN28bocAdpEI4UJwm
8stwbs6qiV3NAEATqpxNa/kr/okHXp4NNm+dF6HIVI4nOv5JmF8A9OLilIWvmgjn
O0FbrvKqU7cWBP+l0LM9D/lKRkDD8+OkVFv5V6PGgqRM6NSXh5c4RFLfYH7Jg2Dz
JaoKOakLiIlz1T7E2/qJG0lFBcILlvbY59ryOoXTiQKBgQD0Ou0nq2KztqiXQY0K
7tbZZzLsf29Rj39XBWua5joNbGa80BgXC9sHPJ40232gBBi4PQ0mqr82cJMJkxvG
5wmMpUQEt9pWu/Jqm96JB0JkAYTfNqNnaAmjCExNzu8gYJ7xmuj7LbFWHUHS36+4
sDtlfGBpL9klQmzXUvx8xzeDjQKBgQDk8CPQ3LZ7KuFfLm0/oLSrED7ddwzLrqgj
wClyY8NuqENiWXTjgqb1yXOHRKYXsTqrX2Gs206kzKxmlpkLHRg/UXatq6Zsry8/
80Y/vVaeh9Jj35JamZiZ8ZcVofAFmdFGCxbwrZxec/JFFqkOIwOoD7shnFA3DbXB
hWC5Gv8xpwKBgQCZwm+ERhZB5oGFmLNfarbA8IPS+PfwdVNKShNQ1hk+UjzsKmbA
O6qNh9Binr0cfPfDJkydR2pSr9UidgdK1jHg5jtIbSd8657XF4Km6ncV1w78KL3/
YDSQ+6xuYBWUYMAwg8KiQEYhXRIP3NwYfnsmjYN1NbaUCpnThl+HfzSoEQKBgGem
8hBWXahWOcPGWWA9eo8Yw92xUPHHGglVr25DDPDE7f1RU0LOnJkbpFrSEgEYFOAS
Rz7j7C9hG403EgOeIKRKVdk7phX/Gv1xP5UMPHN6Ox9M0g6DDDxmzWjV8L4Ybk+w
JarCb9Gz3TS6lb/4ymcE+Ey3YPoMEwaTRL+KIZBxAoGBAIlwKNfuICpmLkHzzr6x
XiwJ7HxwFiy8E+ub7flk+c7EoagpbL1kvNRgQV0bMPkbGRAfpkYPxIDPCWL86Mh0
Lplc4pdmXw98uYjtrJlR7dtQARJaN95FfenfCaf30dF8TYFlZuFFeamZ1d0FocZk
rMu5tVfL2Qa0O6AKNYQZyL7s
-----END PRIVATE KEY-----";

    const TEST_KEY_2_PEM: &str = "\
-----BEGIN PRIVATE KEY-----
MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQCpgDVsj+9V/5B4
rRQOoLOR/MFY0juFUoNZ1ay8hRLoKF6a+YTSJLDcWpJ7o1glLN6iS3/sQ4UzmbEJ
1yMe1l63jt/6x7XPBca40Du1Xr4LdWkcOY5aZJ8L7ThlreDsiBdbBg3FZBqyRjG8
jxjqKjPYaIE5OB12VP4DbfsBBoRmlXMXC5bTFib5Ss8O+8nk+D8qSYDC7whKnw2P
KEZ7xCoUz84XmOGwbMs0h+LBhLeZefqeZAvBjUpouCaHlg0FzmNZaQZvFtjhJtRK
DytphNzitTuCTBwn0GthdDO+MA0P3iXEcireXqguE+FJnHJS+G4IxLu02d7TN7jz
BiwHgCSNAgMBAAECggEAB5jHYYdKKmZj0tk6HmdFjfW+ejl3tOcqcSSTVtt3VL5/
VaWVKBeHcfKdefs5zNoSlQnhjwo3AQzEbD+J5wkVlx5llHzAKHEcHHlj2elrhsVk
M3Mkth+oRIkTUxEYI1jgIODA3AetJtpubTupS5eshGiM3+eWjnQ1uZuDq0YnAKVH
F+CKMoW7vJIShhBBW+i3XHQXdbI7mPyYRdfXBfR9/kjI8pRmCM0WxrNKV9lcnb5/
zp1eJH+3/5bqrI2Xec4YwpWJQs4nOdtlF4yhT03DgYr4MQcjbLWueYQ9/9UivkKH
hiPhvf52N5qpjf+ZjgfZ7NiAQG7V51+zEL0pCsnn0wKBgQDSiRswFS7n7XjrZ6f7
IRwQBqJEbUam5VWZ84koAiV1fpxSHJ+Xs3f6SbAEnegvVN9RsHFCWsggnyMlyslF
Nfat8Q87q1cjWIh+/xaH0j+9febG5SngSEuvIpb9XC95SUo2t4w0oEWLplFzO1xW
nMsTb0qtoqDjO54E1WWrk9fCvwKBgQDOGpsuUpKNVq8LBYSnyZJoW0qqKgn6jWe/
2aWoXQHjWITn9WAWtW84IzZoh6mkfgeSHmMECij+yvqllwiYgox35hchrqU0zdan
lQxx/tfWJFK8uIA4gbSnoWsJjJ/CncoeqoW+JQSsp9VjDOVOke279ZParK8CrBoc
+Vr9d2BHswKBgBLxpVGhRlQ2KQA9ln7hTs4eWrF/h7Dyx84PfNLtxoMY/mXhD3ct
/ei2grEXqFHB+Eo4byiCVKmiyB3Zblzc6zJhk3ZSB4g1qiqLN3LHN1cMohxZeHgm
6TB8E0v+5IKsVpIv19zQYxGayI9u0vM0Lo20IOsYzBNGRQS4UuqqZeqvAoGAM4p5
xiLGHWxRB9uQaflBkLFLwbQTnMGh8Vs3Txw7LaRkUDGPnv4uWwaLQ6axaL5PnF3W
+xqjV9xgw+o6LxFumUlD/ZtUGxlilbPzUcqeJSIeQq2M+xSMneMDBndROHUHJ5YT
LhLJ0XeDKGsAKR7bKcbm+6d1eKCbQyWkeIBS5nsCgYEAkK4+uaaf4wrjpVixO2Ub
ulwXy8o8wGOfG4EtlmP00NeqeVSSGsC6F5U5nVU50umXVANvq2Cv4uJxcSSVDdqO
6htnV+xxT2pTPlXMOynfZ5+wd5vD6XjANGn8XmXD4OavLc32Vz2OVqiiV73KmGtG
YOOU69gi5Xy7v0f3dAY7nnI=
-----END PRIVATE KEY-----";

    struct TestIdentity {
        cert: Certificate,
        key: PrivateKey,
    }

    fn generate_self_signed_identity(
        key_pem: &str,
        cn: &str,
        serial: u32,
        is_ca: bool,
    ) -> TestIdentity {
        let (_, key_der) = der::pem::decode_vec(key_pem.as_bytes()).unwrap();
        let rsa_key = RsaPrivateKey::from_pkcs8_der(&key_der).unwrap();
        let private_key_der = rsa_key.to_pkcs8_der().unwrap();
        let public_key = rsa_key.to_public_key();

        let subject = Name::from_str(&format!("CN={cn}")).unwrap();
        let profile = if is_ca {
            // Generates Basic Constraints: critical, CA:TRUE (matching Moonshine).
            Profile::Root
        } else {
            // Generates Basic Constraints: CA:FALSE (matching Sunshine).
            Profile::Leaf {
                issuer: subject.clone(),
                enable_key_agreement: false,
                enable_key_encipherment: true,
            }
        };

        let spki = spki::SubjectPublicKeyInfo::from_key(public_key).unwrap();
        let signer = SigningKey::<Sha256>::new(rsa_key.clone());

        let x509 = CertificateBuilder::new(
            profile,
            SerialNumber::from(serial),
            Validity::from_now(Duration::from_secs(60 * 60 * 24 * 365)).unwrap(),
            subject,
            spki,
            &signer,
        )
        .unwrap()
        .build()
        .unwrap();

        let cert_der = x509.to_der().unwrap();

        // Sanity-check the BasicConstraints extension on the generated certificate.
        let parsed = x509_cert::Certificate::from_der(&cert_der).unwrap();
        let (critical, bc): (bool, BasicConstraints) = parsed
            .tbs_certificate
            .get()
            .unwrap()
            .expect("generated certificate should include BasicConstraints");
        assert_eq!(bc.ca, is_ca);
        if is_ca {
            assert!(critical, "CA:TRUE BasicConstraints should be critical");
        }

        TestIdentity {
            cert: Certificate {
                der: Bytes::from(cert_der),
            },
            key: PrivateKey {
                der: Bytes::copy_from_slice(private_key_der.as_bytes()),
            },
        }
    }

    struct TestFixtures {
        client: TestIdentity,
        server_ca_true: TestIdentity,
        server_ca_true_other: TestIdentity,
        server_ca_false: TestIdentity,
        server_ca_false_other: TestIdentity,
    }

    static FIXTURES: LazyLock<TestFixtures> = LazyLock::new(|| TestFixtures {
        client: generate_self_signed_identity(TEST_KEY_1_PEM, "Moonlight Client", 1, false),
        server_ca_true: generate_self_signed_identity(TEST_KEY_1_PEM, "Moonshine Host", 2, true),
        server_ca_true_other: generate_self_signed_identity(
            TEST_KEY_2_PEM,
            "Other Moonshine Host",
            3,
            true,
        ),
        server_ca_false: generate_self_signed_identity(TEST_KEY_1_PEM, "Sunshine Host", 4, false),
        server_ca_false_other: generate_self_signed_identity(
            TEST_KEY_2_PEM,
            "Other Sunshine Host",
            5,
            false,
        ),
    });

    fn run_in_memory_tls_handshake(
        server_identity: &TestIdentity,
        pinned_server_cert: &Certificate,
    ) -> Result<(), Error> {
        let provider = Arc::new(rustls_0_23::crypto::ring::default_provider());
        let server_config = rustls_0_23::ServerConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![CertificateDer::from_slice(&server_identity.cert.der).into_owned()],
                PrivateKeyDer::try_from(server_identity.key.der.as_ref())
                    .unwrap()
                    .clone_key(),
            )
            .unwrap();
        let mut server = rustls_0_23::ServerConnection::new(Arc::new(server_config)).unwrap();

        #[allow(deprecated)]
        let mut client = crate::CRYPTO_PROVIDER.tls_provider.new_client(
            "127.0.0.1",
            FIXTURES.client.cert.clone(),
            FIXTURES.client.key.clone(),
            pinned_server_cert.clone(),
        )?;

        let mut client_to_server = Vec::new();
        let mut server_to_client = Vec::new();
        let mut buf = [0u8; 4096];

        for _ in 0..32 {
            // Drain client -> server
            loop {
                let n = client.read_tls(&mut buf)?;
                if n == 0 {
                    break;
                }
                client_to_server.extend_from_slice(&buf[..n]);
            }
            if !client_to_server.is_empty() {
                let mut cursor = Cursor::new(client_to_server.as_slice());
                while cursor.position() < client_to_server.len() as u64 {
                    server
                        .read_tls(&mut cursor)
                        .map_err(|err| Error::Other(err.into()))?;
                    server
                        .process_new_packets()
                        .map_err(|err| Error::Other(err.into()))?;
                }
                client_to_server.clear();
            }

            // Drain server -> client
            server_to_client.clear();
            while server.wants_write() {
                server
                    .write_tls(&mut server_to_client)
                    .map_err(|err| Error::Other(err.into()))?;
            }
            if !server_to_client.is_empty() {
                let mut offset = 0;
                while offset < server_to_client.len() {
                    let n = client.write_tls(&server_to_client[offset..])?;
                    if n == 0 {
                        break;
                    }
                    offset += n;
                }
            }

            if !server.is_handshaking() {
                break;
            }
        }

        assert!(!server.is_handshaking(), "server did not finish handshake");

        // Confirm encrypted application data round-trip succeeds after handshake.
        let payload = b"GET /serverinfo HTTP/1.1\r\n\r\n";
        client.write_plaintext(payload)?;
        loop {
            let n = client.read_tls(&mut buf)?;
            if n == 0 {
                break;
            }
            client_to_server.extend_from_slice(&buf[..n]);
        }
        let mut cursor = Cursor::new(client_to_server.as_slice());
        while cursor.position() < client_to_server.len() as u64 {
            server
                .read_tls(&mut cursor)
                .map_err(|err| Error::Other(err.into()))?;
            server
                .process_new_packets()
                .map_err(|err| Error::Other(err.into()))?;
        }
        let mut received = vec![0u8; payload.len()];
        server
            .reader()
            .read_exact(&mut received)
            .map_err(|err| Error::Other(err.into()))?;
        assert_eq!(received, payload);

        Ok(())
    }

    #[test]
    fn tls_handshake_pinned_ca_true_cert_succeeds() {
        // Confirm WebPkiServerVerifier rejects this CA:TRUE cert (reproducing the Moonshine issue).
        let provider = Arc::new(rustls_0_23::crypto::ring::default_provider());
        let cert_der = CertificateDer::from_slice(&FIXTURES.server_ca_true.cert.der).into_owned();
        let mut root_store = RootCertStore::empty();
        root_store.add(cert_der.clone()).unwrap();
        let webpki_verifier =
            WebPkiServerVerifier::builder_with_provider(Arc::new(root_store), provider)
                .allow_unknown_revocation_status()
                .build()
                .unwrap();
        let server_name = ServerName::try_from("127.0.0.1".to_string()).unwrap();
        let webpki_err = webpki_verifier
            .verify_server_cert(&cert_der, &[], &server_name, &[], UnixTime::now())
            .unwrap_err();
        assert!(
            matches!(
                webpki_err,
                rustls_0_23::Error::InvalidCertificate(CertificateError::Other(_))
            ),
            "expected WebPkiServerVerifier to reject CA:TRUE cert with CaUsedAsEndEntity, got: {webpki_err}"
        );

        run_in_memory_tls_handshake(&FIXTURES.server_ca_true, &FIXTURES.server_ca_true.cert)
            .expect("TLS handshake with pinned CA:TRUE server cert should succeed");
    }

    #[test]
    fn tls_handshake_pinned_ca_false_cert_succeeds() {
        run_in_memory_tls_handshake(&FIXTURES.server_ca_false, &FIXTURES.server_ca_false.cert)
            .expect("TLS handshake with pinned CA:FALSE server cert should succeed");
    }

    #[test]
    fn tls_handshake_unpinned_ca_true_cert_is_rejected() {
        // Unpinned CA:TRUE cert rejected when pinning a different CA:TRUE cert
        let err = run_in_memory_tls_handshake(
            &FIXTURES.server_ca_true_other,
            &FIXTURES.server_ca_true.cert,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("UnknownIssuer"),
            "unexpected error: {err}"
        );

        // Unpinned CA:TRUE cert rejected when pinning a CA:FALSE cert
        let err =
            run_in_memory_tls_handshake(&FIXTURES.server_ca_true, &FIXTURES.server_ca_false.cert)
                .unwrap_err();
        assert!(
            err.to_string().contains("UnknownIssuer"),
            "unexpected error: {err}"
        );
    }

    #[test]
    fn tls_handshake_unpinned_ca_false_cert_is_rejected() {
        // Unpinned CA:FALSE cert rejected when pinning a different CA:FALSE cert
        let err = run_in_memory_tls_handshake(
            &FIXTURES.server_ca_false_other,
            &FIXTURES.server_ca_false.cert,
        )
        .unwrap_err();
        assert!(
            err.to_string().contains("UnknownIssuer"),
            "unexpected error: {err}"
        );

        // Unpinned CA:FALSE cert rejected when pinning a CA:TRUE cert
        let err =
            run_in_memory_tls_handshake(&FIXTURES.server_ca_false, &FIXTURES.server_ca_true.cert)
                .unwrap_err();
        assert!(
            err.to_string().contains("UnknownIssuer"),
            "unexpected error: {err}"
        );
    }
}
