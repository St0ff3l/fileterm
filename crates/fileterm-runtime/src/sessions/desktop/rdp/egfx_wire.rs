use ironrdp_pdu::geometry::ExclusiveRectangle;

pub(super) const OP_RESET_GRAPHICS: u8 = 1;
pub(super) const OP_CREATE_SURFACE: u8 = 2;
pub(super) const OP_DELETE_SURFACE: u8 = 3;
pub(super) const OP_MAP_SURFACE: u8 = 4;
pub(super) const OP_AVC420_FRAME: u8 = 5;
pub(super) const OP_BITMAP_RGBA: u8 = 6;
pub(super) const OP_SOLID_FILL: u8 = 7;
pub(super) const OP_SURFACE_TO_SURFACE: u8 = 8;
pub(super) const OP_SURFACE_TO_CACHE: u8 = 9;
pub(super) const OP_CACHE_TO_SURFACE: u8 = 10;
pub(super) const OP_EVICT_CACHE: u8 = 11;
pub(super) const OP_END_FRAME: u8 = 12;

pub(super) const AVC_MODE_420: u16 = 0;
pub(super) const AVC_MODE_444_V1_MAIN: u16 = 1;
pub(super) const AVC_MODE_444_V1_AUX: u16 = 2;
pub(super) const AVC_MODE_444_V2_MAIN: u16 = 3;
pub(super) const AVC_MODE_444_V2_AUX: u16 = 4;

pub(super) const BITMAP_FLAG_BGRA: u8 = 1;

#[derive(Clone, Copy)]
pub(super) struct AvcBlitRect {
    pub src_x: u16,
    pub src_y: u16,
    pub dst_x: u16,
    pub dst_y: u16,
    pub w: u16,
    pub h: u16,
}

#[derive(Default)]
pub(super) struct EgfxOpBuffer {
    op_count: u32,
    bytes: Vec<u8>,
}

impl EgfxOpBuffer {
    pub(super) fn push_reset_graphics(&mut self, width: u16, height: u16) {
        self.write_op(OP_RESET_GRAPHICS, 0, 4, |buf| {
            buf.extend_from_slice(&width.to_le_bytes());
            buf.extend_from_slice(&height.to_le_bytes());
        });
    }

    pub(super) fn push_create_surface(&mut self, surface_id: u16, width: u16, height: u16) {
        self.write_op(OP_CREATE_SURFACE, surface_id, 4, |buf| {
            buf.extend_from_slice(&width.to_le_bytes());
            buf.extend_from_slice(&height.to_le_bytes());
        });
    }

    pub(super) fn push_delete_surface(&mut self, surface_id: u16) {
        self.write_op(OP_DELETE_SURFACE, surface_id, 0, |_| {});
    }

    pub(super) fn push_map_surface(
        &mut self,
        surface_id: u16,
        origin_x: u32,
        origin_y: u32,
        target_w: u32,
        target_h: u32,
    ) {
        self.write_op(OP_MAP_SURFACE, surface_id, 16, |buf| {
            buf.extend_from_slice(&origin_x.to_le_bytes());
            buf.extend_from_slice(&origin_y.to_le_bytes());
            buf.extend_from_slice(&target_w.to_le_bytes());
            buf.extend_from_slice(&target_h.to_le_bytes());
        });
    }

    pub(super) fn push_avc420_frame(
        &mut self,
        surface_id: u16,
        blits: &[AvcBlitRect],
        h264: &[u8],
    ) {
        self.push_avc_frame(surface_id, AVC_MODE_420, blits, h264);
    }

