use bytes::Bytes;
use moonlight_common_crypto::{Certificate, PrivateKey};
use moonlight_common_proto::{
    SharedCryptoProvider,
    pair::client::{ClientPairing, ClientPairingOutput},
    stream::MoonlightStreamSetup,
};
use moonlight_common_types::{
    app::{App, AppId},
    connection::{MoonlightStreamConfig, MoonlightStreamSettings},
    encryption::{AesIv, AesKey, SunshineEncryption},
    error::Error,
    http::{
        ClientInfo, DEFAULT_HTTP_PAIR_TIMEOUT, DEFAULT_HTTP_TIMEOUT, DEFAULT_UNIQUE_ID,
        app_list::{AppListEndpoint, AppListRequest},
        box_art::{AppBoxArtEndpoint, AppBoxArtRequest},
        cancel::{CancelEndpoint, CancelRequest},
        launch::{ClientStreamRequest, LaunchEndpoint},
        pair::{PairEndpoint, PairPin},
        resume::ResumeEndpoint,
        server_info::{ServerInfoEndpoint, ServerInfoRequest, ServerInfoResponse},
        unpair::{UnpairEndpoint, UnpairRequest},
    },
    video::VideoCapabilities,
};
use tokio::{select, time::sleep};
use tracing::{Level, instrument, warn};

use crate::stream::MoonlightStream;

pub mod magic_packet;
mod request;

struct ClientAuth {
    client_certificate: Certificate,
    client_private_key: PrivateKey,
    server_certificate: Certificate,
}

pub struct MoonlightClient {
    crypto_provider: SharedCryptoProvider,
    address: String,
    http_port: u16,
    unique_id: String,
    auth: Option<ClientAuth>,
    /// The bool says if the request was made authenticated
    cache_info: Option<(bool, ServerInfoResponse)>,
    cache_apps: Option<Vec<App>>,
}

impl MoonlightClient {
    pub fn new(
        address: String,
        http_port: u16,
        unique_id: Option<String>,
        crypto_provider: SharedCryptoProvider,
    ) -> Result<Self, Error> {
        Ok(Self {
            crypto_provider,
            unique_id: unique_id.unwrap_or_else(|| DEFAULT_UNIQUE_ID.to_string()),
            address,
            http_port,
            auth: None,
            cache_info: None,
            cache_apps: None,
        })
    }

    pub fn address(&self) -> &str {
        &self.address
    }
    pub fn http_port(&self) -> u16 {
        self.http_port
    }

    pub fn http_address(&self) -> String {
        format!("{}:{}", self.address, self.http_port)
    }

    pub fn clear_cache(&mut self) {
        self.cache_info = None;
        self.cache_apps = None;
    }

    pub fn clear_identity(&mut self) {
        self.auth = None;

        self.clear_cache();
    }
    pub fn set_identity(
        &mut self,
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        server_certificate: Certificate,
    ) -> Result<(), Error> {
        self.auth = Some(ClientAuth {
            client_certificate,
            client_private_key,
            server_certificate,
        });

        Ok(())
    }
    pub fn identity(&self) -> Option<(Certificate, PrivateKey, Certificate)> {
        self.auth.as_ref().map(|auth| {
            (
                auth.client_certificate.clone(),
                auth.client_private_key.clone(),
                auth.server_certificate.clone(),
            )
        })
    }

    fn client_info(&self) -> Result<ClientInfo, Error> {
        let mut random_bytes: uuid::Bytes = [0; _];
        self.crypto_provider
            .random_provider
            .random_bytes(&mut random_bytes)?;

        let uuid = uuid::Builder::from_random_bytes(random_bytes).into_uuid();

        Ok(ClientInfo {
            unique_id: self.unique_id.clone(),
            uuid,
        })
    }

