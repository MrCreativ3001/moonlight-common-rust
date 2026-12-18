use std::{str::FromStr, time::Duration};

use tracing::debug;

use aes::{
    Aes128,
    cipher::{
        BlockDecrypt, BlockDecryptMut, BlockEncrypt, BlockEncryptMut, KeyIvInit,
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
    Aes128CbcProvider, Aes128GcmProvider, Aes128Provider, Certificate, CertificateProvider,
    CryptoProvider, PrivateKey, RandomProvider, RsaPkcs1Sha256Provider, Sha1Provider,
    Sha256Provider, Signature, round_to_pkcs7_padded_len,
};
use moonlight_common_types::error::Error;
use pkcs8::{DecodePrivateKey, EncodePrivateKey};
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
use x509_cert::{
    builder::{Builder, CertificateBuilder, Profile},
    name::Name,
    serial_number::SerialNumber,
    time::Validity,
};

#[cfg(feature = "rustls")]
mod rustls;

/// Crypto Provider without TLS support.
pub const NO_TLS_CRYPTO_PROVIDER: CryptoProvider = CryptoProvider {
    aes_128_provider: &Aes128Impl,
    aes_128_gcm_provider: &Aes128GcmImpl,
    aes_128_cbc_provider: &Aes128CbcImpl,
    sha1_provider: &Sha1Impl,
    sha256_provider: &Sha256Impl,
    certificate_provider: &CertificateImpl,
    signature_rsa_pkcs1_sha256_provider: &RsaPkcs1Sha256Impl,
    tls_provider: moonlight_common_crypto::disabled::CRYPTO_PROVIDER_DISABLED.tls_provider,
    random_provider: &RandomImpl,
};

#[cfg(feature = "rustls")]
#[cfg_attr(
    feature = "rustls-ring",
    deprecated(note = "the ring backend doesn't support post-quantum algorithms")
)]
pub const CRYPTO_PROVIDER: CryptoProvider = CryptoProvider {
    tls_provider: moonlight_common_crypto::rustls_0_23::RustlsCryptoProvider::<
        rustls::CustomConnector,
    >::TLS_PROVIDER,
    ..NO_TLS_CRYPTO_PROVIDER
};

#[derive(Debug)]
struct Aes128Impl;

const ERROR_AES_KEY: &str = "the aes key isn't 16 bytes long";
const ERROR_AES_DATA: &str = "the aes data isn't a multiple of 16 bytes";

impl Aes128Provider for Aes128Impl {
    fn encrypt_aes_128_in_place(&self, key: &[u8], data: &mut [u8]) -> Result<(), Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_KEY));
        }
        if !data.len().is_multiple_of(16) {
            return Err(Error::InvalidBufferSize(ERROR_AES_DATA));
        }

        let cipher = Aes128::new(key.into());

        for block in data.as_chunks_mut::<16>().0 {
            cipher.encrypt_block(block.into());
        }

        Ok(())
    }
    fn decrypt_aes_128_in_place(&self, key: &[u8], data: &mut [u8]) -> Result<(), Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_KEY));
        }
        if !data.len().is_multiple_of(16) {
            return Err(Error::InvalidBufferSize(ERROR_AES_DATA));
        }

        let cipher = Aes128::new(key.into());

        for block in data.as_chunks_mut::<16>().0 {
            cipher.decrypt_block(block.into());
        }

        Ok(())
    }
}

#[derive(Debug)]
struct Aes128GcmImpl;

const ERROR_AES_GCM_KEY: &str = "the aes gcm key isn't 16 bytes long";
const ERROR_AES_GCM_IV: &str = "the aes gcm iv isn't 12 or 16 bytes long";
const ERROR_AES_GCM_TAG: &str = "the aes gcm tag isn't 16 bytes long";
const ERROR_AES_GCM_TAG_VERIFY: &str = "failed to verify gcm data";

impl Aes128GcmProvider for Aes128GcmImpl {
    fn encrypt_aes_128_gcm_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
        tag: &mut [u8],
    ) -> Result<(), Error> {
        if key.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_KEY));
        }
        if tag.len() != 16 {
            return Err(Error::InvalidBufferSize(ERROR_AES_GCM_TAG));
        }

        match iv.len() {
            12 => {
                let cipher = AesGcm::<Aes128, U12>::new(key.into());

                let new_tag = cipher
                    .encrypt_in_place_detached(iv.into(), &[], data)
                    .expect("failed to encrypt aes gcm data");

                tag.copy_from_slice(&new_tag);

                Ok(())
            }
            16 => {
                let cipher = AesGcm::<Aes128, U16>::new(key.into());

                let new_tag = cipher
                    .encrypt_in_place_detached(iv.into(), &[], data)
                    .expect("failed to encrypt aes gcm data");

                tag.copy_from_slice(&new_tag);

                Ok(())
            }
            _ => Err(Error::InvalidBufferSize(ERROR_AES_GCM_IV)),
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
                    .map_err(|_| Error::DataVerificationFailed(ERROR_AES_GCM_TAG_VERIFY))?;

                Ok(())
            }
            16 => {
                let cipher = AesGcm::<Aes128, U16>::new(key.into());

                cipher
                    .decrypt_in_place_detached(iv.into(), &[], data, tag.into())
                    .map_err(|_| Error::DataVerificationFailed(ERROR_AES_GCM_TAG_VERIFY))?;

                Ok(())
            }
            _ => Err(Error::InvalidBufferSize(ERROR_AES_GCM_IV)),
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
        if data.len() < round_to_pkcs7_padded_len(in_len) {
            debug!(data_len = %data.len(), "faild to encrypt aes cbc");
            return Err(Error::InvalidBufferSize(
                "data has an invalid buffer for encrypting aes cbc size",
            ));
        }

        let cipher = Encryptor::<Aes128>::new_from_slices(key, iv)
            .expect("invalid aes cbc key or iv length");

        let output = cipher
            .encrypt_padded_inout_mut::<Pkcs7>(
                InOutBufReserved::from_mut_slice(data, in_len)
                    .expect("in_len is bigger than data.len()"),
            )
            .expect("failed to encrypt aes cbc");

        Ok(output.len())
    }
    fn decrypt_aes_128_cbc_in_place(
        &self,
        key: &[u8],
        iv: &[u8],
        data: &mut [u8],
    ) -> Result<usize, Error> {
        let cipher = Decryptor::<Aes128>::new_from_slices(key, iv)
            .expect("invalid aes cbc key or iv length");

        let output = cipher
            .decrypt_padded_inout_mut::<Pkcs7>(data.into())
            .map_err(|_| Error::DecryptFailed("failed to unpad aes cbc"))?;

        Ok(output.len())
    }
}

