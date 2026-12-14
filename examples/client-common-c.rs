#![allow(clippy::unwrap_used)]

use std::{thread::sleep, time::Duration};

use clap::Parser;
use moonlight_common_c::{
    client::MoonlightClient,
    stream::{
        MoonlightInstance,
        bindings::{ConnectionStatus, Stage},
        connection::ConnectionListenerC,
    },
};
use moonlight_common_openssl::CRYPTO_PROVIDER;
use moonlight_common_types::{
    audio::AudioConfig,
    connection::{ConnectionListener, EncryptionFlags, MoonlightStreamSettings, StreamingConfig},
    control::{ActiveGamepads, MotionType},
    http::pair::PairPin,
    video::{ColorRange, ColorSpace, SunshineHdrMetadata, VideoFormats},
};
use tracing::info;

use crate::common::{
    Args, gstreamer_audio::GStreamerAudioDecoder, gstreamer_video::GStreamerVideoDecoder,
    save_identity, try_load_identity,
};

mod common;

fn main() {
    common::init();

    let Args {
        address,
        port,
        unique_id,
    } = Args::parse();

    // Create a new client
    let mut client = MoonlightClient::new(
        address.to_string(),
        port,
        Some(unique_id),
        &moonlight_common_openssl::CRYPTO_PROVIDER,
    )
    .unwrap();

    // -- Load identity
    // Try to get existing identity
    match try_load_identity(&address.to_string()) {
        Some((client_identifier, client_secret, server_identifier)) => {
            info!("Using existing identity");

            // Set already existing identity identity
            client
                .set_identity(client_identifier, client_secret, server_identifier)
                .unwrap();
        }
        None => {
            // Pair using new identity
            info!("Initializing pairing");

            // Generate new identity
            let (client_certificate, client_private_key) = CRYPTO_PROVIDER
                .certificate_provider
                .generate_new_client_certificate()
                .unwrap();

            // Pair to sunshine server and print a message
            // This device name doesn't get used (i think), the default is "roth"
            let device_name = "roth".to_string();

            // Generate new pin
            let pin = PairPin::new(0, 1, 2, 3).unwrap();

            info!("Enter the pin {pin} for the host \"{address}\" to pair.");

            client
                .pair(
                    client_certificate.clone(),
                    client_private_key.clone(),
                    device_name,
                    pin,
                )
                .unwrap();

            let (_, _, server_identifier) = client.identity().unwrap();

            // Save identity and server identifier
            save_identity(
                &address.to_string(),
                &client_certificate,
                &client_private_key,
                &server_identifier,
            );

            info!("Successfully paired to host");
        }
    };

    // -- Start a stream

    // Get all apps
    let apps = client.app_list().unwrap();

    // Use the first app
    let app = &apps[0];

    // Get the moonlight common c library instance
    let instance = MoonlightInstance::global().unwrap();

    // Set settings for the stream
    let mut settings = MoonlightStreamSettings {
        width: 1920,
        height: 1080,
        fps: 60,
        fps_x100: 60 * 100,
        bitrate: 2000,
        packet_size: 1024,
        encryption_flags: EncryptionFlags::all(),
        streaming_remotely: StreamingConfig::Auto,
        sops: true,
        hdr: false,
        supported_video_formats: VideoFormats::H264,
        color_space: ColorSpace::Rec709,
        color_range: ColorRange::Limited,
        local_audio_play_mode: false,
        audio_config: AudioConfig::STEREO,
        gamepads_attached: ActiveGamepads::empty(),
        gamepads_persist_after_disconnect: false,
        enable_mic: false,
    };

    // Adjust the settings for the host, required because older hosts might not support some settings
    // This can fail if the host doesn't support some configuration detail
    let info = client.server_info().unwrap();
    settings
        .adjust_for_server(
            info.app_version,
            &info.gfe_version,
            info.server_codec_mode_support,
        )
        .unwrap();

    // -- Initialize Decoders
    gstreamer::init().unwrap();
    let audio_decoder = GStreamerAudioDecoder::new().unwrap();
    let video_decoder = GStreamerVideoDecoder::new().unwrap();

    // Start a stream
    let stream = client
        .start_stream(
            &instance,
            settings,
            app.id,
            DebugListener,
            DebugListener,
            video_decoder,
            audio_decoder,
        )
        .unwrap();

    // Move the cursor from the left side to the right side of the screen
    for i in 0..100 {
        // You should prefer to use send_mouse_move over send_mouse_position because it fails in multi monitor setups
        // See https://github.com/MrCreativ3001/moonlight-web-stream/issues/80
        // However this is just a simple example so we don't care
        stream.send_mouse_position(i, 50, 100, 100).unwrap();

        sleep(Duration::from_secs(5) / 100);
    }

    // Wait some time to stop the stream
    sleep(Duration::from_secs(20));

    // Stop the stream: this will block
    // Dropping the [MoonlightStream] will also stop the stream
    stream.stop();
}

struct DebugListener;

impl ConnectionListener for DebugListener {
    fn set_hdr_mode(&mut self, enabled: bool, sunshine: Option<SunshineHdrMetadata>) {
        info!(enabled, ?sunshine, "set hdr mode");
    }

    fn controller_rumble(
        &mut self,
        controller_number: u16,
        low_frequency_motor: u16,
        high_frequency_motor: u16,
    ) {
        info!(
            controller_number,
            low_frequency_motor, high_frequency_motor, "controller rumble"
        );
    }

    fn controller_rumble_triggers(
        &mut self,
        controller_number: u16,
        left_trigger_motor: u16,
        right_trigger_motor: u16,
    ) {
        info!(
            controller_number,
            left_trigger_motor, right_trigger_motor, "controller set rumble triggers"
        );
    }

    fn controller_set_motion_event_state(
        &mut self,
        controller_number: u16,
        motion_type: MotionType,
        report_rate_hz: u16,
    ) {
        info!(controller_number, ?motion_type, report_rate_hz, "");
    }

    fn controller_set_adaptive_triggers(
        &mut self,
        controller_number: u16,
        event_flags: u8,
        type_left: u8,
        type_right: u8,
        left: &mut u8,
        right: &mut u8,
    ) {
        info!(
            controller_number,
            event_flags, type_left, type_right, left, right, "controller set adaptive triggers"
        );
    }

    /// This callback is invoked to set a controller's RGB LED (if present).
    fn controller_set_led(&mut self, controller_number: u16, r: u8, g: u8, b: u8) {
        info!(controller_number, r, g, b, "set controller led");
    }

    fn connection_terminated(&mut self, error_code: i32) {
        info!(error_code, "connection terminated");
    }
}

impl ConnectionListenerC for DebugListener {
    fn connection_started(&mut self) {
        info!("connection started");
    }
    fn stage_starting(&mut self, stage: Stage) {
        info!(?stage, "started stage");
    }
    fn stage_complete(&mut self, stage: Stage) {
        info!(?stage, "completed stage");
    }
    fn stage_failed(&mut self, stage: Stage, error_code: i32) {
        info!(?stage, %error_code, "failed stage");
    }

    fn connection_status_update(&mut self, status: ConnectionStatus) {
        info!("connection status update {status:?}");
    }

    fn log_message(&mut self, message: &str) {
        info!("{message}");
    }
}
