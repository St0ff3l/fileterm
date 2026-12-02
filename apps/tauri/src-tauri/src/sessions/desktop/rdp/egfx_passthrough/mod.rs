use std::{
    collections::BTreeMap,
    sync::{
        atomic::{AtomicU16, Ordering},
        Arc,
    },
};

use ironrdp_core::{impl_as_any, Decode as _, ReadCursor};
use ironrdp_dvc::{DvcClientProcessor, DvcMessage, DvcProcessor};
use ironrdp_egfx::{
    pdu::{
        Avc420BitmapStream, Avc444BitmapStream, CapabilitiesV103Flags, CapabilitiesV104Flags,
        CapabilitiesV107Flags, CapabilitiesV81Flags, CapabilitiesV8Flags, CapabilitySet, Codec1Type,
        Encoding, FrameAcknowledgePdu, GfxPdu, QueueDepth, WireToSurface1Pdu,
    },
    CHANNEL_NAME,
};
use ironrdp_graphics::{
    clearcodec::ClearCodecDecoder,
    progressive::ProgressiveDecoder,
    rdp6::BitmapStreamDecoder,
    rfx::{MessageDecoder as RfxMessageDecoder, TileDecoder as RfxTileDecoder},
    zgfx,
};
use ironrdp_pdu::{decode_cursor, pdu_other_err, PduResult};
use tokio::sync::Notify;

use super::{
    egfx_wire::{bgra_to_rgba, crop_rgba_rect, rgb24_to_rgba, AvcBlitRect, EgfxOpBuffer},
    handshake::{
        codec_bit, CODEC_AVC420, CODEC_AVC444, CODEC_AVC444V2, CODEC_CLEARCODEC, CODEC_PLANAR,
        CODEC_PROGRESSIVE, CODEC_REMOTEFX, CODEC_UNCOMPRESSED,
    },
};
use crate::sessions::desktop::{lock_gpu_queue, SharedGpuQueue};

mod fallback;

const MAX_DECOMPRESSED_BUFFER_CAPACITY: usize = 512 * 1024;
const MAX_OUTPUT_WIDTH: u32 = 8192;
const MAX_OUTPUT_HEIGHT: u32 = 4320;

#[derive(Default)]
pub(super) struct EgfxStats {
    pub frames: u32,
    pub avc420: u32,
    pub avc444_luma: u32,
    pub avc444_aux: u32,
    pub other: u32,
    pub h264_bytes: u64,
    pub backpressure: u32,
}

/// EGFX virtual channel processor that forwards compressed H.264 streams and GPU
/// compositor commands directly to the renderer's WebCodecs + WebGL2 pipeline.
pub(super) struct EgfxPassthroughClient {
    gpu_queue: SharedGpuQueue,
    frame_ready: Arc<Notify>,
    seen_codecs: Arc<AtomicU16>,
    decompressor: zgfx::Decompressor,
    decompressed_buffer: Vec<u8>,
    clearcodec_decoder: Option<ClearCodecDecoder>,
    planar_decoder: BitmapStreamDecoder,
    progressive_decoder: ProgressiveDecoder,
    rfx_decoder: RfxMessageDecoder,
    rfx_tiles: RfxTileDecoder,
    surfaces: BTreeMap<u16, (u16, u16)>,
    output_size: (u16, u16),
    pending_output_reset: Option<(u16, u16)>,
    active: bool,
    negotiated_caps: Option<CapabilitySet>,
    total_frames_decoded: u32,
    dropped_updates: u64,
    frame_committed: bool,
    acks_suspended: bool,
    must_send_ack: bool,
    stats: EgfxStats,
    ops: EgfxOpBuffer,
}

