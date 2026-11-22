use std::str::FromStr;

use moonlight_common_types::{error::Error, server::ServerVersion};
use pem::Pem;

use crate::http::{
    ClientIdentifier, ClientSecret, ServerIdentifier,
    pair::{
        HashAlgorithm, PairPin, PairRequest, PairResponse, PairingCryptoBackend,
        client::{ClientPairing, ClientPairingOutput},
        phase1::{PairPhase1Request, PairPhase1Response},
        phase2::{PairPhase2Request, PairPhase2Response},
        phase3::{PairPhase3Request, PairPhase3Response},
        phase4::{PairPhase4Request, PairPhase4Response},
        phase5::PairPhase5Request,
        tests::{
            PAIR_CLIENT_CERTIFICATE_PEM, PAIR_CLIENT_PRIVATE_KEY_PEM, PAIR_SERVER_CERTIFICATE_PEM,
        },
    },
};

struct TestBackend;

impl PairingCryptoBackend for TestBackend {
    fn generate_client_identity(&self) -> Result<(ClientIdentifier, ClientSecret), Error> {
        unimplemented!()
    }

    fn hash(&self, algorithm: HashAlgorithm, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        todo!()
    }

    fn random_bytes(&self, data: &mut [u8]) -> Result<(), Error> {
        unimplemented!()
    }

    fn encrypt_aes(&self, key: &[u8], plaintext: &[u8]) -> Result<Vec<u8>, Error> {
        todo!()
    }

    fn decrypt_aes(&self, key: &[u8], ciphertext: &[u8]) -> Result<Vec<u8>, Error> {
        todo!()
    }

    fn client_signature(&self, client_certificate: &ClientIdentifier) -> Result<Vec<u8>, Error> {
        todo!()
    }

    fn server_signature(&self, server_certificate: &ServerIdentifier) -> Result<Vec<u8>, Error> {
        todo!()
    }

    fn verify_signature(
        &self,
        server_secret: &[u8],
        server_signature: &[u8],
        server_certificate: &ServerIdentifier,
    ) -> Result<bool, Error> {
        todo!()
    }

    fn sign_data(&self, private_key: &ClientSecret, data: &[u8]) -> Result<Vec<u8>, Error> {
        todo!()
    }
}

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
        ClientIdentifier::from_pem(Pem::from_str(PAIR_CLIENT_CERTIFICATE_PEM).unwrap()),
        ClientSecret::from_pem(Pem::from_str(PAIR_CLIENT_PRIVATE_KEY_PEM).unwrap()),
        ServerVersion::new(7, 1, 143, -1),
        device_name.clone(),
        pin,
        salt,
        challenge,
        client_pair_secret,
        TestBackend,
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
        ClientPairingOutput::SetServerIdentifier(ServerIdentifier::from_pem(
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
