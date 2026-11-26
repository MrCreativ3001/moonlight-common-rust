use std::str::FromStr;

use moonlight_common_types::{http::pair::SALT_LENGTH, server::ServerVersion};
use pem::Pem;

use moonlight_common_types::http::pair::{
    PairPin, PairRequest, PairResponse,
    phase1::{PairPhase1Request, PairPhase1Response},
    phase2::{PairPhase2Request, PairPhase2Response},
    phase3::{PairPhase3Request, PairPhase3Response},
    phase4::{PairPhase4Request, PairPhase4Response},
    phase5::PairPhase5Request,
};

use crate::{
    crypto::{Certificate, CryptoProvider, PrivateKey, disabled::CRYPTO_PROVIDER_DISABLED},
    pair::client::{CLIENT_PAIR_SECRET_LENGTH, ClientPairing, ClientPairingOutput},
};

const PIN: PairPin = PairPin::from_array([6, 0, 0, 2]).unwrap();
const CLIENT_SECRET: [u8; CLIENT_PAIR_SECRET_LENGTH] = [
    87, 250, 40, 120, 155, 247, 206, 105, 245, 223, 62, 84, 243, 5, 108, 219,
];
const SALT: [u8; SALT_LENGTH] = [
    130, 128, 118, 7, 221, 223, 88, 215, 115, 12, 225, 224, 23, 37, 189, 189,
];
const PAIR_CLIENT_CERTIFICATE_PEM: &str = "-----BEGIN CERTIFICATE-----\r\nMIIDNzCCAh+gAwIBAgIBADANBgkqhkiG9w0BAQsFADBfMQswCQYDVQQGEwJVUzEL\r\nMAkGA1UECAwCQ0ExFjAUBgNVBAcMDVNhbiBGcmFuY2lzY28xFTATBgNVBAoMDEV4\r\nYW1wbGUgQ29ycDEUMBIGA1UEAwwLZXhhbXBsZS5jb20wHhcNMjYwMjI3MTQzODQw\r\nWhcNMjcwMjI3MTQzODQwWjBfMQswCQYDVQQGEwJVUzELMAkGA1UECAwCQ0ExFjAU\r\nBgNVBAcMDVNhbiBGcmFuY2lzY28xFTATBgNVBAoMDEV4YW1wbGUgQ29ycDEUMBIG\r\nA1UEAwwLZXhhbXBsZS5jb20wggEiMA0GCSqGSIb3DQEBAQUAA4IBDwAwggEKAoIB\r\nAQDHKiKiJJh5Uqgrmf9b/yZQLGaqePi+97fhrxrT1TulVfqePVtA5r0IEgyzm9ci\r\ncqJmckaIpN7PBG1VqggBXCbaluqcHWjmbAZm6GARVAtjG05BvInsaPqyWrcVsyCa\r\nKdujC11MBDYmz968LAtR1cQCFYStdkIQ0cf5DAVIWuE+gGtfXXK56beYpSaEqC7l\r\nTRqcAIREy4XsJt/GZJKe9Wk2w0NwoSy64Q+TfKUOxLcWh924kNm2noFt3jCG2j8w\r\nYEX+xhaQNfP9WceewIoqKeImyvaxMUdhmRJnoiTiZ6J0wuFEyS9oSkobdRoYwyLO\r\nK8oom0KcAz6amiCgBdSqN+I7AgMBAAEwDQYJKoZIhvcNAQELBQADggEBACDLm2q1\r\nV0H2oSzHadrkdmkCvu1T3/J/ZXEIhgEAgYXn3DAslAPOjO8D58DXSVmjhOIk3ipv\r\nL2l5fz2S0lhHlGLX+xjTbYnAUpRmAWEQh0jwxCBTkEWPDlpRqJUovav0gtsjGb+Q\r\nPMZCqnRch7irsSGw2vMjKe/pCQJUanq3VdHs7LVxZvgIS0tF26EXRh+jvHaw0zgw\r\nANHLUhFQZIbY0hj0is+wY0zF6wJuPR9brvMTL84hcDBoSCGr5kdRYYPr8pUC5gSm\r\nFTqE8WY4K+eTazTjZqeuK50a+4Bml5nEFrY9imGoaTie8K5WQu++x3/rjXj3iBTl\r\nQeXlVZCXzQcn9W8=\r\n-----END CERTIFICATE-----";
const PAIR_CLIENT_PRIVATE_KEY_PEM: &str = "-----BEGIN PRIVATE KEY-----\r\nMIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQDHKiKiJJh5Uqgr\r\nmf9b/yZQLGaqePi+97fhrxrT1TulVfqePVtA5r0IEgyzm9cicqJmckaIpN7PBG1V\r\nqggBXCbaluqcHWjmbAZm6GARVAtjG05BvInsaPqyWrcVsyCaKdujC11MBDYmz968\r\nLAtR1cQCFYStdkIQ0cf5DAVIWuE+gGtfXXK56beYpSaEqC7lTRqcAIREy4XsJt/G\r\nZJKe9Wk2w0NwoSy64Q+TfKUOxLcWh924kNm2noFt3jCG2j8wYEX+xhaQNfP9Wcee\r\nwIoqKeImyvaxMUdhmRJnoiTiZ6J0wuFEyS9oSkobdRoYwyLOK8oom0KcAz6amiCg\r\nBdSqN+I7AgMBAAECggEALdJN4YwV4GPZ+R4XGC1dvThZ7oKiiB0qGyxUOcRnUqSz\r\nYlCvfAEaII82iOQj3PMO1g8YlzuHX42fMgRKjzWKYuQx2fUSO2FDH836vEHf1M9l\r\nc85S1SdZ9krUsJNjvtQ+igaFUoXth4RvtE9V02AhFnGo8tewX3pETdIsLPdrtxsg\r\nFGDJfIX4QhFyh+kLBydi/KgNNroSA97N6dE8SGRcLID/nPOccpCxF3iUNYSfPPei\r\n08eivf/mc2P5ZPqN0nlcLnLP8oMSDzWYAFj/NDJlT95axWnBw33UCM8FTyLPnwgd\r\nfSW+MZr4jb/eZLYC/LM+NFRGNPGNExFk+TDzDKqbQQKBgQD7yEvhz4oXfpXxBBC/\r\ngSta/w/C7bd6IRa2BabYHa/tvtowm3tWj0/W5PSC5UYvGT+zhmu10GUTrThOS133\r\ndfrcQGOgz12u1nWlsX89nH8xX8lA7B1c99GCVyLqKthI7drq3oUBdfQ8yB6dcv1Z\r\n5Y26JyvJLtOEcgqjlWSLiSQgKwKBgQDKgDN1DHmw4DO8fcfGC6IrqagXCKZ9LQO0\r\nY0XKpAg/p+fH/iWTPQkg6MXwr3k4mv8GhGoY+K+XMRsFbemBZzdJ5T+Ls2ojfvsZ\r\nxzTg4+PHukdPfvtpsiX4eH0WjOiB3sppSadg2972h0AkFBdao5RV5VhXNhzYz5X5\r\nNiFDvJIuMQKBgG+DXKhcZQrW0831QP2wVeVthiuNYW/D6+0eP7EEJQElQDm7Aztp\r\nKbFBolG+/gCqLB508IuMCthWJdP3aVzKchrOodF9Rj7DWUPTg0lkYKkbhWUtriuY\r\nzr/tm9cetsBGKGlRuJLXDR9Geti9Lxx7oPPLmYb3KFNGtxOQfQGX8doVAoGAbegb\r\nBaJZwghNzDYwYWsa/7u7QZUuV65A3n0q+gsBdxs4j7F+z2VHORddp351uqVVWUIx\r\nG5COLO84DUBUhilxNqg4Tyh3qQBYZOtb5duKW3LdFWaEKh/IwA0VR1H/N82l6nNR\r\nZx6u6vsJcwt8iXNTJTOvONZj3cD9Ux9v+oW0iWECgYEA6UVrtAWWiLgmSzlfxvem\r\n/FVvxsUoOZlOpU2v4xlDlS4CNSrEeGaj6pc8x3K2SGN1FIpijxvW43DQ0NZ0v1EP\r\nkcWAWvGShY8XoqQtwXXuC06NmiIch2eRNPzcuRxukZ+TcNBDBCGWi+MqoEibgE7w\r\nrzVwhIa3IIOwcDMrRJPf84k=\r\n-----END PRIVATE KEY-----";
const PAIR_SERVER_CERTIFICATE_PEM: &str = "-----BEGIN CERTIFICATE-----\r\nMIIC0jCCAbqgAwIBAgIUJDYVvTeq/YkjiwL2a0wWadWflJAwDQYJKoZIhvcNAQEL\r\nBQAwIzEhMB8GA1UEAwwYU3Vuc2hpbmUgR2FtZXN0cmVhbSBIb3N0MB4XDTI2MDEy\r\nMzEzMjcxNloXDTQ2MDExODEzMjcxNlowIzEhMB8GA1UEAwwYU3Vuc2hpbmUgR2Ft\r\nZXN0cmVhbSBIb3N0MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAyvp2\r\nQ4jVu7+VRmMxpjJAUTxE8ERQuDNAnDsgWAtToQ9eMi5aFXXa9VGTYGTkn+qA4xli\r\nsAw2vR12HZlcViDQbzfcsNHOfVmeYTQlv56lCoPL4LzD5nLdgaHnRHAmqCdsCurc\r\n7I39lt1+XfkwUg6hG4sAShJB6suRI63zRjIP4XZeXjTXKBtFHVmgzvt+48omVWEQ\r\n0U+3lMq+/npkr7wi19kQWZtJlaAkN5MARiCP/i/jHJpa51y/6k0nBHO4s6QiuQQ3\r\nWQH/N77wzjcXyJ3OK0SODkC8KMF/fqitv8aX/SWAd8MssOX0DGvoYJ7Gk7qS5czH\r\nngU2EkwkK+UlU8Y5iQIDAQABMA0GCSqGSIb3DQEBCwUAA4IBAQARibjOqHe5I8Ip\r\nOz/IZk4pcicZok/OxeEF2C1V2Hl7v/IGjbj1VBu45YGHsV/045ODvqgldkhRtZly\r\nRDSDfKXkVHDlZTElxKZO7yN1BAwCbpUBeM2L6R4jhmnH2Qy1KWlXsn+BCoc6fE1R\r\nkYgBmnRZ8g463ENbtyhyLOfxd4c3hxe93gSut88meCu6NPr7KRuhC6L9d/qBf7Pe\r\nNHL+ZaKgTuYvzJqFkxX1rq3S8IM6iPwb4YjdNKlhfLw7GOpl0bd0kRNE+KUfOUB3\r\no8ltKUg7YB8HulnwLdGVFREG3kW9Xmh55KTo3ujTLBn1QDVMWIXQMsr11lg+pzlq\r\nONpk0oSe\r\n-----END CERTIFICATE-----";
const PAIR_SERVER_PRIVATE_KEY_PEM: &str = "-----BEGIN PRIVATE KEY-----\r\nMIIEvwIBADANBgkqhkiG9w0BAQEFAASCBKkwggSlAgEAAoIBAQDK+nZDiNW7v5VG\r\nYzGmMkBRPETwRFC4M0CcOyBYC1OhD14yLloVddr1UZNgZOSf6oDjGWKwDDa9HXYd\r\nmVxWINBvN9yw0c59WZ5hNCW/nqUKg8vgvMPmct2BoedEcCaoJ2wK6tzsjf2W3X5d\r\n+TBSDqEbiwBKEkHqy5EjrfNGMg/hdl5eNNcoG0UdWaDO+37jyiZVYRDRT7eUyr7+\r\nemSvvCLX2RBZm0mVoCQ3kwBGII/+L+McmlrnXL/qTScEc7izpCK5BDdZAf83vvDO\r\nNxfInc4rRI4OQLwowX9+qK2/xpf9JYB3wyyw5fQMa+hgnsaTupLlzMeeBTYSTCQr\r\n5SVTxjmJAgMBAAECggEADoV67MO3O8x96NhbotbdQlqQGYrfpf/3rz2tJ5Ne3yrO\r\n68Lka7zf5nVYuHibYSP5JtYn+O2UxHSdQMqaICjOlKhf0/AcqFvfIHfnO/Vk/BK4\r\nBSroDn55AadUOPGXmGfim0jYd52EbxTHT8COQA6fIM3x3jq+Z8Z6yp1NJmBaQcBS\r\nKSTzOs8NbBecbwwOdJanRAETRKapscNtRsLnNputflutEpDbwgs5opwDtZ3amFgf\r\nY6Kbu40leupexInE3Te7fdxyHu1vdFwfaFx64uEX0dqKjKztigA2WyGXbLNYqhiG\r\nEu416NMZ6PTYYWbOweRksl5+Axi16geh0ggPqvCcAQKBgQDp39dqw37IBoXm9R+f\r\ntpITpceQcPZTGqYoHvVUyQQlKEl9nAcz+cOaIqMKkOvX5BLyNPrQNmnPWkvJg18F\r\noa3OhjSxb2DGiYTb0b7ee2fKOfD/hIGvFfH4fFa1wVEmc5i7vibdwkj03VnQFYjj\r\nu4ofXD8L2dc40n9N+dm2uxUtiQKBgQDeLlscGlbt0S0CdC/cRmCBbxPhPQwNiX/b\r\nuHbHWb8zD/f/+333n/+VPHBzau65R1uhPFznDysUpl9O/8yVsirsvxUAvGWxcK5v\r\nIc8EkoGzcANqb3wc9Y76LSLvNTb+utY3i4TvPIb3afFusQcKMYqHryK1uKkVuyq1\r\noZQzmBGsAQKBgQC9UD6V463qyKz3aZCxvh283cMPPwGF/9pkO7snaJh8Y4IptXV3\r\nM0SMrmEAGpNubOaRPSWSCZnZCSSz+C2g52FD/gsFXj0eOQ9cyQoSGh7H6eMVUvOP\r\nANqf5DZkZhoEYCpQPvpDJBPecpdTAzuN7K8/93Hpa+r1yh7WxdrgOcxI0QKBgQCp\r\nznQDvn3BtKTZw0Lw7zjCs8pV0vprPjNiElF1eroOpJ2+Hs/feYE05cRr8cYSBN+b\r\nEy9NyOH8HkupbQdHQaxc1I2QymxOePhYJ1a4/9/w7CMwLZSF7Ycg3W5dtCYb+V/P\r\ng+pNjcz5OxcyqknfGI3vtYKpsEBKQ4oY1y0VYZvgAQKBgQCsqJj5N5m5UVpPPPij\r\nbvctwd1mFwi0Sx915f5jcXOOxYzd86HS3REL5+d9NE91iYbW5q2uCIRlEfD976sk\r\nJTKJBNmuwucLzH8DV3uvSoWpYfLRgFT5oL02eXAWGlX+RVY0DUS8KC5OdhIwQ6RQ\r\nix4KlpI7LLHYcIXHsDoLTTgIvg==\r\n-----END PRIVATE KEY-----";