    pub async fn pair(
        &mut self,
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        device_name: String,
        pin: PairPin,
    ) -> Result<(), Error> {
        self.clear_identity();
        let info = self.server_info().await?;
        let hostport = self.http_address();

        match self
            .pair_inner(
                client_certificate,
                client_private_key,
                device_name,
                pin,
                &hostport,
                &info,
            )
            .await
        {
            Ok(value) => Ok(value),
            Err(err) => {
                let client_info = self.client_info()?;

                select! {
                    _ = sleep(DEFAULT_HTTP_PAIR_TIMEOUT) => {
                        return Err(Error::ConnectionTimeout);
                    }
                    result = request::make_request_response_text::<UnpairEndpoint>(self.crypto_provider, client_info.clone(), None, &hostport, UnpairRequest {}) => {
                        if let Err(err) = result {
                            warn!(error = %err, "failed to cancel pairing attempt by unpairing");
                        }
                    }
                }

                Err(err)
            }
        }
    }
    async fn pair_inner(
        &mut self,
        client_certificate: Certificate,
        client_private_key: PrivateKey,
        device_name: String,
        pin: PairPin,
        hostport: &str,
        info: &ServerInfoResponse,
    ) -> Result<(), Error> {
        let https_hostport = format!("{}:{}", self.address, info.https_port);

        let mut pair_client = ClientPairing::new(
            client_certificate.clone(),
            client_private_key.clone(),
            info.app_version,
            device_name,
            pin,
            self.crypto_provider,
        )?;

        let mut auth = None;

        loop {
            match pair_client.poll_output()? {
                ClientPairingOutput::SendHttpPairRequest(request) => {
                    let client_info = self.client_info()?;

                    select! {
                        _ = sleep(DEFAULT_HTTP_PAIR_TIMEOUT) => {
                            return Err(Error::ConnectionTimeout);
                        }
                        result = request::make_request_response_text::<PairEndpoint>(self.crypto_provider, client_info.clone(), None, hostport, request) => {
                            let response = result?;

                            pair_client.handle_response(response)?;
                        }
                    }
                }
                ClientPairingOutput::SetServerIdentifier(server_certificate) => {
                    assert!(auth.is_none());

                    auth = Some(ClientAuth {
                        client_certificate: client_certificate.clone(),
                        client_private_key: client_private_key.clone(),
                        server_certificate,
                    });
                }
                ClientPairingOutput::SendHttpsPairRequest(request) => {
                    assert!(auth.is_some());

                    let client_info = self.client_info()?;

                    select! {
                        _ = sleep(DEFAULT_HTTP_PAIR_TIMEOUT) => {
                            return Err(Error::ConnectionTimeout);
                        }
                        result = request::make_request_response_text::<PairEndpoint>(self.crypto_provider, client_info.clone(), auth.as_ref(), &https_hostport, request) => {
                            let response = result?;

                            pair_client.handle_response(response)?;
                        }
                    }
                }
                ClientPairingOutput::Success => {
                    break;
                }
            }
        }

        // Assign new certs and private key
        assert!(auth.is_some());
        self.auth = auth;

        Ok(())
    }

    #[instrument(level = Level::DEBUG, skip_all, ret)]
    async fn require_https_hostport(&mut self) -> Result<String, Error> {
        if let Some((_, cache)) = &self.cache_info {
            return Ok(format!("{}:{}", self.address, cache.https_port));
        }

        if self.auth.is_none() {
            return Err(Error::Unauthenticated);
        }

        // Make an unauthorized request
        let hostport = self.http_address();

        select! {
            _ = sleep(DEFAULT_HTTP_TIMEOUT) => {
                Err(Error::ConnectionTimeout)
            }
            result = request::make_request_response_text::<ServerInfoEndpoint>(self.crypto_provider, self.client_info()?, None, &hostport, ServerInfoRequest {}) => {
                let response = result?;
                let https_hostport = format!("{}:{}", self.address, response.https_port);

                self.cache_info = Some((false, response));

                Ok(https_hostport)
            }
        }
    }

    // TODO: maybe make a seperate ServerInfo struct so that we don't need to return a http response
    #[instrument(level = Level::DEBUG, skip_all)]
    pub async fn server_info(&mut self) -> Result<ServerInfoResponse, Error> {
        if let Some((was_authenticated, info)) = &self.cache_info {
            // Only return the cache if:
            // 1. we don't have an identity
            // 2. the request was authenticated
            if self.auth.is_none() || *was_authenticated {
                return Ok(info.clone());
            }

            // Try to upgrade the cache to an authenticated version (fallthrough)
        }

        let hostport = if self.auth.is_none() {
            self.http_address()
        } else {
            self.require_https_hostport().await?
        };

        select! {
            _ = sleep(DEFAULT_HTTP_TIMEOUT) => {
                Err(Error::ConnectionTimeout)
            }
            result = request::make_request_response_text::<ServerInfoEndpoint>(self.crypto_provider, self.client_info()?, self.auth.as_ref(), &hostport, ServerInfoRequest {}) => {
                let response = result?;
                self.cache_info = Some((self.auth.is_some(), response.clone()));

                Ok(response)
            }
        }
    }

