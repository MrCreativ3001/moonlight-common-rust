mod client;
mod stream;

pub use client::MoonlightClient;
pub use stream::{MoonlightStream, MoonlightStreamEvent};

pub mod magic_packet;