impl EgfxPassthroughClient {
    pub(super) fn new(
        gpu_queue: SharedGpuQueue,
        frame_ready: Arc<Notify>,
        seen_codecs: Arc<AtomicU16>,
    ) -> Self {
        Self {
            gpu_queue,
            frame_ready,
            seen_codecs,
            decompressor: zgfx::Decompressor::new(),
            decompressed_buffer: Vec::new(),
            clearcodec_decoder: None,
            planar_decoder: BitmapStreamDecoder::default(),
            progressive_decoder: ProgressiveDecoder::new(),
            rfx_decoder: RfxMessageDecoder::new(),
            rfx_tiles: RfxTileDecoder::new(),
            surfaces: BTreeMap::new(),
            output_size: (0, 0),
            pending_output_reset: None,
            active: false,
            negotiated_caps: None,
            total_frames_decoded: 0,
            dropped_updates: 0,
            frame_committed: false,
            acks_suspended: false,
            must_send_ack: false,
            stats: EgfxStats::default(),
            ops: EgfxOpBuffer::default(),
        }
    }

    pub(super) fn is_active(&self) -> bool {
        self.active
    }

    pub(super) fn negotiated_capabilities(&self) -> Option<&CapabilitySet> {
        self.negotiated_caps.as_ref()
    }

    pub(super) fn take_output_reset(&mut self) -> Option<(u16, u16)> {
        self.pending_output_reset.take()
    }

    pub(super) fn take_frame_committed(&mut self) -> bool {
        std::mem::take(&mut self.frame_committed)
    }

    pub(super) fn take_must_send_ack(&mut self) -> bool {
        std::mem::take(&mut self.must_send_ack)
    }

    pub(super) fn take_stats(&mut self) -> EgfxStats {
        std::mem::take(&mut self.stats)
    }

    pub(super) fn dropped_updates(&self) -> u64 {
        self.dropped_updates
    }

    fn record_codec(&self, code: u8) {
        self.seen_codecs.fetch_or(codec_bit(code), Ordering::Relaxed);
    }

