#![allow(clippy::unwrap_used)]
// TODO: test more stuff

/// Generates tests for a crypto backend
#[macro_export]
macro_rules! generate_crypto_tests {
    ($create:expr) => {
        generate_crypto_tests!(@gen_test test_aes_cbc_roundtrip, $create);
        generate_crypto_tests!(@gen_test test_aes_gcm_roundtrip_nonce_12, $create);
        generate_crypto_tests!(@gen_test test_aes_gcm_roundtrip_nonce_16, $create);
        generate_crypto_tests!(@gen_test test_get_signature, $create);
    };
    (@gen_test $name:ident, $create:expr) => {
        #[test]
        fn $name() {
            let crypto_backend = $create;

            $crate::__tests::$name(&crypto_backend);
        }
    }
}

use std::str::FromStr;

use bytes::Bytes;
use pem::Pem;

use crate::{Certificate, CryptoProvider, round_to_pkcs7_padded_len};

#[allow(unused)]
pub fn test_aes_cbc_roundtrip(provider: &CryptoProvider) {
    let key = [0x11u8; 16];
    let iv = [0x22u8; 16];

    let expected_plaintext = b"hello world 123"; // forces padding
    let expected_ciphertext = [
        74, 33, 162, 224, 94, 5, 114, 62, 77, 96, 165, 123, 88, 229, 164, 179,
    ];

    let mut ciphertext = vec![0u8; round_to_pkcs7_padded_len(expected_plaintext.len())];

    let len = provider
        .aes_128_cbc_provider
        .encrypt_aes_128_cbc(&key, &iv, expected_plaintext, &mut ciphertext)
        .expect("encrypt failed");

    assert_eq!(&ciphertext[0..len], expected_ciphertext.as_slice());

    let mut plaintext = vec![0u8; round_to_pkcs7_padded_len(ciphertext.len())];

    let len = provider
        .aes_128_cbc_provider
        .decrypt_aes_128_cbc(&key, &iv, &expected_ciphertext, &mut plaintext)
        .expect("decrypt failed");

    assert_eq!(len, expected_plaintext.len());
    assert_eq!(&plaintext[0..len], expected_plaintext.as_slice());
}

#[allow(unused)]
pub fn test_aes_gcm_roundtrip_nonce_12(provider: &CryptoProvider) {
    let key = [0x33u8; 16];
    let iv = [0x44u8; 12];

    let expected_plaintext = b"authenticated encryption test";
    let expected_ciphertext = [
        227, 170, 120, 14, 223, 202, 210, 171, 34, 114, 86, 177, 125, 88, 37, 74, 181, 51, 95, 5,
        3, 125, 45, 133, 23, 236, 116, 68, 128,
    ];
    let expected_tag = [
        231, 251, 174, 73, 134, 41, 168, 74, 197, 168, 48, 106, 12, 41, 147, 43,
    ];

    let mut plaintext = vec![0u8; expected_ciphertext.len()];
    let mut ciphertext = vec![0u8; expected_plaintext.len()];
    let mut tag = [0u8; 16];

    provider
        .aes_128_gcm_provider
        .encrypt_aes_128_gcm(&key, &iv, expected_plaintext, &mut ciphertext, &mut tag)
        .expect("encrypt failed");
    assert_eq!(&ciphertext, expected_ciphertext.as_slice());
    assert_eq!(tag, expected_tag);

    provider
        .aes_128_gcm_provider
        .decrypt_aes_128_gcm(&key, &iv, &ciphertext, &tag, &mut plaintext)
        .expect("decrypt failed");
    assert_eq!(&plaintext, expected_plaintext.as_slice());
}

#[allow(unused)]
pub fn test_aes_gcm_roundtrip_nonce_16(provider: &CryptoProvider) {
    let key = [0x33u8; 16];
    let iv = [0x44u8; 16];

    let expected_plaintext = b"authenticated encryption test";
    let expected_ciphertext = [
        72, 153, 167, 59, 177, 239, 183, 12, 85, 153, 62, 252, 44, 47, 118, 165, 93, 204, 154, 143,
        28, 6, 52, 55, 40, 141, 212, 76, 200,
    ];
    let expected_tag = [
        55, 172, 243, 4, 205, 78, 242, 191, 165, 205, 22, 18, 235, 236, 177, 26,
    ];

    let mut plaintext = vec![0u8; expected_ciphertext.len()];
    let mut ciphertext = vec![0u8; expected_plaintext.len()];
    let mut tag = [0u8; 16];

    provider
        .aes_128_gcm_provider
        .encrypt_aes_128_gcm(&key, &iv, expected_plaintext, &mut ciphertext, &mut tag)
        .expect("encrypt failed");
    assert_eq!(&ciphertext, expected_ciphertext.as_slice());
    assert_eq!(tag, expected_tag);

    provider
        .aes_128_gcm_provider
        .decrypt_aes_128_gcm(&key, &iv, &ciphertext, &tag, &mut plaintext)
        .expect("decrypt failed");
    assert_eq!(&plaintext, expected_plaintext.as_slice());
}