    pub(super) fn push_avc_frame(
        &mut self,
        surface_id: u16,
        avc_mode: u16,
        blits: &[AvcBlitRect],
        h264: &[u8],
    ) {
        let Ok(blit_count) = u16::try_from(blits.len()) else {
            return;
        };
        let payload_len = 4 + blits.len() * 12 + h264.len();
        self.write_op(OP_AVC420_FRAME, surface_id, payload_len, |buf| {
            buf.extend_from_slice(&blit_count.to_le_bytes());
            buf.extend_from_slice(&avc_mode.to_le_bytes());
            for blit in blits {
                for word in [
                    blit.src_x, blit.src_y, blit.dst_x, blit.dst_y, blit.w, blit.h,
                ] {
                    buf.extend_from_slice(&word.to_le_bytes());
                }
            }
            buf.extend_from_slice(h264);
        });
    }

    pub(super) fn push_bitmap_rgba(
        &mut self,
        surface_id: u16,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        rgba: &[u8],
    ) {
        self.write_op(OP_BITMAP_RGBA, surface_id, 8 + rgba.len(), |buf| {
            for word in [x, y, w, h] {
                buf.extend_from_slice(&word.to_le_bytes());
            }
            buf.extend_from_slice(rgba);
        });
    }

    pub(super) fn push_bitmap_rgba_strided(
        &mut self,
        surface_id: u16,
        (x, y, w, h): (u16, u16, u16, u16),
        src: &[u8],
        src_width_px: usize,
        src_origin_px: (usize, usize),
    ) {
        let (src_left_px, src_top_px) = src_origin_px;
        let width = usize::from(w);
        let height = usize::from(h);
        if width == 0 || height == 0 || src_width_px < src_left_px + width {
            return;
        }
        let row_bytes = width * 4;
        let src_stride = src_width_px * 4;
        let last_end = (src_top_px + height - 1) * src_stride + src_left_px * 4 + row_bytes;
        if src.len() < last_end {
            return;
        }
        self.write_op(OP_BITMAP_RGBA, surface_id, 8 + row_bytes * height, |buf| {
            for word in [x, y, w, h] {
                buf.extend_from_slice(&word.to_le_bytes());
            }
            for row in 0..height {
                let offset = (src_top_px + row) * src_stride + src_left_px * 4;
                buf.extend_from_slice(&src[offset..offset + row_bytes]);
            }
        });
    }

    pub(super) fn push_bitmap_bgra_cropped(
        &mut self,
        surface_id: u16,
        (x, y, w, h): (u16, u16, u16, u16),
        src_bgra: &[u8],
        src_width_px: usize,
    ) {
        let width = usize::from(w);
        let height = usize::from(h);
        if width == 0 || height == 0 || src_width_px < width {
            return;
        }
        let row_bytes = width * 4;
        let src_stride = src_width_px * 4;
        let last_end = (height - 1) * src_stride + row_bytes;
        if src_bgra.len() < last_end {
            return;
        }
        self.write_op_with_flags(
            OP_BITMAP_RGBA,
            BITMAP_FLAG_BGRA,
            surface_id,
            8 + row_bytes * height,
            |buf| {
                for word in [x, y, w, h] {
                    buf.extend_from_slice(&word.to_le_bytes());
                }
                if width == src_width_px {
                    buf.extend_from_slice(&src_bgra[..row_bytes * height]);
                } else {
                    for row in 0..height {
                        let offset = row * src_stride;
                        buf.extend_from_slice(&src_bgra[offset..offset + row_bytes]);
                    }
                }
            },
        );
    }

