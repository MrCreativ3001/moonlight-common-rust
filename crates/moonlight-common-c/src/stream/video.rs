use std::{
    ffi::c_void,
    os::raw::c_int,
    slice,
    sync::{
        Mutex,
        atomic::{AtomicI32, Ordering},
    },
    time::Duration,
};

use moonlight_common_sys::limelight::{_DECODER_RENDERER_CALLBACKS, PDECODE_UNIT};
use moonlight_common_types::video::{
    BufferType, ColorSpace, FrameIndex, FrameType, ServerFrameType, VideoDecoder, VideoFormat,
    VideoFrameBuffer, VideoSetup,
    frame::{VideoFrame, VideoFrameMetadata, VideoFrameTimings},
};
use num::FromPrimitive;
use smallvec::SmallVec;

use crate::stream::bindings::Capabilities;

static GLOBAL_VIDEO_DECODER: Mutex<Option<Box<dyn VideoDecoder + Send + 'static>>> =
    Mutex::new(None);
static VIDEO_FORMAT: AtomicI32 = AtomicI32::new(0);

fn global_decoder<R>(f: impl FnOnce(&mut dyn VideoDecoder) -> R) -> R {
    let lock = GLOBAL_VIDEO_DECODER.lock();
    let mut lock = lock.expect("global video decoder");

    let decoder = lock.as_mut().expect("global video decoder");
    f(decoder.as_mut())
}

pub(crate) fn set_global(decoder: impl VideoDecoder + Send + 'static) {
    let mut global_video_decoder = GLOBAL_VIDEO_DECODER
        .lock()
        .expect("global video decoder lock");

    *global_video_decoder = Some(Box::new(decoder));
}
pub(crate) fn clear_global() {
    let mut decoder = GLOBAL_VIDEO_DECODER.lock().expect("global video decoder");

    *decoder = None;
}

#[allow(non_snake_case)]
unsafe extern "C" fn setup(
    videoFormat: c_int,
    width: c_int,
    height: c_int,
    redrawRate: c_int,
    _context: *mut c_void,
    _drFlags: c_int,
) -> c_int {
    global_decoder(|decoder| {
        let setup = VideoSetup {
            format: VideoFormat::from_i32(videoFormat).expect("invalid video format"),
            width: width as u32,
            height: height as u32,
            redraw_rate: redrawRate as u32,
        };
        VIDEO_FORMAT.store(videoFormat, Ordering::Release);

        decoder.setup(setup)
    })
}
unsafe extern "C" fn start() {
    global_decoder(|decoder| {
        decoder.start();
    })
}

unsafe extern "C" fn submit_decode_unit(decode_unit: PDECODE_UNIT) -> c_int {
    let frame = unsafe { convert_decode_unit(decode_unit) };

    global_decoder(|decoder| decoder.submit_frame(frame) as i32)
}
/// Converts the cpp decode unit into the rust one
unsafe fn convert_decode_unit<'a>(decode_unit: PDECODE_UNIT) -> VideoFrame<&'a [u8]> {
    let raw = unsafe { *decode_unit };

    let mut buffers = SmallVec::new();

    let mut next_element_ptr = raw.bufferList;
    while !next_element_ptr.is_null() {
        unsafe {
            let element_raw = *next_element_ptr;

            let new_element =
                slice::from_raw_parts(element_raw.data as *const u8, element_raw.length as usize);
            buffers.push(VideoFrameBuffer {
                buffer_type: BufferType::from_i32(element_raw.bufferType)
                    .expect("valid buffer type"),
                data: new_element,
            });

            next_element_ptr = element_raw.next;
        }
    }

    VideoFrame {
        metadata: VideoFrameMetadata {
            frame_index: FrameIndex(raw.frameNumber as u32),
            frame_type: ServerFrameType::Other(0),
            timestamp: Duration::from_nanos((raw.presentationTimeUs * 1_000_000_000) / 90_000),
            host_processing_latency: if raw.frameHostProcessingLatency == 0 {
                None
            } else {
                Some(Duration::from_millis(
                    (raw.frameHostProcessingLatency / 10) as u64,
                ))
            },
            format: VideoFormat::from_i32(VIDEO_FORMAT.load(Ordering::Acquire))
                .expect("unknown VideoFormat was selected"),
            color_space: ColorSpace::from_u8(raw.colorspace).expect("valid Colorspace"),
        },
        timings: VideoFrameTimings {
            enqueue_time: Duration::from_micros(raw.enqueueTimeUs),
            receive_time: Duration::from_micros(raw.receiveTimeUs),
        },
        parsed_frame_type: FrameType::from_i32(raw.frameType).expect("valid frame type"),
        buffers,
    }
}

unsafe extern "C" fn stop() {
    global_decoder(|decoder| {
        decoder.stop();
    })
}

unsafe extern "C" fn cleanup() {
    clear_global();
}

pub(crate) unsafe fn raw_callbacks() -> _DECODER_RENDERER_CALLBACKS {
    let video_capabilities = global_decoder(|decoder| decoder.capabilities());

    let mut capabilities = Capabilities::empty();
    if video_capabilities.pull_renderer {
        capabilities |= Capabilities::PULL_RENDERER;
    }
    if video_capabilities.reference_frame_invalidation_h264 {
        capabilities |= Capabilities::REFERENCE_FRAME_INVALIDATION_AVC;
    }
    if video_capabilities.reference_frame_invalidation_h265 {
        capabilities |= Capabilities::REFERENCE_FRAME_INVALIDATION_HEVC;
    }
    if video_capabilities.reference_frame_invalidation_av1 {
        capabilities |= Capabilities::REFERENCE_FRAME_INVALIDATION_AV1;
    }

    _DECODER_RENDERER_CALLBACKS {
        setup: Some(setup),
        start: Some(start),
        stop: Some(stop),
        cleanup: Some(cleanup),
        submitDecodeUnit: if capabilities.contains(Capabilities::PULL_RENDERER) {
            None
        } else {
            Some(submit_decode_unit)
        },
        capabilities: capabilities.bits() as i32,
    }
}
