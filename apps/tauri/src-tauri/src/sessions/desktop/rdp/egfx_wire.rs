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
        let Ok(blit_count) = u16::try_from(blits.len()) else {
            return;
        };
        let payload_len = 4 + blits.len() * 12 + h264.len();
        self.write_op(OP_AVC420_FRAME, surface_id, payload_len, |buf| {
            buf.extend_from_slice(&blit_count.to_le_bytes());
            buf.extend_from_slice(&0_u16.to_le_bytes());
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
        self.write_op(OP_CACHE_TO_SURFACE, surface_id, 4 + dst_points.len() * 4, |buf| {
            buf.extend_from_slice(&cache_slot.to_le_bytes());
            buf.extend_from_slice(&count.to_le_bytes());
            for &(dx, dy) in dst_points {
                buf.extend_from_slice(&dx.to_le_bytes());
                buf.extend_from_slice(&dy.to_le_bytes());
            }
        });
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
        let Ok(len) = u32::try_from(payload_len) else {
            return;
        };
        self.bytes.reserve(8 + payload_len);
        self.bytes.push(opcode);
        self.bytes.push(0);
        self.bytes.extend_from_slice(&surface_id.to_le_bytes());
        self.bytes.extend_from_slice(&len.to_le_bytes());
        let start = self.bytes.len();
        encode(&mut self.bytes);
        debug_assert_eq!(self.bytes.len() - start, payload_len);
        self.op_count = self.op_count.saturating_add(1);
    }
}

pub(super) fn bgra_to_rgba(src: &[u8]) -> Vec<u8> {
    let mut dst = vec![0u8; src.len() & !3];
    for (dst_px, src_px) in dst.chunks_exact_mut(4).zip(src.chunks_exact(4)) {
        dst_px[0] = src_px[2];
        dst_px[1] = src_px[1];
        dst_px[2] = src_px[0];
        dst_px[3] = 0xFF;
    }
    dst
}

pub(super) fn rgb24_to_rgba(src: &[u8]) -> Vec<u8> {
    let pixels = src.len() / 3;
    let mut dst = vec![0u8; pixels * 4];
    for (dst_px, src_px) in dst.chunks_exact_mut(4).zip(src.chunks_exact(3)) {
        dst_px[0] = src_px[0];
        dst_px[1] = src_px[1];
        dst_px[2] = src_px[2];
        dst_px[3] = 0xFF;
    }
    dst
}

pub(super) fn crop_rgba_rect(
    src: &[u8],
    src_width: usize,
    left: usize,
    top: usize,
    width: usize,
    height: usize,
) -> Vec<u8> {
    let row_bytes = width * 4;
    let src_stride = src_width * 4;
    let mut dst = Vec::with_capacity(row_bytes * height);
    for row in 0..height {
        let offset = (top + row) * src_stride + left * 4;
        if let Some(slice) = src.get(offset..offset + row_bytes) {
            dst.extend_from_slice(slice);
        }
    }
    dst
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
        assert_eq!(u32::from_le_bytes(bytes[16..20].try_into().unwrap()), 4 + 12 + 5);
    }
}