const CRYPTO_PROVIDER: CryptoProvider = CryptoProvider {
    aes_128_gcm_provider: CRYPTO_PROVIDER_DISABLED.aes_128_gcm_provider,
    aes_128_cbc_provider: CRYPTO_PROVIDER_DISABLED.aes_128_cbc_provider,
    sha1_provider: CRYPTO_PROVIDER_DISABLED.sha1_provider,
    sha256_provider: CRYPTO_PROVIDER_DISABLED.sha256_provider,
    signature_provider: CRYPTO_PROVIDER_DISABLED.signature_provider,
    tls_provider: CRYPTO_PROVIDER_DISABLED.tls_provider,
    random_provider: CRYPTO_PROVIDER_DISABLED.random_provider,
};

#[test]
fn pair_success() {
    let pin = PairPin::new(6, 0, 0, 2).unwrap();
    let device_name = "roth".to_string();

    let challenge = [
        255, 100, 238, 159, 252, 80, 98, 231, 40, 13, 124, 105, 196, 106, 151, 173,
    ];
    let salt = [
        130, 128, 118, 7, 221, 223, 88, 215, 115, 12, 225, 224, 23, 37, 189, 189,
    ];
    let client_pair_secret = [
        87, 250, 40, 120, 155, 247, 206, 105, 245, 223, 62, 84, 243, 5, 108, 219,
    ];

    let mut pairing = ClientPairing::new_inner(
        Certificate::from_pem(Pem::from_str(PAIR_CLIENT_CERTIFICATE_PEM).unwrap()),
        PrivateKey::from_pem(Pem::from_str(PAIR_CLIENT_PRIVATE_KEY_PEM).unwrap()),
        ServerVersion::new(7, 1, 143, -1),
        device_name.clone(),
        pin,
        salt,
        challenge,
        client_pair_secret,
        &CRYPTO_PROVIDER,
    )
    .unwrap();

    // See the [crate::http::test] file for the exact requests that are simulated here

    // Phase 1
    assert_eq!(
        pairing.poll_output().unwrap(),
        ClientPairingOutput::SendHttpPairRequest(PairRequest::Phase1(PairPhase1Request {
            device_name: device_name.clone(),
            client_certificate: Pem::from_str(PAIR_CLIENT_CERTIFICATE_PEM).unwrap(),
            salt,
        })),
    );

    pairing
        .handle_response(PairResponse::Phase1(PairPhase1Response {
            paired: true,
            certificate: Some(Pem::from_str(PAIR_SERVER_CERTIFICATE_PEM).unwrap()),
        }))
        .unwrap();

    // Phase 2
    assert_eq!(
        pairing.poll_output().unwrap(),
        ClientPairingOutput::SendHttpPairRequest(PairRequest::Phase2(PairPhase2Request {
            device_name: device_name.clone(),
            encrypted_challenge: hex::decode("97A0935E210C8C34AC35EA42FECFE6B8").unwrap(),
        })),
    );

    pairing.handle_response(PairResponse::Phase2(PairPhase2Response {
            paired: true,
            encrypted_response: hex::decode("EFAB7A5E54EC2703D13EC83D0D3ADADBC4F4FD4C941EE8FFB3B426BC5D959EC53C7372885AFAACA0660AF413C924DE83").unwrap(),
        })).unwrap();

    // Phase 3
    assert_eq!(
        pairing.poll_output().unwrap(),
        ClientPairingOutput::SendHttpPairRequest(PairRequest::Phase3(PairPhase3Request {
            device_name: device_name.to_string(),
            encrypted_challenge_response_hash: hex::decode(
                "E21701F44FED0F539053799A50DFDE1073E30F2541FDEADFA22703941948501F",
            )
            .unwrap(),
        }))
    );

    pairing.handle_response(PairResponse::Phase3(PairPhase3Response {
            paired: true,
            server_pairing_secret: hex::decode("B2A62490129E15563B30DB692122105239DF685779A1A42951C9E7D27C786391E9D1A4E24729B63DC594D18AB66377F9234D4F5266478101C599FDF4B3EE9CFDE5855CAF7339E09103A03A1C39EC86FB14FD31DFA2D3F6C8B2B87D5A08183152BCDE9396046B3646391B3789D5CAAEC49B1329E6D4AEF3DAFFC97D756AB4DDF72D78F6E672772A4C488F6D12DF480971CA66FEA2771C09055C2F4070732005E27B583A2032FBD40EF8037034C25713F95E0DB5422D9C4EFF2274A6324CF056F255B64416F0856384A1E0948CE444AC9FB417C2443286245C40904E59B5EF018EC472218D68C4D7F6E0DAF4DA88539D6E52BEF8E9E8332CEFC8B72697D89D7D3CA8A14092147C0F3A9ECB5287D65B5840").unwrap(),
        })).unwrap();

    // Phase 4
    assert_eq!(
            pairing.poll_output().unwrap(),
            ClientPairingOutput::SendHttpPairRequest(PairRequest::Phase4(PairPhase4Request {
                device_name: device_name.to_string(),
                client_pairing_secret: hex::decode(
                    "57FA28789BF7CE69F5DF3E54F3056CDB221C46E0892C5147D9D9B17A29ED4B35ED746CAD0B9789BA9D05A7B121B44C25461366CF1FDD2A319DE946B93F3C2AC0A16C9F88B44BF29FD52E6BA94536315D5016CB9A3CD330854BF00C58D544E765603ED7D262051B0E575487A40BB7CE404E5B9F344E180908FDA5C7C31B643403057805C979A4D12D7B9B88ABE94C0A11605120BA46F8F1FF12097C30373EC23224A91E39B2864D5503F6E1641012467BC5452F82B736D208D5DD92BF16AF7F37058E5BCA272F1B3D35EDD490B969BF9170CE3E8F2B86619799F08DF5657E16403656FA15510F3BF0209B95EEE85682515756DBAB758458CFDD84B9EC95656D050655763DA5C7D9FF1DA19E153E12BEE7",
                ).unwrap(),
    })),
        );

    pairing
        .handle_response(PairResponse::Phase4(PairPhase4Response { paired: true }))
        .unwrap();

    // Before phase 5 we need to set the server certificate
    assert_eq!(
        pairing.poll_output().unwrap(),
        ClientPairingOutput::SetServerIdentifier(Certificate::from_pem(
            Pem::from_str(PAIR_SERVER_CERTIFICATE_PEM).unwrap()
        ))
    );

    // Phase 5
    assert_eq!(
        pairing.poll_output().unwrap(),
        ClientPairingOutput::SendHttpsPairRequest(PairRequest::Phase5(PairPhase5Request {
            device_name: device_name.to_string(),
        })),
    );

    pairing
        .handle_response(PairResponse::Phase4(PairPhase4Response { paired: true }))
        .unwrap();

    // Success
    assert_eq!(pairing.poll_output().unwrap(), ClientPairingOutput::Success);
}