    fn handle_pdu(&mut self, pdu: GfxPdu) -> PduResult<Vec<DvcMessage>> {
        match pdu {
            GfxPdu::CapabilitiesConfirm(confirm) => {
                self.negotiated_caps = confirm.0.parsed().ok().flatten();
                self.active = true;
                Ok(Vec::new())
            }
            GfxPdu::ResetGraphics(reset) => {
                let (Ok(w), Ok(h)) = (u16::try_from(reset.width), u16::try_from(reset.height))
                else {
                    return Err(pdu_other_err!("reset graphics dimensions overflow u16"));
                };
                if w == 0
                    || h == 0
                    || reset.width > MAX_OUTPUT_WIDTH
                    || reset.height > MAX_OUTPUT_HEIGHT
                {
                    return Err(pdu_other_err!("reset graphics dimensions exceed limits"));
                }
                self.surfaces.clear();
                self.current_reset(w, h);
                Ok(Vec::new())
            }
            GfxPdu::CreateSurface(create) => {
                if create.width > 0 && create.height > 0 {
                    self.surfaces
                        .insert(create.surface_id, (create.width, create.height));
                    self.ops
                        .push_create_surface(create.surface_id, create.width, create.height);
                }
                Ok(Vec::new())
            }
            GfxPdu::DeleteSurface(delete) => {
                self.surfaces.remove(&delete.surface_id);
                self.progressive_decoder.delete_surface(delete.surface_id);
                self.ops.push_delete_surface(delete.surface_id);
                Ok(Vec::new())
            }
            GfxPdu::MapSurfaceToOutput(map) => {
                self.ops.push_map_surface(
                    map.surface_id,
                    map.output_origin_x,
                    map.output_origin_y,
                    0,
                    0,
                );
                Ok(Vec::new())
            }
            GfxPdu::MapSurfaceToScaledOutput(map) => {
                self.ops.push_map_surface(
                    map.surface_id,
                    map.output_origin_x,
                    map.output_origin_y,
                    map.target_width,
                    map.target_height,
                );
                Ok(Vec::new())
            }
            GfxPdu::StartFrame(_) => {
                self.progressive_decoder.begin_frame();
                Ok(Vec::new())
            }
            GfxPdu::WireToSurface1(wire) => {
                if let Err(_err) = self.handle_wire_to_surface1(wire) {
                    self.dropped_updates = self.dropped_updates.saturating_add(1);
                }
                Ok(Vec::new())
            }
            GfxPdu::WireToSurface2(progressive) => {
                self.record_codec(CODEC_PROGRESSIVE);
                if let Err(_err) = self.handle_wire_to_surface2(progressive) {
                    self.dropped_updates = self.dropped_updates.saturating_add(1);
                }
                Ok(Vec::new())
            }
            GfxPdu::SolidFill(solid) => {
                let c = solid.fill_pixel;
                self.ops
                    .push_solid_fill(solid.surface_id, [c.r, c.g, c.b, 0xFF], &solid.rectangles);
                Ok(Vec::new())
            }
            GfxPdu::SurfaceToSurface(copy) => {
                let src = &copy.source_rectangle;
                if src.right > src.left && src.bottom > src.top {
                    let points: Vec<(u16, u16)> = copy
                        .destination_points
                        .iter()
                        .map(|pt| (pt.x, pt.y))
                        .collect();
                    self.ops.push_surface_to_surface(
                        copy.source_surface_id,
                        copy.destination_surface_id,
                        (src.left, src.top, src.right - src.left, src.bottom - src.top),
                        &points,
                    );
                }
                Ok(Vec::new())
            }
            GfxPdu::SurfaceToCache(store) => {
                let src = &store.source_rectangle;
                if src.right > src.left && src.bottom > src.top {
                    self.ops.push_surface_to_cache(
                        store.surface_id,
                        store.cache_slot,
                        src.left,
                        src.top,
                        src.right - src.left,
                        src.bottom - src.top,
                    );
                }
                Ok(Vec::new())
            }
            GfxPdu::CacheToSurface(paste) => {
                let points: Vec<(u16, u16)> = paste
                    .destination_points
                    .iter()
                    .map(|pt| (pt.x, pt.y))
                    .collect();
                self.ops
                    .push_cache_to_surface(paste.surface_id, paste.cache_slot, &points);
                Ok(Vec::new())
            }
            GfxPdu::EvictCacheEntry(evict) => {
                self.ops.push_evict_cache(evict.cache_slot);
                Ok(Vec::new())
            }
            GfxPdu::DeleteEncodingContext(del) => {
                self.progressive_decoder
                    .delete_context(del.surface_id, del.codec_context_id);
                Ok(Vec::new())
            }
            GfxPdu::EndFrame(end) => self.handle_end_frame(end.frame_id),
            _ => Ok(Vec::new()),
        }
    }

    fn current_reset(&mut self, w: u16, h: u16) {
        self.output_size = (w, h);
        self.pending_output_reset = Some((w, h));
        self.current_frame_id_reset();
        self.ops.push_reset_graphics(w, h);
    }

    fn current_frame_id_reset(&mut self) {}

