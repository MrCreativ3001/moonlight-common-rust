use moonlight_common_types::stream::connection::{AesIv, AesKey};

use crate::{
    crypto::CryptoBackend,
    stream::control::{
        encryption::{
            decrypt_clientbound_control_packet_into, decrypt_serverbound_control_packet_into,
            encrypt_clientbound_control_packet_into, encrypt_serverbound_control_packet_into,
            generate_iv,
        },
        peer::ControlEncryptionMethod,
    },
};

fn test_iv_result(
    method: ControlEncryptionMethod,
    is_clientbound: bool,
    sequence_number: u32,
    expected_iv: &[u8],
) {
    let mut iv = [0; _];
    let len = generate_iv(method, is_clientbound, sequence_number, &mut iv);
    assert_eq!(&iv[0..len], expected_iv);
}

#[test]
fn iv() {
    // Nvidia
    test_iv_result(
        ControlEncryptionMethod::Nvidia,
        true,
        0,
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );
    test_iv_result(
        ControlEncryptionMethod::Nvidia,
        true,
        1,
        &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );

    test_iv_result(
        ControlEncryptionMethod::Nvidia,
        false,
        0,
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );
    test_iv_result(
        ControlEncryptionMethod::Nvidia,
        false,
        1,
        &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
    );

    // Sunshine
    test_iv_result(
        ControlEncryptionMethod::Sunshine,
        true,
        0,
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 72, 67],
    );
    test_iv_result(
        ControlEncryptionMethod::Sunshine,
        true,
        1,
        &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 72, 67],
    );

    test_iv_result(
        ControlEncryptionMethod::Sunshine,
        false,
        0,
        &[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 67, 67],
    );
    test_iv_result(
        ControlEncryptionMethod::Sunshine,
        false,
        1,
        &[1, 0, 0, 0, 0, 0, 0, 0, 0, 0, 67, 67],
    );
}

#[allow(unused)]
fn test_clientbound_packet<Crypto>(crypto: Crypto)
where
    Crypto: CryptoBackend,
{
    let aes_key = AesKey([
        198, 75, 90, 29, 86, 98, 60, 149, 58, 169, 236, 53, 216, 185, 60, 152,
    ]);
    let _aes_iv = AesIv(3463705055);
    let sequence_number = 0;

    let expected_encrypted_packet = [
        1, 0, 51, 0, 0, 0, 0, 0, 107, 133, 50, 120, 59, 247, 93, 85, 108, 148, 57, 69, 152, 91, 91,
        123, 132, 64, 61, 60, 120, 238, 53, 108, 179, 210, 227, 52, 69, 244, 170, 34, 104, 146,
        169, 57, 37, 196, 207, 186, 20, 35, 130, 188, 96, 161, 68,
    ];

    // this is a sunshine hdr packet
    let expected_unencrypted_packet = [
        14, 1, 27, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0,
        0,
    ];

    // Encrypt test
    let mut encrypted_packet = vec![0; 1000];
    let encrypted_len = encrypt_clientbound_control_packet_into(
        &crypto,
        ControlEncryptionMethod::Sunshine,
        aes_key,
        sequence_number,
        &expected_unencrypted_packet,
        &mut encrypted_packet,
    )
    .unwrap();
    assert_eq!(
        encrypted_packet[0..encrypted_len],
        expected_encrypted_packet
    );

    // Decrypt test
    let mut decrypted_packet = vec![0; 1000];
    let decrypted_len = decrypt_clientbound_control_packet_into(
        &crypto,
        ControlEncryptionMethod::Sunshine,
        aes_key,
        &expected_encrypted_packet,
        &mut decrypted_packet,
    )
    .unwrap();
    assert_eq!(
        decrypted_packet[0..decrypted_len],
        expected_unencrypted_packet
    );
}

#[cfg(feature = "openssl")]
#[test]
fn clientbound_packet_sunshine_openssl() {
    use crate::crypto::openssl::OpenSSLCryptoBackend;

    test_clientbound_packet(OpenSSLCryptoBackend);
}

#[cfg(feature = "rustcrypto")]
#[test]
fn clientbound_packet_sunshine_rustcrypto() {
    use crate::crypto::rustcrypto::RustCryptoBackend;

    test_clientbound_packet(RustCryptoBackend);
}

#[allow(unused)]
fn test_serverbound_packet<Crypto>(crypto: Crypto)
where
    Crypto: CryptoBackend,
{
    let aes_key = AesKey([
        198, 75, 90, 29, 86, 98, 60, 149, 58, 169, 236, 53, 216, 185, 60, 152,
    ]);
    let _aes_iv = AesIv(3463705055);
    let sequence_number = 0;

    let expected_encrypted_packet = [
        1, 0, 28, 0, 0, 0, 0, 0, 110, 233, 241, 40, 195, 220, 114, 162, 56, 80, 132, 190, 247, 171,
        99, 146, 131, 157, 245, 189, 110, 44, 20, 54,
    ];

    // this is a sunshine periodic ping packet
    let expected_unencrypted_packet = [0, 2, 4, 0, 0, 0, 0, 0];

    // Encrypt test
    let mut encrypted_packet = vec![0; 1000];
    let encrypted_len = encrypt_serverbound_control_packet_into(
        &crypto,
        ControlEncryptionMethod::Sunshine,
        aes_key,
        sequence_number,
        &expected_unencrypted_packet,
        &mut encrypted_packet,
    )
    .unwrap();
    assert_eq!(
        encrypted_packet[0..encrypted_len],
        expected_encrypted_packet
    );

    // Decrypt test
    let mut decrypted_packet = vec![0; 1000];
    let decrypted_len = decrypt_serverbound_control_packet_into(
        &crypto,
        ControlEncryptionMethod::Sunshine,
        aes_key,
        &expected_encrypted_packet,
        &mut decrypted_packet,
    )
    .unwrap();
    assert_eq!(
        decrypted_packet[0..decrypted_len],
        expected_unencrypted_packet
    );
}

#[cfg(feature = "openssl")]
#[test]
fn serverbound_packet_sunshine_openssl() {
    use crate::crypto::openssl::OpenSSLCryptoBackend;

    test_serverbound_packet(OpenSSLCryptoBackend);
}

#[cfg(feature = "rustcrypto")]
#[test]
fn serverbound_packet_sunshine_rustcrypto() {
    use crate::crypto::rustcrypto::RustCryptoBackend;

    test_serverbound_packet(RustCryptoBackend);
}
