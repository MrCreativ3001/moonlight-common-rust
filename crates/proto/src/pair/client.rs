use moonlight_common_crypto::{
    Certificate, CryptoProvider, PrivateKey, SharedCryptoProvider, Signature,
};
use moonlight_common_types::{error::Error, server::ServerVersion};
use tracing::{Level, Span, debug, debug_span, instrument};

use moonlight_common_types::http::pair::{
    CHALLENGE_LENGTH, PairPin, PairRequest, PairResponse, SALT_LENGTH, phase1::PairPhase1Request,
    phase2::PairPhase2Request, phase3::PairPhase3Request, phase4::PairPhase4Request,
    phase5::PairPhase5Request,
};

use crate::pair::{HashAlgorithm, hash_algorithm_for_server};

#[cfg(test)]
#[path = "client_tests.rs"]
mod tests;

///
/// A polled output of [ClientPairing].
///
#[derive(Debug, PartialEq)]
pub enum ClientPairingOutput {
    /// Send this request over http to the [PairEndpoint](super::PairEndpoint) and wait for the response.
    ///
    /// The response MUST then be passed into [ClientPairing::handle_response].
    SendHttpPairRequest(PairRequest),
    /// Sets the [ServerIdentifier] for future https requests.
    ///
    /// After this is returned from the implementation https requests are allowed to be returned and all requests MUST have this identifier / certificate.
    /// If this is not the case cancel the connection because a MITM is likely happening.
    SetServerIdentifier(Certificate),
    /// Send this request over https to the [PairEndpoint](super::PairEndpoint) and wait for the response.
    /// The [ServerIdentifier] must be the https certificate of the server. If this is not the case the request MUST fail because a MITM is likely.
    ///
    /// The response MUST then be passed into [ClientPairing::handle_response].
    SendHttpsPairRequest(PairRequest),
    /// Pairing to the server was successful.
    /// The client identity and the server identifier from [ClientPairingOutput::SetServerIdentifier] can be used on the server to make authenticated https requests.
    ///
    /// The [ClientPairing] struct can now be dropped.
    Success,
}

const KEY_LENGTH: usize = 16;
const CLIENT_PAIR_SECRET_LENGTH: usize = 16;

/// A sans io struct that will pair to a server using the given values.
///
/// After any function returns an error the struct MUST NOT be used again and the [UnpairEndpoint](moonlight_common_types::http::unpair::UnpairEndpoint) must be called.
pub struct ClientPairing {
    span: Span,
    crypto_provider: SharedCryptoProvider,
    client_certificate: Certificate,
    client_private_key: PrivateKey,
    hash_algorithm: HashAlgorithm,
    device_name: String,
    salt: [u8; SALT_LENGTH],
    aes_key: [u8; KEY_LENGTH],
    secret: [u8; CLIENT_PAIR_SECRET_LENGTH],
    state: Option<State>,
}

#[derive(Debug)]
enum State {
    Error,
    SendPhase1 {
        challenge: [u8; CHALLENGE_LENGTH],
    },
    RecvPhase1 {
        challenge: [u8; CHALLENGE_LENGTH],
    },
    SendPhase2 {
        challenge: [u8; CHALLENGE_LENGTH],
        server_certificate: Certificate,
    },
    RecvPhase2 {
        challenge: [u8; CHALLENGE_LENGTH],
        server_certificate: Certificate,
    },
    SendPhase3 {
        challenge: [u8; CHALLENGE_LENGTH],
        server_certificate: Certificate,
        server_response_hash: [u8; HashAlgorithm::MAX_HASH_LEN],
        server_challenge: [u8; CHALLENGE_LENGTH],
    },
    RecvPhase3 {
        challenge: [u8; CHALLENGE_LENGTH],
        server_certificate: Certificate,
        server_response_hash: [u8; HashAlgorithm::MAX_HASH_LEN],
    },
    SendPhase4 {
        server_certificate: Certificate,
    },
    RecvPhase4 {
        server_certificate: Certificate,
    },
    SetCertificate {
        server_certificate: Certificate,
    },
    SendPhase5 {},
    RecvPhase5 {},
    Success,
}