    pub(super) fn push_bitmap_rgb24_cropped(
        &mut self,
        surface_id: u16,
        (x, y, w, h): (u16, u16, u16, u16),
        src_rgb24: &[u8],
        src_width_px: usize,
    ) {
        let width = usize::from(w);
        let height = usize::from(h);
        if width == 0 || height == 0 || src_width_px < width {
            return;
        }
        let src_row_bytes = width * 3;
        let dst_row_bytes = width * 4;
        let src_stride = src_width_px * 3;
        let last_end = (height - 1) * src_stride + src_row_bytes;
        if src_rgb24.len() < last_end {
            return;
        }
        self.write_op(
            OP_BITMAP_RGBA,
            surface_id,
            8 + dst_row_bytes * height,
            |buf| {
                for word in [x, y, w, h] {
                    buf.extend_from_slice(&word.to_le_bytes());
                }
                let dst_start = buf.len();
                buf.resize(dst_start + dst_row_bytes * height, 0xFF);
                let dst = &mut buf[dst_start..];
                for row in 0..height {
                    let src_off = row * src_stride;
                    let dst_off = row * dst_row_bytes;
                    for (dst_px, src_px) in dst[dst_off..dst_off + dst_row_bytes]
                        .as_chunks_mut::<4>()
                        .0
                        .iter_mut()
                        .zip(
                            src_rgb24[src_off..src_off + src_row_bytes]
                                .as_chunks::<3>()
                                .0
                                .iter(),
                        )
                    {
                        dst_px[0] = src_px[0];
                        dst_px[1] = src_px[1];
                        dst_px[2] = src_px[2];
                    }
                }
            },
        );
    }

    pub(super) fn push_solid_fill(
        &mut self,
        surface_id: u16,
        rgba: [u8; 4],
        rects: &[ExclusiveRectangle],
    ) {
        let Ok(count) = u16::try_from(rects.len()) else {
            return;
        };
        self.write_op(OP_SOLID_FILL, surface_id, 8 + rects.len() * 8, |buf| {
            buf.extend_from_slice(&rgba);
            buf.extend_from_slice(&count.to_le_bytes());
            buf.extend_from_slice(&0_u16.to_le_bytes());
            for rect in rects {
                for word in [rect.left, rect.top, rect.right, rect.bottom] {
                    buf.extend_from_slice(&word.to_le_bytes());
                }
            }
        });
    }

    pub(super) fn push_surface_to_surface(
        &mut self,
        src_surface_id: u16,
        dst_surface_id: u16,
        (src_x, src_y, w, h): (u16, u16, u16, u16),
        dst_points: &[(u16, u16)],
    ) {
        let Ok(count) = u16::try_from(dst_points.len()) else {
            return;
        };
        self.write_op(
            OP_SURFACE_TO_SURFACE,
            src_surface_id,
            12 + dst_points.len() * 4,
            |buf| {
                for word in [dst_surface_id, src_x, src_y, w, h, count] {
                    buf.extend_from_slice(&word.to_le_bytes());
                }
                for &(dx, dy) in dst_points {
                    buf.extend_from_slice(&dx.to_le_bytes());
                    buf.extend_from_slice(&dy.to_le_bytes());
                }
            },
        );
    }

    pub(super) fn push_surface_to_cache(
        &mut self,
        surface_id: u16,
        cache_slot: u16,
        x: u16,
        y: u16,
        w: u16,
        h: u16,
    ) {
        self.write_op(OP_SURFACE_TO_CACHE, surface_id, 10, |buf| {
            for word in [cache_slot, x, y, w, h] {
                buf.extend_from_slice(&word.to_le_bytes());
            }
        });
    }

    pub(super) fn push_cache_to_surface(
        &mut self,
        surface_id: u16,
        cache_slot: u16,
        dst_points: &[(u16, u16)],
    ) {
        let Ok(count) = u16::try_from(dst_points.len()) else {
            return;
        };
        self.write_op(
            OP_CACHE_TO_SURFACE,
            surface_id,
            4 + dst_points.len() * 4,
            |buf| {
                buf.extend_from_slice(&cache_slot.to_le_bytes());
                buf.extend_from_slice(&count.to_le_bytes());
                for &(dx, dy) in dst_points {
                    buf.extend_from_slice(&dx.to_le_bytes());
                    buf.extend_from_slice(&dy.to_le_bytes());
                }
            },
        );
    }

    pub(super) fn push_evict_cache(&mut self, cache_slot: u16) {
        self.write_op(OP_EVICT_CACHE, 0, 2, |buf| {
            buf.extend_from_slice(&cache_slot.to_le_bytes());
        });
    }

