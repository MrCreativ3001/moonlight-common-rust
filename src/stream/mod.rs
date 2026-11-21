use ::std::{
    fmt::{self, Debug, Formatter},
    ops::Deref,
};

use bitflags::bitflags;
use num_derive::FromPrimitive;

use crate::{
    ServerVersion,
    error::Error,
    http::{pair::PairingCryptoBackend, server_info::ApolloPermissions},
    stream::{
        audio::AudioConfig,
        bindings::{
            ENCFLG_ALL, ENCFLG_AUDIO, ENCFLG_NONE, ENCFLG_VIDEO, LI_FF_CONTROLLER_TOUCH_EVENTS,
            LI_FF_PEN_TOUCH_EVENTS, STREAM_CFG_AUTO, STREAM_CFG_LOCAL, STREAM_CFG_REMOTE,
        },
        control::ActiveGamepads,
        video::{ColorRange, ColorSpace, ServerCodecModeSupport, VideoFormats},
    },
};

#[cfg(feature = "stream-c")]
pub mod c;

#[cfg(feature = "stream-proto")]
pub mod proto;

#[cfg(feature = "std")]
pub mod std;

#[cfg(feature = "tokio")]
pub mod tokio;

#[cfg(any(feature = "std", feature = "tokio"))]
mod sockets;

// Common implementation details

pub mod audio;
pub mod connection;
pub mod control;
pub mod debug;
pub mod video;

#[allow(unused)]
mod bindings;