impl ClientPairing {
    pub fn new(
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        server_version: ServerVersion,
        device_name: String,
        pin: PairPin,
        crypto_provider: SharedCryptoProvider,
    ) -> Result<Self, Error> {
        let mut salt = [0; _];
        crypto_provider.random_provider.random_bytes(&mut salt)?;

        let mut challenge = [0; _];
        crypto_provider
            .random_provider
            .random_bytes(&mut challenge)?;

        let mut client_pair_secret = [0; _];
        crypto_provider
            .random_provider
            .random_bytes(&mut client_pair_secret)?;

        Self::new_inner(
            client_certificate,
            client_private_key,
            server_version,
            device_name,
            pin,
            salt,
            challenge,
            client_pair_secret,
            crypto_provider,
        )
    }
    pub(crate) fn new_inner(
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        server_version: ServerVersion,
        device_name: String,
        pin: PairPin,
        salt: [u8; SALT_LENGTH],
        challenge: [u8; CHALLENGE_LENGTH],
        client_pair_secret: [u8; CLIENT_PAIR_SECRET_LENGTH],
        crypto_provider: SharedCryptoProvider,
    ) -> Result<Self, Error> {
        let hash_algorithm = hash_algorithm_for_server(server_version);
        let aes_key = generate_aes_key(crypto_provider, hash_algorithm, salt, pin)?;

        let span = debug_span!("moonlight::client::pairing");

        Ok(Self {
            span,
            client_certificate,
            client_private_key,
            device_name,
            hash_algorithm,
            salt,
            aes_key,
            secret: client_pair_secret,
            state: Some(State::SendPhase1 { challenge }),
            crypto_provider,
        })
    }