pub fn test_get_signature(provider: &CryptoProvider) {
    const CERTIFICATE_PEM_1: &str = "-----BEGIN CERTIFICATE-----\r\nMIIDNzCCAh+gAwIBAgIBADANBgkqhkiG9w0BAQsFADBfMQswCQYDVQQGEwJVUzEL\r\nMAkGA1UECAwCQ0ExFjAUBgNVBAcMDVNhbiBGcmFuY2lzY28xFTATBgNVBAoMDEV4\r\nYW1wbGUgQ29ycDEUMBIGA1UEAwwLZXhhbXBsZS5jb20wHhcNMjYwMjI3MTQzODQw\r\nWhcNMjcwMjI3MTQzODQwWjBfMQswCQYDVQQGEwJVUzELMAkGA1UECAwCQ0ExFjAU\r\nBgNVBAcMDVNhbiBGcmFuY2lzY28xFTATBgNVBAoMDEV4YW1wbGUgQ29ycDEUMBIG\r\nA1UEAwwLZXhhbXBsZS5jb20wggEiMA0GCSqGSIb3DQEBAQUAA4IBDwAwggEKAoIB\r\nAQDHKiKiJJh5Uqgrmf9b/yZQLGaqePi+97fhrxrT1TulVfqePVtA5r0IEgyzm9ci\r\ncqJmckaIpN7PBG1VqggBXCbaluqcHWjmbAZm6GARVAtjG05BvInsaPqyWrcVsyCa\r\nKdujC11MBDYmz968LAtR1cQCFYStdkIQ0cf5DAVIWuE+gGtfXXK56beYpSaEqC7l\r\nTRqcAIREy4XsJt/GZJKe9Wk2w0NwoSy64Q+TfKUOxLcWh924kNm2noFt3jCG2j8w\r\nYEX+xhaQNfP9WceewIoqKeImyvaxMUdhmRJnoiTiZ6J0wuFEyS9oSkobdRoYwyLO\r\nK8oom0KcAz6amiCgBdSqN+I7AgMBAAEwDQYJKoZIhvcNAQELBQADggEBACDLm2q1\r\nV0H2oSzHadrkdmkCvu1T3/J/ZXEIhgEAgYXn3DAslAPOjO8D58DXSVmjhOIk3ipv\r\nL2l5fz2S0lhHlGLX+xjTbYnAUpRmAWEQh0jwxCBTkEWPDlpRqJUovav0gtsjGb+Q\r\nPMZCqnRch7irsSGw2vMjKe/pCQJUanq3VdHs7LVxZvgIS0tF26EXRh+jvHaw0zgw\r\nANHLUhFQZIbY0hj0is+wY0zF6wJuPR9brvMTL84hcDBoSCGr5kdRYYPr8pUC5gSm\r\nFTqE8WY4K+eTazTjZqeuK50a+4Bml5nEFrY9imGoaTie8K5WQu++x3/rjXj3iBTl\r\nQeXlVZCXzQcn9W8=\r\n-----END CERTIFICATE-----";
    const SIGNATURE_1: &[u8] = &[
        32, 203, 155, 106, 181, 87, 65, 246, 161, 44, 199, 105, 218, 228, 118, 105, 2, 190, 237,
        83, 223, 242, 127, 101, 113, 8, 134, 1, 0, 129, 133, 231, 220, 48, 44, 148, 3, 206, 140,
        239, 3, 231, 192, 215, 73, 89, 163, 132, 226, 36, 222, 42, 111, 47, 105, 121, 127, 61, 146,
        210, 88, 71, 148, 98, 215, 251, 24, 211, 109, 137, 192, 82, 148, 102, 1, 97, 16, 135, 72,
        240, 196, 32, 83, 144, 69, 143, 14, 90, 81, 168, 149, 40, 189, 171, 244, 130, 219, 35, 25,
        191, 144, 60, 198, 66, 170, 116, 92, 135, 184, 171, 177, 33, 176, 218, 243, 35, 41, 239,
        233, 9, 2, 84, 106, 122, 183, 85, 209, 236, 236, 181, 113, 102, 248, 8, 75, 75, 69, 219,
        161, 23, 70, 31, 163, 188, 118, 176, 211, 56, 48, 0, 209, 203, 82, 17, 80, 100, 134, 216,
        210, 24, 244, 138, 207, 176, 99, 76, 197, 235, 2, 110, 61, 31, 91, 174, 243, 19, 47, 206,
        33, 112, 48, 104, 72, 33, 171, 230, 71, 81, 97, 131, 235, 242, 149, 2, 230, 4, 166, 21, 58,
        132, 241, 102, 56, 43, 231, 147, 107, 52, 227, 102, 167, 174, 43, 157, 26, 251, 128, 102,
        151, 153, 196, 22, 182, 61, 138, 97, 168, 105, 56, 158, 240, 174, 86, 66, 239, 190, 199,
        127, 235, 141, 120, 247, 136, 20, 229, 65, 229, 229, 85, 144, 151, 205, 7, 39, 245, 111,
    ];

    const CERTIFICATE_PEM_2: &str = "-----BEGIN CERTIFICATE-----\r\nMIIC0jCCAbqgAwIBAgIUJDYVvTeq/YkjiwL2a0wWadWflJAwDQYJKoZIhvcNAQEL\r\nBQAwIzEhMB8GA1UEAwwYU3Vuc2hpbmUgR2FtZXN0cmVhbSBIb3N0MB4XDTI2MDEy\r\nMzEzMjcxNloXDTQ2MDExODEzMjcxNlowIzEhMB8GA1UEAwwYU3Vuc2hpbmUgR2Ft\r\nZXN0cmVhbSBIb3N0MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAyvp2\r\nQ4jVu7+VRmMxpjJAUTxE8ERQuDNAnDsgWAtToQ9eMi5aFXXa9VGTYGTkn+qA4xli\r\nsAw2vR12HZlcViDQbzfcsNHOfVmeYTQlv56lCoPL4LzD5nLdgaHnRHAmqCdsCurc\r\n7I39lt1+XfkwUg6hG4sAShJB6suRI63zRjIP4XZeXjTXKBtFHVmgzvt+48omVWEQ\r\n0U+3lMq+/npkr7wi19kQWZtJlaAkN5MARiCP/i/jHJpa51y/6k0nBHO4s6QiuQQ3\r\nWQH/N77wzjcXyJ3OK0SODkC8KMF/fqitv8aX/SWAd8MssOX0DGvoYJ7Gk7qS5czH\r\nngU2EkwkK+UlU8Y5iQIDAQABMA0GCSqGSIb3DQEBCwUAA4IBAQARibjOqHe5I8Ip\r\nOz/IZk4pcicZok/OxeEF2C1V2Hl7v/IGjbj1VBu45YGHsV/045ODvqgldkhRtZly\r\nRDSDfKXkVHDlZTElxKZO7yN1BAwCbpUBeM2L6R4jhmnH2Qy1KWlXsn+BCoc6fE1R\r\nkYgBmnRZ8g463ENbtyhyLOfxd4c3hxe93gSut88meCu6NPr7KRuhC6L9d/qBf7Pe\r\nNHL+ZaKgTuYvzJqFkxX1rq3S8IM6iPwb4YjdNKlhfLw7GOpl0bd0kRNE+KUfOUB3\r\no8ltKUg7YB8HulnwLdGVFREG3kW9Xmh55KTo3ujTLBn1QDVMWIXQMsr11lg+pzlq\r\nONpk0oSe\r\n-----END CERTIFICATE-----";
    const SIGNATURE_2: &[u8] = &[
        17, 137, 184, 206, 168, 119, 185, 35, 194, 41, 59, 63, 200, 102, 78, 41, 114, 39, 25, 162,
        79, 206, 197, 225, 5, 216, 45, 85, 216, 121, 123, 191, 242, 6, 141, 184, 245, 84, 27, 184,
        229, 129, 135, 177, 95, 244, 227, 147, 131, 190, 168, 37, 118, 72, 81, 181, 153, 114, 68,
        52, 131, 124, 165, 228, 84, 112, 229, 101, 49, 37, 196, 166, 78, 239, 35, 117, 4, 12, 2,
        110, 149, 1, 120, 205, 139, 233, 30, 35, 134, 105, 199, 217, 12, 181, 41, 105, 87, 178,
        127, 129, 10, 135, 58, 124, 77, 81, 145, 136, 1, 154, 116, 89, 242, 14, 58, 220, 67, 91,
        183, 40, 114, 44, 231, 241, 119, 135, 55, 135, 23, 189, 222, 4, 174, 183, 207, 38, 120, 43,
        186, 52, 250, 251, 41, 27, 161, 11, 162, 253, 119, 250, 129, 127, 179, 222, 52, 114, 254,
        101, 162, 160, 78, 230, 47, 204, 154, 133, 147, 21, 245, 174, 173, 210, 240, 131, 58, 136,
        252, 27, 225, 136, 221, 52, 169, 97, 124, 188, 59, 24, 234, 101, 209, 183, 116, 145, 19,
        68, 248, 165, 31, 57, 64, 119, 163, 201, 109, 41, 72, 59, 96, 31, 7, 186, 89, 240, 45, 209,
        149, 21, 17, 6, 222, 69, 189, 94, 104, 121, 228, 164, 232, 222, 232, 211, 44, 25, 245, 64,
        53, 76, 88, 133, 208, 50, 202, 245, 214, 88, 62, 167, 57, 106, 56, 218, 100, 210, 132, 158,
    ];

    let assert_signature = |i: usize, certificate: &str, expected_signature: &[u8]| {
        let certificate = Certificate {
            der: Bytes::from(Pem::from_str(certificate).unwrap().into_contents()),
        };

        let signature = provider.signature_provider.signature(certificate).unwrap();

        assert_eq!(
            signature.bitstring, expected_signature,
            "incorrect signature for certificate {i}"
        );
    };

    assert_signature(1, CERTIFICATE_PEM_1, SIGNATURE_1);
    assert_signature(2, CERTIFICATE_PEM_2, SIGNATURE_2);
}