    #[instrument(level = Level::DEBUG, skip_all)]
    pub async fn app_list(&mut self) -> Result<Vec<App>, Error> {
        if let Some(apps) = &self.cache_apps {
            return Ok(apps.clone());
        }

        let hostport = self.require_https_hostport().await?;

        select! {
            _ = sleep(DEFAULT_HTTP_TIMEOUT) => {
                Err(Error::ConnectionTimeout)
            }
            result = request::make_request_response_text::<AppListEndpoint>(self.crypto_provider, self.client_info()?, self.auth.as_ref(), &hostport, AppListRequest {}) => {
                let response = result?;
                self.cache_apps = Some(response.apps.clone());

                Ok(response.apps)
            }
        }
    }

    pub async fn request_app_image(&mut self, app_id: AppId) -> Result<Bytes, Error> {
        let hostport = self.require_https_hostport().await?;

        select! {
            _ = sleep(DEFAULT_HTTP_TIMEOUT) => {
                Err(Error::ConnectionTimeout)
            }
            result = request::make_request_response_bytes::<AppBoxArtEndpoint>(self.crypto_provider, self.client_info()?, self.auth.as_ref(), &hostport, AppBoxArtRequest {
                app_id,
                asset_type: 2,
                asset_idx: 0,
            }) => {
                let bytes = result?;

                Ok(bytes)
            }
        }
    }

    pub async fn start_stream(
        &mut self,
        settings: MoonlightStreamSettings,
        video_capabilities: VideoCapabilities,
        app_id: AppId,
    ) -> Result<MoonlightStream, Error> {
        self.clear_cache();
        let info = self.server_info().await?;

        let mut key = [0; _];
        self.crypto_provider
            .random_provider
            .random_bytes(&mut key)?;
        let key = AesKey(key);

        let mut iv = [0; _];
        self.crypto_provider.random_provider.random_bytes(&mut iv)?;
        let iv = AesIv(u32::from_le_bytes(iv));

        let request = ClientStreamRequest {
            app_id,
            mode_width: settings.width,
            mode_height: settings.height,
            mode_fps: settings.fps,
            sops: settings.sops,
            hdr: settings.hdr,
            surround_audio_info: settings.audio_config,
            local_audio_play_mode: settings.local_audio_play_mode,
            gamepads_attached_mask: settings.gamepads_attached.bits() as i32,
            gamepads_persist_after_disconnect: settings.gamepads_persist_after_disconnect,
            ri_key: key,
            ri_key_id: iv,
            core_version: None,
            additional_query_parameters: MoonlightStreamSetup::launch_query_parameters()
                .to_string(),
        };

        let hostport = self.require_https_hostport().await?;

        let rtsp_session_url = if info.current_game == 0 {
            select! {
                _ = sleep(DEFAULT_HTTP_TIMEOUT) => {
                    return Err(Error::ConnectionTimeout);
                }
                result = request::make_request_response_text::<LaunchEndpoint>(self.crypto_provider, self.client_info()?, self.auth.as_ref(), &hostport, request) => {
                    let response = result?;

                    response.rtsp_session_url
                }
            }
        } else {
            select! {
                _ = sleep(DEFAULT_HTTP_TIMEOUT) => {
                    return Err(Error::ConnectionTimeout);
                }
                result = request::make_request_response_text::<ResumeEndpoint>(self.crypto_provider, self.client_info()?, self.auth.as_ref(), &hostport, request) => {
                    let response = result?;

                    response.rtsp_session_url
                }
            }
        };

        let foundation_enable_mic = settings.enable_mic && info.app_version.is_foundation();

        let config = MoonlightStreamConfig {
            address: self.address.clone(),
            version: info.app_version,
            gfe_version: Some(info.gfe_version),
            server_codec_mode_support: info.server_codec_mode_support,
            rtsp_session_url,
            encryption: SunshineEncryption {
                aes_key: key,
                aes_iv: iv,
            },
            apollo_permissions: info.apollo_permissions,
            foundation_enable_mic,
        };

        let stream =
            MoonlightStream::connect(config, settings, self.crypto_provider, video_capabilities)
                .await?;

        Ok(stream)
    }

    #[instrument(level = Level::DEBUG, skip_all)]
    pub async fn cancel(&mut self) -> Result<bool, Error> {
        let hostport = self.require_https_hostport().await?;

        select! {
            _ = sleep(DEFAULT_HTTP_TIMEOUT) => {
                Err(Error::ConnectionTimeout)
            }
            result = request::make_request_response_text::<CancelEndpoint>(self.crypto_provider, self.client_info()?, self.auth.as_ref(), &hostport, CancelRequest {}) => {
                let response = result?;

                Ok(response.cancelled)
            }
        }
    }
}