    /// Handle the response after sending a request.
    #[instrument(level = Level::DEBUG, parent = &self.span, fields(state = ?&self.state), skip(self), ret, err)]
    pub fn handle_response(&mut self, response: PairResponse) -> Result<(), Error> {
        let state = self
            .state
            .take()
            .expect("no state found inside of ClientPairing, this is a bug!");

        match state {
            State::Error => {
                panic!(
                    "The ClientPairing implementation already errored. It cannot be used again!"
                );
            }
            State::RecvPhase1 { challenge } => {
                let PairResponse::Phase1(response) = response else {
                    debug!(reason = "wrong response", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                };

                if !response.paired {
                    debug!(reason = "response.paired = false", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                }

                let Some(server_certificate) = response.certificate else {
                    debug!(reason = "no certificate", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                };

                self.state = Some(State::SendPhase2 {
                    challenge,
                    server_certificate: Certificate::try_from(server_certificate)
                        .map_err(|err| Error::InvalidCertificate(err.to_string()))?,
                });

                Ok(())
            }
            State::RecvPhase2 {
                challenge,
                server_certificate,
            } => {
                let PairResponse::Phase2(mut response) = response else {
                    debug!(reason = "wrong response", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                };

                if !response.paired {
                    debug!(reason = "response.paired = false", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                }

                self.crypto_provider
                    .aes_128_provider
                    .decrypt_aes_128_in_place(&self.aes_key, &mut response.encrypted_response)?;
                let response = response.encrypted_response;

                let required_len = self.hash_algorithm.hash_len() + CHALLENGE_LENGTH;
                if response.len() < required_len {
                    debug!(
                        reason = "response is smaller than expected",
                        len_got = response.len(),
                        len_expected = required_len,
                        "pairing failed"
                    );

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                }

                let hash_len = self.hash_algorithm.hash_len();

                let mut server_response_hash = [0; _];
                server_response_hash[0..hash_len].copy_from_slice(&response[0..hash_len]);

                let mut server_challenge = [0; _];
                server_challenge[0..CHALLENGE_LENGTH]
                    .copy_from_slice(&response[hash_len..(hash_len + CHALLENGE_LENGTH)]);

                self.state = Some(State::SendPhase3 {
                    challenge,
                    server_certificate,
                    server_response_hash,
                    server_challenge,
                });

                Ok(())
            }
            State::RecvPhase3 {
                challenge,
                server_certificate,
                server_response_hash,
            } => {
                let PairResponse::Phase3(response) = response else {
                    debug!(reason = "wrong response", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                };

                if !response.paired {
                    debug!(reason = "response.paired = false", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                }

                // Validate server response
                let expected_len = 16;
                if response.server_pairing_secret.len() < expected_len {
                    debug!(
                        reason = "response.server_pairing_secret too short",
                        got_len = response.server_pairing_secret.len(),
                        expected_len = expected_len,
                        "pairing failed"
                    );

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                }

                let mut server_secret = [0; 16];
                server_secret.copy_from_slice(&response.server_pairing_secret[0..16]);

                let server_signature = &response.server_pairing_secret[16..];

                match self
                    .crypto_provider
                    .signature_rsa_pkcs1_sha256_provider
                    .verify_signature(
                        server_certificate.as_ref(),
                        Signature {
                            bitstring: server_signature,
                        },
                        &server_secret,
                    ) {
                    Err(Error::DataVerificationFailed(error)) => {
                        debug!(
                            %error,
                            reason = "verify signature failed -> MITM likely -> cancelling pairing",
                            "pairing failed"
                        );

                        // MITM likely, cancel here

                        self.state = Some(State::Error);
                        return Err(Error::PairingFailed);
                    }
                    value => value?,
                }

                let mut expected_response = Vec::new();
                expected_response.extend_from_slice(&challenge);
                expected_response.extend_from_slice(
                    &self
                        .crypto_provider
                        .certificate_provider
                        .signature(server_certificate.clone())?
                        .bitstring,
                );
                expected_response.extend_from_slice(&server_secret);

                let mut expected_response_hash = [0; HashAlgorithm::MAX_HASH_LEN];
                hash_size_uneq(
                    self.crypto_provider,
                    self.hash_algorithm,
                    &expected_response,
                    &mut expected_response_hash,
                )?;

                if server_response_hash != expected_response_hash {
                    debug!(
                        reason = "server_response_hash != expected_response_hash, user likely entered wrong pin",
                        "pairing failed"
                    );

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailedWrongPin);
                }

                self.state = Some(State::SendPhase4 { server_certificate });

                Ok(())
            }
            State::RecvPhase4 { server_certificate } => {
                let PairResponse::Phase4(response) = response else {
                    debug!(reason = "wrong response", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                };

                if !response.paired {
                    debug!(reason = "response.paired = false", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                }

                self.state = Some(State::SetCertificate { server_certificate });

                Ok(())
            }
            State::RecvPhase5 {} => {
                let PairResponse::Phase4(response) = response else {
                    debug!(reason = "wrong response", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                };

                if !response.paired {
                    debug!(reason = "response.paired = false", "pairing failed");

                    self.state = Some(State::Error);
                    return Err(Error::PairingFailed);
                }

                self.state = Some(State::Success);

                Ok(())
            }
            _ => panic!("A call to [ClientPairing::poll_output] was expected!"),
        }
    }

    /// Poll for new actions or events.
    ///
    /// If this returns [ClientPairingOutput::SetServerIdentifier] you MUST poll this function again, without calling [ClientPairing::handle_response]
    #[instrument(level = Level::DEBUG, parent = &self.span, fields(state = ?&self.state), skip(self), ret, err)]
    pub fn poll_output(&mut self) -> Result<ClientPairingOutput, Error> {
        let state = self
            .state
            .take()
            .expect("no state found inside of ClientPairing, this is a bug!");

        match state {
            State::Error => {
                panic!(
                    "The ClientPairing implementation already errored. It cannot be used again!"
                );
            }
            State::SendPhase1 { challenge } => {
                self.state = Some(State::RecvPhase1 { challenge });

                Ok(ClientPairingOutput::SendHttpPairRequest(
                    PairRequest::Phase1(PairPhase1Request {
                        client_certificate: self.client_certificate.clone().into(),
                        device_name: self.device_name.clone(),
                        salt: self.salt,
                    }),
                ))
            }
            State::SendPhase2 {
                challenge,
                server_certificate,
            } => {
                let mut encrypted_challenge: [u8; _] = challenge;
                self.crypto_provider
                    .aes_128_provider
                    .encrypt_aes_128_in_place(&self.aes_key, &mut encrypted_challenge)?;

                self.state = Some(State::RecvPhase2 {
                    challenge,
                    server_certificate,
                });

                Ok(ClientPairingOutput::SendHttpPairRequest(
                    PairRequest::Phase2(PairPhase2Request {
                        device_name: self.device_name.to_string(),
                        encrypted_challenge: encrypted_challenge.to_vec(),
                    }),
                ))
            }
            State::SendPhase3 {
                challenge,
                server_certificate,
                server_response_hash,
                server_challenge,
            } => {
                let mut challenge_response = Vec::new();
                challenge_response.extend_from_slice(&server_challenge);
                challenge_response.extend_from_slice(
                    &self
                        .crypto_provider
                        .certificate_provider
                        .signature(self.client_certificate.clone())?
                        .bitstring,
                );
                challenge_response.extend_from_slice(&self.secret);

                let mut challenge_response_hash = [0; HashAlgorithm::MAX_HASH_LEN];
                hash_size_uneq(
                    self.crypto_provider,
                    self.hash_algorithm,
                    &challenge_response,
                    &mut challenge_response_hash[0..self.hash_algorithm.hash_len()],
                )?;

                self.crypto_provider
                    .aes_128_provider
                    .encrypt_aes_128_in_place(
                        &self.aes_key,
                        &mut challenge_response_hash[0..self.hash_algorithm.hash_len()],
                    )?;
                let encrypted_challenge_response_hash =
                    &challenge_response_hash[0..self.hash_algorithm.hash_len()];

                self.state = Some(State::RecvPhase3 {
                    challenge,
                    server_certificate,
                    server_response_hash,
                });

                Ok(ClientPairingOutput::SendHttpPairRequest(
                    PairRequest::Phase3(PairPhase3Request {
                        device_name: self.device_name.clone(),
                        encrypted_challenge_response_hash: encrypted_challenge_response_hash
                            .to_vec(),
                    }),
                ))
            }
            State::SendPhase4 { server_certificate } => {
                // Send the server out signed certificate
                let mut client_pairing_secret = Vec::new();
                client_pairing_secret.extend_from_slice(&self.secret);
                client_pairing_secret.extend_from_slice(
                    &self
                        .crypto_provider
                        .signature_rsa_pkcs1_sha256_provider
                        .sign_data(self.client_private_key.as_ref(), &self.secret)?,
                );

                self.state = Some(State::RecvPhase4 { server_certificate });

                Ok(ClientPairingOutput::SendHttpPairRequest(
                    PairRequest::Phase4(PairPhase4Request {
                        device_name: self.device_name.clone(),
                        client_pairing_secret,
                    }),
                ))
            }
            State::SetCertificate { server_certificate } => {
                self.state = Some(State::SendPhase5 {});

                Ok(ClientPairingOutput::SetServerIdentifier(server_certificate))
            }
            State::SendPhase5 {} => {
                self.state = Some(State::RecvPhase5 {});

                Ok(ClientPairingOutput::SendHttpsPairRequest(
                    PairRequest::Phase5(PairPhase5Request {
                        device_name: self.device_name.clone(),
                    }),
                ))
            }
            State::Success => Ok(ClientPairingOutput::Success),
            _ => panic!(
                "After a call to [ClientPairing::poll_output] [ClientPairing::handle_response] must be called. Please see the usage of ClientPairing."
            ),
        }
    }
}

fn salt_pin(salt: [u8; SALT_LENGTH], pin: PairPin) -> [u8; SALT_LENGTH + 4] {
    let mut out = [0u8; SALT_LENGTH + 4];

    out[0..16].copy_from_slice(&salt);

    let pin_utf8 = pin
        .array()
        .map(|value| char::from_digit(value as u32, 10).expect("a pin digit between 0-9") as u8);

    out[16..].copy_from_slice(&pin_utf8);

    out
}

fn hash_size_uneq(
    provider: &CryptoProvider,
    algorithm: HashAlgorithm,
    data: &[u8],
    output: &mut [u8],
) -> Result<(), Error> {
    let mut hash = [0u8; HashAlgorithm::MAX_HASH_LEN];

    match algorithm {
        HashAlgorithm::Sha1 => provider.sha1_provider.sha1(data, &mut hash)?,
        HashAlgorithm::Sha256 => provider.sha256_provider.sha256(data, &mut hash)?,
    };

    output.copy_from_slice(&hash[0..output.len()]);

    Ok(())
}

fn generate_aes_key(
    provider: &CryptoProvider,
    algorithm: HashAlgorithm,
    salt: [u8; SALT_LENGTH],
    pin: PairPin,
) -> Result<[u8; KEY_LENGTH], Error> {
    let mut hash = [0u8; KEY_LENGTH];

    let salted = salt_pin(salt, pin);
    hash_size_uneq(provider, algorithm, &salted, &mut hash)?;

    Ok(hash)
}