    fn handle_wire_to_surface1(&mut self, pdu: WireToSurface1Pdu) -> PduResult<()> {
        let &(surface_w, surface_h) = self
            .surfaces
            .get(&pdu.surface_id)
            .ok_or_else(|| pdu_other_err!("unknown surface in WireToSurface1"))?;
        let rect = &pdu.destination_rectangle;
        if rect.left > rect.right || rect.top > rect.bottom {
            return Err(pdu_other_err!("invalid destination rectangle ordering"));
        }
        let clipped_w = rect.right.min(surface_w).saturating_sub(rect.left);
        let clipped_h = rect.bottom.min(surface_h).saturating_sub(rect.top);
        if clipped_w == 0 || clipped_h == 0 {
            return Ok(());
        }

        match pdu.codec_id {
            Codec1Type::Avc420 => {
                self.record_codec(CODEC_AVC420);
                let mut cursor = ReadCursor::new(pdu.bitmap_data.as_slice());
                let stream = Avc420BitmapStream::decode(&mut cursor)
                    .map_err(|e| ironrdp_pdu::decode_err!(e))?;
                let blits = collect_avc_blits(
                    &stream,
                    rect.left,
                    rect.top,
                    clipped_w,
                    clipped_h,
                    surface_w,
                    surface_h,
                );
                if !stream.data.is_empty() {
                    self.stats.avc420 = self.stats.avc420.saturating_add(1);
                    self.stats.h264_bytes =
                        self.stats.h264_bytes.saturating_add(stream.data.len() as u64);
                    self.ops
                        .push_avc420_frame(pdu.surface_id, &blits, stream.data);
                }
            }
            Codec1Type::Avc444 | Codec1Type::Avc444v2 => {
                self.record_codec(if pdu.codec_id == Codec1Type::Avc444 {
                    CODEC_AVC444
                } else {
                    CODEC_AVC444V2
                });
                let mut cursor = ReadCursor::new(pdu.bitmap_data.as_slice());
                let stream = Avc444BitmapStream::decode(&mut cursor)
                    .map_err(|e| ironrdp_pdu::decode_err!(e))?;
                match stream.encoding {
                    Encoding::LUMA => {
                        if !stream.stream1.data.is_empty() {
                            self.stats.avc444_luma = self.stats.avc444_luma.saturating_add(1);
                            self.stats.h264_bytes = self
                                .stats
                                .h264_bytes
                                .saturating_add(stream.stream1.data.len() as u64);
                            let blits = collect_avc_blits(
                                &stream.stream1,
                                rect.left,
                                rect.top,
                                clipped_w,
                                clipped_h,
                                surface_w,
                                surface_h,
                            );
                            self.ops
                                .push_avc420_frame(pdu.surface_id, &blits, stream.stream1.data);
                        }
                    }
                    Encoding::CHROMA => {
                        if !stream.stream1.data.is_empty() {
                            self.stats.avc444_aux = self.stats.avc444_aux.saturating_add(1);
                            self.stats.h264_bytes = self
                                .stats
                                .h264_bytes
                                .saturating_add(stream.stream1.data.len() as u64);
                            self.ops
                                .push_avc420_frame(pdu.surface_id, &[], stream.stream1.data);
                        }
                    }
                    _ => {
                        if !stream.stream1.data.is_empty() {
                            self.stats.avc444_luma = self.stats.avc444_luma.saturating_add(1);
                            self.stats.h264_bytes = self
                                .stats
                                .h264_bytes
                                .saturating_add(stream.stream1.data.len() as u64);
                            let blits = collect_avc_blits(
                                &stream.stream1,
                                rect.left,
                                rect.top,
                                clipped_w,
                                clipped_h,
                                surface_w,
                                surface_h,
                            );
                            self.ops
                                .push_avc420_frame(pdu.surface_id, &blits, stream.stream1.data);
                        }
                        if let Some(stream2) = &stream.stream2 {
                            if !stream2.data.is_empty() {
                                self.stats.avc444_aux = self.stats.avc444_aux.saturating_add(1);
                                self.stats.h264_bytes =
                                    self.stats.h264_bytes.saturating_add(stream2.data.len() as u64);
                                self.ops
                                    .push_avc420_frame(pdu.surface_id, &[], stream2.data);
                            }
                        }
                    }
                }
            }
            Codec1Type::Uncompressed => {
                self.stats.other = self.stats.other.saturating_add(1);
                self.record_codec(CODEC_UNCOMPRESSED);
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                let rgba = bgra_to_rgba(&pdu.bitmap_data);
                if rgba.len() >= usize::from(w) * usize::from(h) * 4 {
                    let cropped = if w == clipped_w && h == clipped_h {
                        rgba
                    } else {
                        crop_rgba_rect(&rgba, usize::from(w), 0, 0, clipped_w.into(), clipped_h.into())
                    };
                    self.ops.push_bitmap_rgba(
                        pdu.surface_id,
                        rect.left,
                        rect.top,
                        clipped_w,
                        clipped_h,
                        &cropped,
                    );
                }
            }
            Codec1Type::ClearCodec => {
                self.stats.other = self.stats.other.saturating_add(1);
                self.record_codec(CODEC_CLEARCODEC);
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                let bgra = self
                    .clearcodec_decoder
                    .get_or_insert_with(ClearCodecDecoder::new)
                    .decode(&pdu.bitmap_data, w, h)
                    .map_err(|e| pdu_other_err!("ClearCodec decode", source: e))?;
                let rgba = bgra_to_rgba(&bgra);
                let cropped = if w == clipped_w && h == clipped_h {
                    rgba
                } else {
                    crop_rgba_rect(&rgba, usize::from(w), 0, 0, clipped_w.into(), clipped_h.into())
                };
                self.ops.push_bitmap_rgba(
                    pdu.surface_id,
                    rect.left,
                    rect.top,
                    clipped_w,
                    clipped_h,
                    &cropped,
                );
            }
            Codec1Type::Planar => {
                self.stats.other = self.stats.other.saturating_add(1);
                self.record_codec(CODEC_PLANAR);
                let w = rect.right - rect.left;
                let h = rect.bottom - rect.top;
                let mut rgb24 = Vec::new();
                self.planar_decoder
                    .decode_bitmap_stream_to_rgb24(
                        &pdu.bitmap_data,
                        &mut rgb24,
                        usize::from(w),
                        usize::from(h),
                    )
                    .map_err(|e| pdu_other_err!("Planar decode", source: e))?;
                let rgba = rgb24_to_rgba(&rgb24);
                let cropped = if w == clipped_w && h == clipped_h {
                    rgba
                } else {
                    crop_rgba_rect(&rgba, usize::from(w), 0, 0, clipped_w.into(), clipped_h.into())
                };
                self.ops.push_bitmap_rgba(
                    pdu.surface_id,
                    rect.left,
                    rect.top,
                    clipped_w,
                    clipped_h,
                    &cropped,
                );
            }
            Codec1Type::RemoteFx => {
                self.stats.other = self.stats.other.saturating_add(1);
                self.record_codec(CODEC_REMOTEFX);
                self.decode_remotefx(pdu.surface_id, rect, &pdu.bitmap_data, surface_w, surface_h)?;
            }
            Codec1Type::Alpha => {}
        }
        Ok(())
    }

