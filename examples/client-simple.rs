#![allow(clippy::unwrap_used)]

use tokio::fs;

use clap::Parser;
use moonlight_common::tokio::MoonlightClient;
use moonlight_common_rustcrypto::CRYPTO_PROVIDER;
use moonlight_common_types::http::pair::PairPin;
use tracing::info;

use crate::common::{Args, EXAMPLE_DATA_DIR, save_identity_async, try_load_identity_async};

mod common;

#[tokio::main]
async fn main() {
    common::init();

    let Args {
        address,
        port,
        unique_id,
    } = Args::parse();

    #[allow(deprecated)]
    moonlight_common_rustcrypto::rustls::ring::install_default();

    // Create a new client
    let mut client =
        MoonlightClient::new(address.to_string(), port, Some(unique_id), &CRYPTO_PROVIDER).unwrap();

    // -- Pair to a host
    // Try to get existing identity
    match try_load_identity_async(&address.to_string()).await {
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
                .await
                .unwrap();

            let (_, _, server_identifier) = client.identity().unwrap();

            // Save identity and server identifier
            save_identity_async(
                &address.to_string(),
                &client_certificate,
                &client_private_key,
                &server_identifier,
            )
            .await;

            info!("Successfully paired to host");
        }
    };

    // -- Save all app images to the client directory by app name

    // Create folder for the app images
    fs::create_dir_all(format!("{EXAMPLE_DATA_DIR}/apps/"))
        .await
        .unwrap();

    // Get all apps the host has
    let apps = client.app_list().await.unwrap();

    // Iterate through those apps
    for app in apps {
        // Request the app image from the host (you should cache them somehow)
        let app_image_bytes = client.request_app_image(app.id).await.unwrap();

        // Write the image to a file
        fs::write(
            format!("{EXAMPLE_DATA_DIR}/apps/{}.png", app.title),
            app_image_bytes,
        )
        .await
        .unwrap();
    }
}