    pub(super) fn push_end_frame(&mut self, frame_id: u32) {
        self.write_op(OP_END_FRAME, 0, 4, |buf| {
            buf.extend_from_slice(&frame_id.to_le_bytes());
        });
    }

    pub(super) fn take(&mut self) -> (u32, Vec<u8>) {
        let count = self.op_count;
        self.op_count = 0;
        (count, std::mem::take(&mut self.bytes))
    }

    fn write_op(
        &mut self,
        opcode: u8,
        surface_id: u16,
        payload_len: usize,
        encode: impl FnOnce(&mut Vec<u8>),
    ) {
        self.write_op_with_flags(opcode, 0, surface_id, payload_len, encode);
    }

    fn write_op_with_flags(
        &mut self,
        opcode: u8,
        flags: u8,
        surface_id: u16,
        payload_len: usize,
        encode: impl FnOnce(&mut Vec<u8>),
    ) {
        let Ok(len) = u32::try_from(payload_len) else {
            return;
        };
        self.bytes.reserve(8 + payload_len);
        self.bytes.push(opcode);
        self.bytes.push(flags);
        self.bytes.extend_from_slice(&surface_id.to_le_bytes());
        self.bytes.extend_from_slice(&len.to_le_bytes());
        let start = self.bytes.len();
        encode(&mut self.bytes);
        debug_assert_eq!(self.bytes.len() - start, payload_len);
        self.op_count = self.op_count.saturating_add(1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn op_buffer_encodes_headers_and_avc420_blits() {
        let mut ops = EgfxOpBuffer::default();
        ops.push_reset_graphics(1920, 1080);
        ops.push_avc420_frame(
            3,
            &[AvcBlitRect {
                src_x: 10,
                src_y: 20,
                dst_x: 10,
                dst_y: 20,
                w: 100,
                h: 50,
            }],
            &[0, 0, 0, 1, 0x65],
        );
        let (count, bytes) = ops.take();
        assert_eq!(count, 2);
        assert_eq!(bytes[0], OP_RESET_GRAPHICS);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 4);
        assert_eq!(u16::from_le_bytes(bytes[8..10].try_into().unwrap()), 1920);
        assert_eq!(u16::from_le_bytes(bytes[10..12].try_into().unwrap()), 1080);
        assert_eq!(bytes[12], OP_AVC420_FRAME);
        assert_eq!(u16::from_le_bytes(bytes[14..16].try_into().unwrap()), 3);
        assert_eq!(
            u32::from_le_bytes(bytes[16..20].try_into().unwrap()),
            4 + 12 + 5
        );
    }

    #[test]
    fn op_buffer_writes_bgra_passthrough_flag_and_crops_rows() {
        let mut ops = EgfxOpBuffer::default();
        // 3px wide BGRA row, cropped to 2x2 starting at (0,0) on destination (4, 5).
        let src = [
            10, 20, 30, 0, 11, 21, 31, 0, 99, 99, 99, 0, 40, 50, 60, 0, 41, 51, 61, 0, 88, 88, 88,
            0,
        ];
        ops.push_bitmap_bgra_cropped(7, (4, 5, 2, 2), &src, 3);
        let (count, bytes) = ops.take();
        assert_eq!(count, 1);
        assert_eq!(bytes[0], OP_BITMAP_RGBA);
        assert_eq!(bytes[1], BITMAP_FLAG_BGRA);
        assert_eq!(u16::from_le_bytes(bytes[2..4].try_into().unwrap()), 7);
        assert_eq!(u32::from_le_bytes(bytes[4..8].try_into().unwrap()), 8 + 16);
        assert_eq!(
            &bytes[16..],
            &[10, 20, 30, 0, 11, 21, 31, 0, 40, 50, 60, 0, 41, 51, 61, 0]
        );
    }
}