    #[expect(clippy::as_conversions, reason = "Box<GfxPdu> to Box<dyn DvcEncode> coercion")]
    fn handle_end_frame(&mut self, frame_id: u32) -> PduResult<Vec<DvcMessage>> {
        self.total_frames_decoded = self.total_frames_decoded.wrapping_add(1);
        self.progressive_decoder.end_frame();
        self.ops.push_end_frame(frame_id);

        let (op_count, bytes) = self.ops.take();
        let (backpressured, queued_bytes) =
            if self.output_size.0 > 0 && self.output_size.1 > 0 && op_count > 0 {
                let mut queue = lock_gpu_queue(&self.gpu_queue);
                queue.push_frame(self.output_size.0, self.output_size.1, op_count, bytes);
                let status = (queue.is_backpressured(), queue.queued_bytes());
                drop(queue);
                self.frame_ready.notify_one();
                self.frame_committed = true;
                self.stats.frames = self.stats.frames.saturating_add(1);
                status
            } else {
                let queue = lock_gpu_queue(&self.gpu_queue);
                (queue.is_backpressured(), queue.queued_bytes())
            };

        if !backpressured {
            if !self.acks_suspended {
                self.acks_suspended = true;
                let ack = GfxPdu::FrameAcknowledge(FrameAcknowledgePdu {
                    queue_depth: QueueDepth::Suspend,
                    frame_id,
                    total_frames_decoded: self.total_frames_decoded,
                });
                return Ok(vec![Box::new(ack) as DvcMessage]);
            }
            return Ok(Vec::new());
        }

        self.stats.backpressure = self.stats.backpressure.saturating_add(1);
        let queue_depth = if self.acks_suspended {
            self.acks_suspended = false;
            self.must_send_ack = true;
            QueueDepth::AvailableBytes(u32::try_from(queued_bytes.max(1)).unwrap_or(u32::MAX - 1))
        } else {
            QueueDepth::Unavailable
        };
        let ack = GfxPdu::FrameAcknowledge(FrameAcknowledgePdu {
            queue_depth,
            frame_id,
            total_frames_decoded: self.total_frames_decoded,
        });
        Ok(vec![Box::new(ack) as DvcMessage])
    }
}

