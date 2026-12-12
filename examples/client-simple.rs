#![allow(clippy::unwrap_used)]

use std::fs;

use clap::Parser;
use moonlight_common_rustcrypto::CRYPTO_PROVIDER;
use moonlight_common_std::MoonlightClient;
use moonlight_common_types::http::pair::PairPin;
use tracing::info;

use crate::common::{Args, EXAMPLE_DATA_DIR, save_identity, try_load_identity};

mod common;

fn main() {
    common::init();

    let Args {
        address,
        port,
        unique_id,
    } = Args::parse();

    moonlight_common_rustcrypto::rustls::ring::install_default();

    // Create a new client that'll use the [StdClient] in the background to make requests
    let mut client =
        MoonlightClient::new(address.to_string(), port, Some(unique_id), &CRYPTO_PROVIDER).unwrap();

    // -- Pair to a host

    // Try to get existing identity
    match try_load_identity(&address.to_string()) {
        Some((client_identifier, client_secret, server_identifier)) => {
            // Set already existing identity
            client
                .set_identity(client_identifier, client_secret, server_identifier)
                .unwrap();
        }
        None => {
            // Generate new identity
            let (client_certificate, client_private_key) = CRYPTO_PROVIDER
                .certificate_provider
                .generate_new_client_certificate()
                .unwrap();

            // Pair to sunshine server and print a message
            let device_name = "roth".to_string();
            let pin = PairPin::new(1, 2, 3, 4).unwrap();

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
        }
    };

    // -- Save all app images to the client directory by app name

    // Create folder for the app images
    fs::create_dir_all(format!("{EXAMPLE_DATA_DIR}/apps/")).unwrap();

    // Get all apps the host has
    let apps = client.app_list().unwrap();

    // Iterate through those apps
    for app in apps {
        // Request the app image from the host (you should cache them somehow)
        let app_image_bytes = client.request_app_image(app.id).unwrap();

        // Write the image to a file
        fs::write(
            format!("{EXAMPLE_DATA_DIR}/apps/{}.png", app.title),
            app_image_bytes,
        )
        .unwrap();
    }
}
