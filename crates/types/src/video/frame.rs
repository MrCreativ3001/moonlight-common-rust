use std::time::Duration;

use crate::video::{
    self, BufferType, ColorSpace, FrameIndex, ServerFrameType, VideoFormat, VideoFormats,
    VideoFrameBuffer,
    nal::{ParsedNalus, parse_nalus},
};
use bytes::Bytes;
use smallvec::{SmallVec, smallvec};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct VideoFrameMetadata {
    /// The index of the frame
    pub frame_index: FrameIndex,
    /// Type of this frame.
    ///
    /// This is received from the server and mostly used for Reference Frame Invalidation.
    ///
    /// Prefer [VideoFrame::parsed_frame_type] over this.
    pub frame_type: ServerFrameType,
    /// The timestamp that the server sent.
    /// 90kHz clock time representation.
    ///
    /// References:
    /// - Moonlight common c: <https://github.com/moonlight-stream/moonlight-common-c/blob/62687809b1f7410c3db4be2527503a54ae408d70/src/RtpVideoQueue.c#L157>
    pub timestamp: Duration,
    /// The processing latency of the host
    ///
    /// References:
    /// - <https://github.com/moonlight-stream/moonlight-common-c/blob/7b026e77be62175104640e7e722b758df6d3d0d7/src/Limelight.h#L151-L155>
    pub host_processing_latency: Option<Duration>,
    /// The video format.
    pub format: VideoFormat,
    /// Provides the colorspace of this frame (see COLORSPACE_* defines above)
    ///
    /// Note: This is not currently parsed from the actual bitstream, so if your
    /// client has access to a bitstream parser, prefer that over this field.
    pub color_space: ColorSpace,
}

#[derive(Debug, PartialEq, Clone, Copy)]
pub struct VideoFrameTimings {
    /// Receive time of first buffer. This value uses an implementation-defined epoch,
    /// but the same epoch as enqueueTimeMs and LiGetMillis().
    pub receive_time: Duration,
    /// Time the frame was fully assembled and queued for the video decoder to process.
    /// This is also approximately the same time as the final packet was received, so
    /// enqueueTimeMs - receiveTimeMs is the time taken to receive the frame. At the
    /// time the decode unit is passed to submitDecodeUnit(), the total queue delay
    /// can be calculated by LiGetMillis() - enqueueTimeMs.
    pub enqueue_time: Duration,
}

#[derive(Debug, PartialEq)]
pub struct VideoFrame<Buf = Bytes> {
    /// Metadata of a video frame.
    pub metadata: VideoFrameMetadata,
    /// Parsed type of this frame.
    ///
    /// The difference to [VideoFrameMetadata::frame_type] is that this is directly parsed from the bitstream for some codecs.
    /// - For H264 and H265 this will be parsed using the nalus from the bitstream.
    /// - For other codecs (Av1) this will be the value from the server
    pub parsed_frame_type: video::FrameType,
    /// Timing information about this frame.
    pub timings: VideoFrameTimings,
    /// The buffers this frame consists of.
    ///
    /// Different codecs split buffers differently:
    /// - H264: each buffer starts with an annex b start code followed by a h264 nalu.
    /// - H265: each buffer starts with an annex b start code followed by a h265 nalu.
    /// - Av1: no specific point where they're being split
    pub buffers: SmallVec<[VideoFrameBuffer<Buf>; 4]>,
}

impl VideoFrame {
    pub fn parse_bytes(
        metadata: VideoFrameMetadata,
        timings: VideoFrameTimings,
        buffer: Bytes,
    ) -> Option<Self> {
        // TODO: optimize this implementation to take advantage of bytes refcounting

        let frame = VideoFrame::parse_slice(metadata, timings, &buffer)?;
        let owned = VideoFrame::<&[u8]>::to_bytes(&frame);

        Some(owned)
    }
}

impl<'a> VideoFrame<&'a [u8]> {
    pub fn parse_slice(
        metadata: VideoFrameMetadata,
        timings: VideoFrameTimings,
        buffer: &'a [u8],
    ) -> Option<Self> {
        Some(parse_frame(metadata, timings, buffer))
    }
}

impl<Buf> VideoFrame<Buf> {
    pub fn as_slice(&self) -> VideoFrame<&'_ [u8]>
    where
        Buf: AsRef<[u8]>,
    {
        VideoFrame {
            metadata: self.metadata,
            parsed_frame_type: self.parsed_frame_type,
            timings: self.timings,
            buffers: self.buffers.iter().map(|x| x.as_ref()).collect(),
        }
    }

    pub fn to_bytes(&self) -> VideoFrame<Bytes>
    where
        Buf: AsRef<[u8]>,
    {
        VideoFrame {
            metadata: self.metadata,
            parsed_frame_type: self.parsed_frame_type,
            timings: self.timings,
            buffers: self.buffers.iter().map(|x| x.to_bytes()).collect(),
        }
    }
}

pub(super) fn parse_frame(
    metadata: VideoFrameMetadata,
    timings: VideoFrameTimings,
    frame_data: &[u8],
) -> VideoFrame<&[u8]> {
    if metadata
        .format
        .contained_in(VideoFormats::MASK_H264 | VideoFormats::MASK_H265)
    {
        // -- H264 and H265
        let ParsedNalus {
            parsed_frame_type,
            buffers,
        } = parse_nalus(frame_data, metadata.format);

        VideoFrame {
            parsed_frame_type,
            metadata,
            timings,
            buffers,
        }
    } else {
        // -- Av1
        VideoFrame {
            parsed_frame_type: match metadata.frame_type {
                ServerFrameType::Idr => video::FrameType::Idr,
                _ => video::FrameType::PFrame,
            },
            metadata,
            timings,
            buffers: smallvec![VideoFrameBuffer {
                buffer_type: BufferType::PicData,
                data: frame_data,
            }],
        }
    }
}