fn collect_avc_blits(
    stream: &Avc420BitmapStream<'_>,
    dest_left: u16,
    dest_top: u16,
    clipped_w: u16,
    clipped_h: u16,
    surface_w: u16,
    surface_h: u16,
) -> Vec<AvcBlitRect> {
    if stream.rectangles.is_empty() {
        return vec![AvcBlitRect {
            src_x: 0,
            src_y: 0,
            dst_x: dest_left,
            dst_y: dest_top,
            w: clipped_w,
            h: clipped_h,
        }];
    }
    stream
        .rectangles
        .iter()
        .filter_map(|region| {
            let right = region.right.min(surface_w);
            let bottom = region.bottom.min(surface_h);
            (region.left < right && region.top < bottom).then_some(AvcBlitRect {
                src_x: region.left,
                src_y: region.top,
                dst_x: region.left,
                dst_y: region.top,
                w: right - region.left,
                h: bottom - region.top,
            })
        })
        .collect()
}

impl_as_any!(EgfxPassthroughClient);

impl DvcProcessor for EgfxPassthroughClient {
    fn channel_name(&self) -> &str {
        CHANNEL_NAME
    }

    #[expect(clippy::as_conversions, reason = "Box<GfxPdu> to Box<dyn DvcEncode> coercion")]
    fn start(&mut self, _channel_id: u32) -> PduResult<Vec<DvcMessage>> {
        let caps = vec![
            CapabilitySet::V10_7 {
                flags: CapabilitiesV107Flags::AVC_THIN_CLIENT,
            },
            CapabilitySet::V10_6 {
                flags: CapabilitiesV104Flags::AVC_THIN_CLIENT,
            },
            CapabilitySet::V10_5 {
                flags: CapabilitiesV104Flags::AVC_THIN_CLIENT,
            },
            CapabilitySet::V10_4 {
                flags: CapabilitiesV104Flags::AVC_THIN_CLIENT,
            },
            CapabilitySet::V10_3 {
                flags: CapabilitiesV103Flags::AVC_THIN_CLIENT,
            },
            CapabilitySet::V8_1 {
                flags: CapabilitiesV81Flags::AVC420_ENABLED | CapabilitiesV81Flags::THIN_CLIENT,
            },
            CapabilitySet::V8 {
                flags: CapabilitiesV8Flags::empty(),
            },
        ];
        let pdu = GfxPdu::CapabilitiesAdvertise(
            ironrdp_egfx::pdu::CapabilitiesAdvertisePdu::from_typed(&caps),
        );
        Ok(vec![Box::new(pdu) as DvcMessage])
    }

    fn process(&mut self, _channel_id: u32, payload: &[u8]) -> PduResult<Vec<DvcMessage>> {
        self.decompressed_buffer.clear();
        self.decompressed_buffer
            .shrink_to(MAX_DECOMPRESSED_BUFFER_CAPACITY);
        self.decompressor
            .decompress(payload, &mut self.decompressed_buffer)
            .map_err(|e| ironrdp_pdu::decode_err!(e))?;

        let mut pdus = Vec::new();
        {
            let mut cursor = ReadCursor::new(self.decompressed_buffer.as_slice());
            while !cursor.is_empty() {
                let pdu: GfxPdu =
                    decode_cursor(&mut cursor).map_err(|e| ironrdp_pdu::decode_err!(e))?;
                pdus.push(pdu);
            }
        }

        let mut responses = Vec::new();
        for pdu in pdus {
            responses.extend(self.handle_pdu(pdu)?);
        }
        Ok(responses)
    }
}

impl DvcClientProcessor for EgfxPassthroughClient {}

#[cfg(test)]
mod tests;
