use std::sync::Arc;

use aes::{
    Aes128,
    cipher::{
        BlockDecryptMut, BlockEncryptMut, KeyIvInit,
        block_padding::Pkcs7,
        consts::{U12, U16},
        inout::InOutBufReserved,
    },
};
use aes_gcm::{AeadInPlace, AesGcm, KeyInit};
use bytes::Bytes;
use cbc::{Decryptor, Encryptor};
use der::{Decode, Encode};
use moonlight_common_crypto::{
    Aes128CbcProvider, Aes128GcmProvider, Certificate, CryptoProvider, PrivateKey, RandomProvider,
    Sha1Provider, Sha256Provider, Signature, SignatureProvider,
};
use moonlight_common_types::error::Error;
use pkcs8::DecodePrivateKey;
use rand_v8::RngCore;
use rsa::{
    RsaPrivateKey, RsaPublicKey,
    pkcs1v15::{SigningKey, VerifyingKey},
    rand_core::OsRng,
};
use sha1::Sha1;
use sha2::{Digest, Sha256};
use signature::{Signer, Verifier};
use spki::DecodePublicKey;
use thiserror::Error;

use crate::rustls::{RustlsConnector, RustlsCryptoProvider};

pub mod rustls;

pub const CRYPTO_PROVIDER: CryptoProvider = CryptoProvider {
    aes_128_gcm_provider: &Aes128GcmImpl,
    aes_128_cbc_provider: &Aes128CbcImpl,
    sha1_provider: &Sha1Impl,
    sha256_provider: &Sha256Impl,
    signature_provider: &SignatureImpl,
    tls_provider: RustlsCryptoProvider::<DefaultRustlsConnector>::TLS_PROVIDER,
    random_provider: &RandomImpl,
};

#[derive(Debug)]
struct Aes128GcmImpl;

impl Aes128GcmProvider for Aes128GcmImpl {
    fn encrypt_aes_128_gcm_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        tag: &mut [u8],
    ) -> Result<(), Error> {
        match iv.len() {
            12 => {
                let cipher = AesGcm::<Aes128, U12>::new(key.into());

                let new_tag = cipher
                    .encrypt_in_place_detached(iv.into(), &[], data)
                    .unwrap();

                tag.copy_from_slice(&new_tag);

                Ok(())
            }
            16 => {
                let cipher = AesGcm::<Aes128, U16>::new(key.into());

                let new_tag = cipher
                    .encrypt_in_place_detached(iv.into(), &[], data)
                    .unwrap();

                tag.copy_from_slice(&new_tag);

                Ok(())
            }
            _ => todo!(),
        }
    }
    fn decrypt_aes_128_gcm_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        tag: &[u8],
    ) -> Result<(), Error> {
        match iv.len() {
            12 => {
                let cipher = AesGcm::<Aes128, U12>::new(key.into());

                cipher
                    .decrypt_in_place_detached(iv.into(), &[], data, tag.into())
                    .unwrap();

                Ok(())
            }
            16 => {
                let cipher = AesGcm::<Aes128, U16>::new(key.into());

                cipher
                    .decrypt_in_place_detached(iv.into(), &[], data, tag.into())
                    .unwrap();

                Ok(())
            }
            _ => todo!(),
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Aes128CbcImpl;

impl Aes128CbcProvider for Aes128CbcImpl {
    fn encrypt_aes_128_cbc_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        in_len: usize,
    ) -> Result<usize, Error> {
        let cipher = Encryptor::<Aes128>::new_from_slices(key, iv).unwrap();

        let output = cipher
            .encrypt_padded_inout_mut::<Pkcs7>(
                InOutBufReserved::from_mut_slice(data, in_len).unwrap(),
            )
            .unwrap();

        Ok(output.len())
    }
    fn decrypt_aes_128_cbc_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
    ) -> Result<usize, Error> {
        let cipher = Decryptor::<Aes128>::new_from_slices(key, iv).unwrap();

        let output = cipher
            .decrypt_padded_inout_mut::<Pkcs7>(data.into())
            .unwrap();

        Ok(output.len())
    }
}

#[derive(Debug, Clone, Copy)]
struct Sha1Impl;

impl Sha1Provider for Sha1Impl {
    fn sha1(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        output.copy_from_slice(&Sha1::digest(data));
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Sha256Impl;

impl Sha256Provider for Sha256Impl {
    fn sha256(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        output.copy_from_slice(&Sha256::digest(data));
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct SignatureImpl;

impl SignatureProvider for SignatureImpl {
    fn sign_data(&self, private_key: PrivateKey<&[u8]>, data: &[u8]) -> Result<Bytes, Error> {
        let private_key = RsaPrivateKey::from_pkcs8_der(private_key.der).unwrap();

        let signing_key = SigningKey::<Sha256>::new(private_key);

        let signature = signing_key.sign(data);
        let signature = Box::<[u8]>::from(signature);

        Ok(signature.into())
    }

    fn signature(&self, certificate: Certificate) -> Result<Signature, Error> {
        let certificate = x509_cert::Certificate::from_der(&certificate.der).unwrap();

        Ok(Signature {
            bitstring: Bytes::copy_from_slice(certificate.signature.raw_bytes()),
        })
    }

    fn verify_signature(
        &self,
        certificate: Certificate<&[u8]>,
        signature: Signature<&[u8]>,
        data: &[u8],
    ) -> Result<bool, Error> {
        let certificate = x509_cert::Certificate::from_der(certificate.der).unwrap();

        let spki = certificate.tbs_certificate.subject_public_key_info;

        let public_key = RsaPublicKey::from_public_key_der(&spki.to_der().unwrap()).unwrap();

        let verifying_key = VerifyingKey::<Sha256>::new(public_key);

        Ok(verifying_key
            .verify(
                data,
                &rsa::pkcs1v15::Signature::try_from(signature.bitstring).unwrap(),
            )
            .is_ok())
    }
}

#[derive(Debug, Error)]
#[error(
    "no rustls backend was found.\nTry specifying a rustls backend by for example enabling the `rustls-ring` feature."
)]
struct NoRustlsBackend;

#[derive(Debug)]
struct DefaultRustlsConnector;

impl RustlsConnector for DefaultRustlsConnector {
    fn rustls_provider() -> Result<Arc<::rustls::crypto::CryptoProvider>, Error> {
        ::rustls::crypto::CryptoProvider::get_default()
            .cloned()
            .ok_or_else(|| Error::Other(NoRustlsBackend.into()))
    }
}

fn secure_rng() -> Result<OsRng, Error> {
    Ok(OsRng)
}

#[derive(Debug, Clone, Copy)]
struct RandomImpl;

impl RandomProvider for RandomImpl {
    fn random_bytes(&self, output: &mut [u8]) -> Result<(), Error> {
        secure_rng()?.fill_bytes(output);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use moonlight_common_crypto::generate_crypto_tests;

    use crate::CRYPTO_PROVIDER;

    generate_crypto_tests!(CRYPTO_PROVIDER);
}