#[derive(Debug, Clone, Copy)]
struct Sha1Impl;

const ERROR_SHA1_OUTPUT: &str = "the output buffer isn't 20 bytes long";

impl Sha1Provider for Sha1Impl {
    fn sha1(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        if output.len() != 20 {
            return Err(Error::InvalidBufferSize(ERROR_SHA1_OUTPUT));
        }

        output.copy_from_slice(&Sha1::digest(data));
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct Sha256Impl;

const ERROR_SHA256_OUTPUT: &str = "the output buffer isn't 32 bytes long";

impl Sha256Provider for Sha256Impl {
    fn sha256(&self, data: &[u8], output: &mut [u8]) -> Result<(), Error> {
        if output.len() != 32 {
            return Err(Error::InvalidBufferSize(ERROR_SHA256_OUTPUT));
        }

        output.copy_from_slice(&Sha256::digest(data));
        Ok(())
    }
}

#[derive(Debug, Clone, Copy)]
struct CertificateImpl;

impl CertificateProvider for CertificateImpl {
    fn generate_new_client_certificate(&self) -> Result<(Certificate, PrivateKey), Error> {
        // Generate Private Key
        let private_key =
            RsaPrivateKey::new(&mut secure_rng()?, 2048).expect("failed to generate private key");
        let private_key_der = private_key
            .to_pkcs8_der()
            .expect("failed to convert private key into der");

        // Generate Certificate
        let public_key = private_key.to_public_key();

        let serial_number = SerialNumber::from(1u32);
        let validity = Validity::from_now(Duration::from_secs(60 * 60 * 24 * 365))
            .expect("invalid certificate validity");
        // This is a valid subject
        #[allow(clippy::unwrap_used)]
        let subject =
            Name::from_str("C=US,ST=CA,L=San Francisco,O=Example Corp,CN=example.com").unwrap();
        let subject_public_key_info = spki::SubjectPublicKeyInfo::from_key(public_key)
            .expect("failed to create public key info from public key");

        let cert_signer = SigningKey::<Sha256>::new(private_key);

        let certificate = CertificateBuilder::new(
            Profile::Root,
            serial_number,
            validity,
            subject,
            subject_public_key_info,
            &cert_signer,
        )
        .expect("failed to create certificate builder")
        .build()
        .expect("failed to build certificate");

        Ok((
            Certificate {
                der: certificate
                    .to_der()
                    .expect("failed to convert certificate to der")
                    .into(),
            },
            PrivateKey {
                der: Bytes::copy_from_slice(private_key_der.as_bytes()),
            },
        ))
    }

    fn signature(&self, certificate: Certificate) -> Result<Signature, Error> {
        let certificate = x509_cert::Certificate::from_der(&certificate.der)
            .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        Ok(Signature {
            bitstring: Bytes::copy_from_slice(certificate.signature.raw_bytes()),
        })
    }
}

#[derive(Debug)]
struct RsaPkcs1Sha256Impl;

impl RsaPkcs1Sha256Provider for RsaPkcs1Sha256Impl {
    fn sign_data(&self, private_key: PrivateKey<&[u8]>, data: &[u8]) -> Result<Bytes, Error> {
        let private_key = RsaPrivateKey::from_pkcs8_der(private_key.der)
            .map_err(|err| Error::InvalidPrivateKey(err.to_string()))?;

        let signing_key = SigningKey::<Sha256>::new(private_key);

        let signature = signing_key.sign(data);
        let signature = Box::<[u8]>::from(signature);

        Ok(signature.into())
    }

    fn verify_signature(
        &self,
        certificate: Certificate<&[u8]>,
        signature: Signature<&[u8]>,
        data: &[u8],
    ) -> Result<(), Error> {
        let certificate = x509_cert::Certificate::from_der(certificate.der)
            .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        let spki = certificate.tbs_certificate.subject_public_key_info;

        let public_key = RsaPublicKey::from_public_key_der(
            &spki
                .to_der()
                .map_err(|err| Error::InvalidCertificate(err.to_string()))?,
        )
        .map_err(|err| Error::InvalidCertificate(err.to_string()))?;

        let verifying_key = VerifyingKey::<Sha256>::new(public_key);

        verifying_key
            .verify(
                data,
                &rsa::pkcs1v15::Signature::try_from(signature.bitstring)
                    .expect("Signature::try_from with bytes shouldn't fail"),
            )
            .map_err(|_| Error::DataVerificationFailed("failed to verify data with certificate"))?;

        Ok(())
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
#[allow(deprecated)]
mod tests {
    use moonlight_common_crypto::generate_crypto_tests;

    generate_crypto_tests!(crate::NO_TLS_CRYPTO_PROVIDER);
}
