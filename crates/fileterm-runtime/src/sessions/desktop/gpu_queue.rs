use std::{
    collections::{HashMap, HashSet, VecDeque},
    sync::{Arc, Mutex, MutexGuard},
};

pub(crate) const GPU_PACKET_FLAG: u32 = 0x8000_0000;
pub(crate) const GPU_MORE_PENDING_FLAG: u32 = 0x4000_0000;
#[cfg(any(feature = "desktop", test))]
pub(crate) const GPU_DEFLATE_FLAG: u32 = 0x2000_0000;
const GPU_OP_COUNT_MASK: u32 = 0x1FFF_FFFF;
pub(crate) const MAX_IN_FLIGHT_GPU_FRAMES: usize = 6;
const MAX_BACKPRESSURED_GPU_BYTES: usize = 16 * 1024 * 1024;
const MAX_MERGED_PACKET_BYTES: usize = 8 * 1024 * 1024;
const MAX_QUEUED_GPU_BYTES: usize = 32 * 1024 * 1024;
const COALESCE_MIN_FRAMES: usize = 3;
const COALESCE_MIN_BYTES: usize = 2 * 1024 * 1024;
#[cfg(any(feature = "desktop", test))]
pub const MIN_COMPRESS_BODY_BYTES: usize = 96 * 1024;
#[cfg(any(feature = "desktop", test))]
const MAX_COMPRESSED_RATIO_PERCENT: usize = 60;
const MAX_COVER_RECTS_PER_SURFACE: usize = 64;

// Must stay aligned with `egfx_wire::OP_*`.
const OP_RESET_GRAPHICS: u8 = 1;
const OP_CREATE_SURFACE: u8 = 2;
const OP_DELETE_SURFACE: u8 = 3;
const OP_AVC420_FRAME: u8 = 5;
const OP_BITMAP_RGBA: u8 = 6;
const OP_SOLID_FILL: u8 = 7;
const OP_SURFACE_TO_SURFACE: u8 = 8;
const OP_SURFACE_TO_CACHE: u8 = 9;
const OP_CACHE_TO_SURFACE: u8 = 10;

pub type SharedGpuQueue = Arc<Mutex<GpuQueue>>;

pub fn lock_gpu_queue(queue: &SharedGpuQueue) -> MutexGuard<'_, GpuQueue> {
    queue.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Default)]
pub struct GpuQueue {
    active: bool,
    width: u16,
    height: u16,
    frames: VecDeque<(u32, Vec<u8>)>,
    total_bytes: usize,
}

#[derive(Clone, Copy)]
struct ParsedOpRef {
    frame_idx: usize,
    start: usize,
    end: usize,
    opcode: u8,
    surface_id: u16,
}

fn is_barrier_op(opcode: u8) -> bool {
    matches!(
        opcode,
        OP_RESET_GRAPHICS
            | OP_CREATE_SURFACE
            | OP_DELETE_SURFACE
            | OP_SURFACE_TO_SURFACE
            | OP_SURFACE_TO_CACHE
            | OP_CACHE_TO_SURFACE
    )
}

fn read_u16_le(slice: &[u8], offset: usize) -> Option<u16> {
    let bytes: [u8; 2] = slice.get(offset..offset + 2)?.try_into().ok()?;
    Some(u16::from_le_bytes(bytes))
}

fn read_u32_le(slice: &[u8], offset: usize) -> Option<u32> {
    let bytes: [u8; 4] = slice.get(offset..offset + 4)?.try_into().ok()?;
    Some(u32::from_le_bytes(bytes))
}

/// Parses queued EGFX frames and drops `OP_BITMAP_RGBA` tiles completely overwritten by newer
/// `OP_BITMAP_RGBA` or `OP_SOLID_FILL` ops within each barrier-free segment.
/// Returns `None` when frames are not valid EGFX op streams (e.g. synthetic test payloads).
fn cull_overwritten_bitmap_ops(
    frames: &[&(u32, Vec<u8>)],
    expected_ops: u32,
) -> Option<(u32, Vec<u8>, bool)> {
    let mut ops = Vec::with_capacity(expected_ops as usize);
    for (frame_idx, (_, frame_bytes)) in frames.iter().enumerate() {
        let mut offset = 0usize;
        while offset < frame_bytes.len() {
            if offset + 8 > frame_bytes.len() {
                return None;
            }
            let opcode = frame_bytes[offset];
            let surface_id = read_u16_le(frame_bytes, offset + 2)?;
            let payload_len = usize::try_from(read_u32_le(frame_bytes, offset + 4)?).ok()?;
            let end = offset.checked_add(8)?.checked_add(payload_len)?;
            if end > frame_bytes.len() {
                return None;
            }
            ops.push(ParsedOpRef {
                frame_idx,
                start: offset,
                end,
                opcode,
                surface_id,
            });
            offset = end;
        }
    }

    if ops.len() != expected_ops as usize {
        return None;
    }

    let mut keep = vec![true; ops.len()];
    let mut seg_start = 0usize;
    while seg_start < ops.len() {
        if is_barrier_op(ops[seg_start].opcode) {
            seg_start += 1;
            continue;
        }
        let mut seg_end = seg_start + 1;
        while seg_end < ops.len() && !is_barrier_op(ops[seg_end].opcode) {
            seg_end += 1;
        }

        let mut exact_rects: HashSet<(u16, u16, u16, u16, u16)> = HashSet::new();
        let mut cover_rects: HashMap<u16, Vec<(u16, u16, u16, u16)>> = HashMap::new();

        for idx in (seg_start..seg_end).rev() {
            let op = ops[idx];
            let payload = &frames[op.frame_idx].1[op.start + 8..op.end];
            if op.opcode == OP_BITMAP_RGBA && payload.len() >= 8 {
                let x = read_u16_le(payload, 0)?;
                let y = read_u16_le(payload, 2)?;
                let w = read_u16_le(payload, 4)?;
                let h = read_u16_le(payload, 6)?;
                let r = x.saturating_add(w);
                let b = y.saturating_add(h);
                let covered = exact_rects.contains(&(op.surface_id, x, y, w, h))
                    || cover_rects.get(&op.surface_id).is_some_and(|rects| {
                        rects
                            .iter()
                            .any(|&(cl, ct, cr, cb)| cl <= x && ct <= y && cr >= r && cb >= b)
                    });
                if covered {
                    keep[idx] = false;
                } else {
                    exact_rects.insert((op.surface_id, x, y, w, h));
                    if u32::from(w) * u32::from(h) >= 4096 {
                        let rects = cover_rects.entry(op.surface_id).or_default();
                        if rects.len() < MAX_COVER_RECTS_PER_SURFACE {
                            rects.push((x, y, r, b));
                        }
                    }
                }
            } else if op.opcode == OP_SOLID_FILL && payload.len() >= 8 {
                let rect_count = usize::from(read_u16_le(payload, 4)?);
                if 8 + rect_count * 8 <= payload.len() {
                    let rects = cover_rects.entry(op.surface_id).or_default();
                    for rect_idx in 0..rect_count {
                        if rects.len() >= MAX_COVER_RECTS_PER_SURFACE {
                            break;
                        }
                        let off = 8 + rect_idx * 8;
                        let left = read_u16_le(payload, off)?;
                        let top = read_u16_le(payload, off + 2)?;
                        let right = read_u16_le(payload, off + 4)?;
                        let bottom = read_u16_le(payload, off + 6)?;
                        if left < right && top < bottom {
                            rects.push((left, top, right, bottom));
                        }
                    }
                }
            } else if op.opcode == OP_AVC420_FRAME {
                // AVC blits overwrite pixels via VideoFrame; leave untouched and never cull.
            }
        }

        seg_start = seg_end;
    }

    let kept_bytes: usize = ops
        .iter()
        .enumerate()
        .filter(|&(idx, _)| keep[idx])
        .map(|(_, op)| op.end - op.start)
        .sum();
    let mut out = Vec::with_capacity(kept_bytes);
    let mut kept_count = 0_u32;
    let mut has_bitmap_rgba = false;
    for (idx, op) in ops.iter().enumerate() {
        if !keep[idx] {
            continue;
        }
        if op.opcode == OP_BITMAP_RGBA {
            has_bitmap_rgba = true;
        }
        out.extend_from_slice(&frames[op.frame_idx].1[op.start..op.end]);
        kept_count = kept_count.saturating_add(1).min(GPU_OP_COUNT_MASK);
    }
    Some((kept_count, out, has_bitmap_rgba))
}

/// Compresses the packet body after the 12-byte header using raw RFC 1951 deflate when
/// below `MAX_COMPRESSED_RATIO_PERCENT` of the uncompressed body, setting `GPU_DEFLATE_FLAG`.
/// Returns `(packet, did_compress)`.
#[cfg(any(feature = "desktop", test))]
pub fn compress_gpu_packet_with_result(packet: Vec<u8>) -> (Vec<u8>, bool) {
    use flate2::{write::DeflateEncoder, Compression};
    use std::io::Write;

    if packet.len() < 12 + MIN_COMPRESS_BODY_BYTES {
        return (packet, false);
    }
    let Some(raw_flags) = read_u32_le(&packet, 8) else {
        return (packet, false);
    };
    if (raw_flags & GPU_PACKET_FLAG) == 0 || (raw_flags & GPU_DEFLATE_FLAG) != 0 {
        return (packet, false);
    }
    let body = &packet[12..];
    let mut encoder = DeflateEncoder::new(Vec::with_capacity(body.len() / 2), Compression::fast());
    if encoder.write_all(body).is_err() {
        return (packet, false);
    }
    let Ok(compressed) = encoder.finish() else {
        return (packet, false);
    };
    if compressed.len() >= body.len() * MAX_COMPRESSED_RATIO_PERCENT / 100 {
        return (packet, false);
    }
    let mut out = Vec::with_capacity(12 + compressed.len());
    out.extend_from_slice(&packet[..8]);
    out.extend_from_slice(&(raw_flags | GPU_DEFLATE_FLAG).to_le_bytes());
    out.extend_from_slice(&compressed);
    (out, true)
}

impl GpuQueue {
    fn compact_overwritten_bitmaps(&mut self) {
        if self.frames.len() < 2 {
            return;
        }
        let all_refs: Vec<&(u32, Vec<u8>)> = self.frames.iter().collect();
        let all_ops: u32 = all_refs
            .iter()
            .map(|(count, _)| *count)
            .fold(0_u32, |acc, c| acc.saturating_add(c).min(GPU_OP_COUNT_MASK));
        if let Some((culled_ops, culled_body, _)) = cull_overwritten_bitmap_ops(&all_refs, all_ops)
        {
            if culled_body.len() < self.total_bytes {
                self.total_bytes = culled_body.len();
                self.frames.clear();
                self.frames.push_back((culled_ops, culled_body));
            }
        }
    }

    pub(crate) fn push_frame(&mut self, width: u16, height: u16, op_count: u32, ops: Vec<u8>) {
        self.active = true;
        self.width = width;
        self.height = height;
        if op_count == 0 || ops.is_empty() {
            return;
        }
        if self.total_bytes.saturating_add(ops.len()) > MAX_QUEUED_GPU_BYTES {
            self.compact_overwritten_bitmaps();
            if self.total_bytes.saturating_add(ops.len()) > MAX_QUEUED_GPU_BYTES {
                // Bounds unbounded growth from a misbehaving peer; backpressure stops normal flow earlier.
                return;
            }
        }
        self.total_bytes += ops.len();
        self.frames.push_back((op_count, ops));
        if self.frames.len() >= 2 && self.total_bytes >= MAX_BACKPRESSURED_GPU_BYTES {
            self.compact_overwritten_bitmaps();
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn has_pending(&self) -> bool {
        !self.frames.is_empty()
    }

    pub(crate) fn is_backpressured(&self) -> bool {
        self.frames.len() >= MAX_IN_FLIGHT_GPU_FRAMES
            || self.total_bytes >= MAX_BACKPRESSURED_GPU_BYTES
    }

    #[cfg(test)]
    pub fn take_packet(&mut self, generation: u32) -> Vec<u8> {
        self.take_packet_for_ipc(generation).0
    }

    pub fn take_packet_for_ipc(&mut self, generation: u32) -> (Vec<u8>, bool) {
        if self.frames.is_empty() {
            return (Vec::new(), false);
        }

        // Preserve frame-by-frame pacing for shallow queues (1-2 frames) so steady 30 FPS streams
        // do not coalesce adjacent frames into half the present cadence. Only merge on deeper bursts.
        if self.frames.len() < COALESCE_MIN_FRAMES && self.total_bytes < COALESCE_MIN_BYTES {
            let Some((frame_ops, frame_bytes)) = self.frames.pop_front() else {
                return (Vec::new(), false);
            };
            self.total_bytes = self.total_bytes.saturating_sub(frame_bytes.len());
            let single_ref = [(frame_ops, frame_bytes)];
            let refs = [&single_ref[0]];
            let culled = cull_overwritten_bitmap_ops(&refs, frame_ops);
            let more = !self.frames.is_empty();
            let (op_count, body, has_bitmap_rgba) = match culled {
                Some((kept_ops, kept_body, has_bitmap)) => (kept_ops, kept_body, has_bitmap),
                None => (
                    frame_ops.min(GPU_OP_COUNT_MASK),
                    single_ref.into_iter().next().unwrap().1,
                    false,
                ),
            };
            let flags = GPU_PACKET_FLAG | if more { GPU_MORE_PENDING_FLAG } else { 0 } | op_count;
            let mut packet = Vec::with_capacity(12 + body.len());
            packet.extend_from_slice(&generation.to_le_bytes());
            packet.extend_from_slice(&self.width.to_le_bytes());
            packet.extend_from_slice(&self.height.to_le_bytes());
            packet.extend_from_slice(&flags.to_le_bytes());
            packet.extend_from_slice(&body);
            return (packet, has_bitmap_rgba);
        }

        // When deeper bursts queue, cull overwritten RGBA tiles across all queued frames first
        // so overlapping updates collapse into one catch-up packet even past the backpressure threshold.
        if self.frames.len() > 1 {
            let all_refs: Vec<&(u32, Vec<u8>)> = self.frames.iter().collect();
            let all_ops: u32 = all_refs
                .iter()
                .map(|(count, _)| *count)
                .fold(0_u32, |acc, c| acc.saturating_add(c).min(GPU_OP_COUNT_MASK));
            if let Some((culled_ops, culled_body, has_bitmap_rgba)) =
                cull_overwritten_bitmap_ops(&all_refs, all_ops)
            {
                if culled_body.len() <= MAX_MERGED_PACKET_BYTES {
                    self.frames.clear();
                    self.total_bytes = 0;
                    let flags = GPU_PACKET_FLAG | culled_ops;
                    let mut packet = Vec::with_capacity(12 + culled_body.len());
                    packet.extend_from_slice(&generation.to_le_bytes());
                    packet.extend_from_slice(&self.width.to_le_bytes());
                    packet.extend_from_slice(&self.height.to_le_bytes());
                    packet.extend_from_slice(&flags.to_le_bytes());
                    packet.extend_from_slice(&culled_body);
                    return (packet, has_bitmap_rgba);
                }
            }
        }

        let mut selected = 0usize;
        let mut selected_bytes = 0usize;
        let mut total_ops = 0u32;
        for (op_count, ops) in &self.frames {
            if selected > 0 && selected_bytes.saturating_add(ops.len()) > MAX_MERGED_PACKET_BYTES {
                break;
            }
            selected += 1;
            selected_bytes += ops.len();
            total_ops = total_ops.saturating_add(*op_count).min(GPU_OP_COUNT_MASK);
        }

        let selected_refs: Vec<&(u32, Vec<u8>)> = self.frames.iter().take(selected).collect();
        let culled = cull_overwritten_bitmap_ops(&selected_refs, total_ops);
        let more = self.frames.len() > selected;

        let (op_count, body, has_bitmap_rgba) = match culled {
            Some((kept_ops, kept_body, has_bitmap)) => (kept_ops, Some(kept_body), has_bitmap),
            None => (total_ops, None, false),
        };

        let flags = GPU_PACKET_FLAG | if more { GPU_MORE_PENDING_FLAG } else { 0 } | op_count;
        let mut packet = Vec::with_capacity(12 + body.as_ref().map_or(selected_bytes, Vec::len));
        packet.extend_from_slice(&generation.to_le_bytes());
        packet.extend_from_slice(&self.width.to_le_bytes());
        packet.extend_from_slice(&self.height.to_le_bytes());
        packet.extend_from_slice(&flags.to_le_bytes());

        for _ in 0..selected {
            if let Some((_, ops)) = self.frames.pop_front() {
                self.total_bytes = self.total_bytes.saturating_sub(ops.len());
                if body.is_none() {
                    packet.extend_from_slice(&ops);
                }
            }
        }
        if let Some(kept_body) = body {
            packet.extend_from_slice(&kept_body);
        }
        (packet, has_bitmap_rgba)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Read;

    use flate2::read::DeflateDecoder;

    use super::*;

    fn push_test_op(
        buf: &mut Vec<u8>,
        count: &mut u32,
        opcode: u8,
        surface_id: u16,
        payload: &[u8],
    ) {
        buf.push(opcode);
        buf.push(0);
        buf.extend_from_slice(&surface_id.to_le_bytes());
        buf.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        buf.extend_from_slice(payload);
        *count += 1;
    }

    fn push_test_bitmap(
        buf: &mut Vec<u8>,
        count: &mut u32,
        surface_id: u16,
        (x, y, w, h): (u16, u16, u16, u16),
        fill: u8,
    ) {
        let mut payload = Vec::with_capacity(8 + usize::from(w) * usize::from(h) * 4);
        for word in [x, y, w, h] {
            payload.extend_from_slice(&word.to_le_bytes());
        }
        payload.resize(8 + usize::from(w) * usize::from(h) * 4, fill);
        push_test_op(buf, count, OP_BITMAP_RGBA, surface_id, &payload);
    }

    #[test]
    fn gpu_queue_merges_fifo_with_flag_and_tracks_backpressure() {
        let mut queue = GpuQueue::default();
        assert!(!queue.is_active());
        assert!(!queue.has_pending());
        assert!(queue.take_packet(1).is_empty());

        for idx in 0..MAX_IN_FLIGHT_GPU_FRAMES {
            assert!(!queue.is_backpressured());
            queue.push_frame(2560, 1440, 2, vec![idx as u8, 9]);
        }
        assert!(queue.is_active());
        assert!(queue.has_pending());
        assert!(queue.is_backpressured());

        let packet = queue.take_packet(42);
        assert!(!queue.has_pending());
        assert!(!queue.is_backpressured());
        assert_eq!(&packet[..4], &42_u32.to_le_bytes());
        assert_eq!(&packet[4..6], &2560_u16.to_le_bytes());
        assert_eq!(&packet[6..8], &1440_u16.to_le_bytes());
        let header_ops = u32::from_le_bytes(packet[8..12].try_into().unwrap());
        assert_ne!(header_ops & GPU_PACKET_FLAG, 0);
        assert_eq!(header_ops & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(
            header_ops & GPU_OP_COUNT_MASK,
            (MAX_IN_FLIGHT_GPU_FRAMES as u32) * 2
        );
        assert_eq!(&packet[12..], &[0, 9, 1, 9, 2, 9, 3, 9, 4, 9, 5, 9]);
    }

    #[test]
    fn gpu_queue_preserves_shallow_cadence_coalesces_deep_bursts_and_splits_oversized_batches() {
        let mut queue = GpuQueue::default();
        queue.push_frame(1920, 1080, 3, vec![1, 2]);
        queue.push_frame(1920, 1080, 4, vec![3, 4]);

        let first_shallow = queue.take_packet(7);
        assert!(queue.has_pending());
        let first_shallow_header = u32::from_le_bytes(first_shallow[8..12].try_into().unwrap());
        assert_ne!(first_shallow_header & GPU_PACKET_FLAG, 0);
        assert_ne!(first_shallow_header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(first_shallow_header & GPU_OP_COUNT_MASK, 3);
        assert_eq!(&first_shallow[12..], &[1, 2]);

        let second_shallow = queue.take_packet(7);
        assert!(!queue.has_pending());
        let second_shallow_header = u32::from_le_bytes(second_shallow[8..12].try_into().unwrap());
        assert_eq!(second_shallow_header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(second_shallow_header & GPU_OP_COUNT_MASK, 4);
        assert_eq!(&second_shallow[12..], &[3, 4]);

        // 3 frames trigger burst coalescing.
        queue.push_frame(1920, 1080, 1, vec![1]);
        queue.push_frame(1920, 1080, 2, vec![2]);
        queue.push_frame(1920, 1080, 3, vec![3]);
        let merged = queue.take_packet(7);
        assert!(!queue.has_pending());
        let merged_header = u32::from_le_bytes(merged[8..12].try_into().unwrap());
        assert_eq!(merged_header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(merged_header & GPU_OP_COUNT_MASK, 6);
        assert_eq!(&merged[12..], &[1, 2, 3]);

        queue.push_frame(1920, 1080, 1, vec![0xAA; 5 * 1024 * 1024]);
        queue.push_frame(1920, 1080, 2, vec![0xBB; 5 * 1024 * 1024]);

        let first = queue.take_packet(8);
        assert!(queue.has_pending());
        let first_header = u32::from_le_bytes(first[8..12].try_into().unwrap());
        assert_ne!(first_header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(first_header & GPU_OP_COUNT_MASK, 1);

        let second = queue.take_packet(8);
        assert!(!queue.has_pending());
        let second_header = u32::from_le_bytes(second[8..12].try_into().unwrap());
        assert_eq!(second_header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(second_header & GPU_OP_COUNT_MASK, 2);
    }

    #[test]
    fn gpu_queue_culls_overwritten_bitmap_rgba_across_frames_and_respects_barriers() {
        let mut queue = GpuQueue::default();

        // Frame 1: exact-match rect (10,10,64x64) before SurfaceToSurface barrier stays kept;
        // (100,100,32x32) after the barrier is culled by Frame 2's SolidFill.
        let (mut b1, mut c1) = (Vec::new(), 0_u32);
        push_test_bitmap(&mut b1, &mut c1, 1, (10, 10, 64, 64), 1);
        push_test_bitmap(&mut b1, &mut c1, 1, (500, 500, 32, 32), 2);
        push_test_op(&mut b1, &mut c1, OP_SURFACE_TO_SURFACE, 1, &[0u8; 16]);
        push_test_bitmap(&mut b1, &mut c1, 1, (100, 100, 32, 32), 3);
        push_test_op(
            &mut b1,
            &mut c1,
            OP_AVC420_FRAME,
            1,
            &[0, 0, 0, 0, 0, 0, 0, 1, 0x65],
        );
        push_test_op(&mut b1, &mut c1, 12, 0, &1_u32.to_le_bytes());
        queue.push_frame(1920, 1080, c1, b1);

        let (mut b2, mut c2) = (Vec::new(), 0_u32);
        push_test_bitmap(&mut b2, &mut c2, 1, (10, 10, 64, 64), 4);
        let mut solid_payload = vec![9, 9, 9, 255];
        solid_payload.extend_from_slice(&1_u16.to_le_bytes());
        solid_payload.extend_from_slice(&0_u16.to_le_bytes());
        for word in [96_u16, 96, 160, 160] {
            solid_payload.extend_from_slice(&word.to_le_bytes());
        }
        push_test_op(&mut b2, &mut c2, OP_SOLID_FILL, 1, &solid_payload);
        push_test_bitmap(&mut b2, &mut c2, 1, (500, 500, 32, 32), 5);
        push_test_op(&mut b2, &mut c2, 12, 0, &2_u32.to_le_bytes());
        queue.push_frame(1920, 1080, c2, b2);

        let (mut b3, mut c3) = (Vec::new(), 0_u32);
        push_test_op(&mut b3, &mut c3, 12, 0, &3_u32.to_le_bytes());
        queue.push_frame(1920, 1080, c3, b3);

        let (packet, has_bitmap) = queue.take_packet_for_ipc(11);
        assert!(has_bitmap);
        assert!(!queue.has_pending());
        let header = u32::from_le_bytes(packet[8..12].try_into().unwrap());
        let op_count = header & GPU_OP_COUNT_MASK;
        assert_eq!(header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(op_count, 10);
    }

    #[test]
    fn gpu_queue_collapses_frames_of_overlapping_bitmaps() {
        let mut burst = GpuQueue::default();
        for frame_id in 1..=3_u32 {
            let (mut bytes, mut count) = (Vec::new(), 0_u32);
            push_test_bitmap(
                &mut bytes,
                &mut count,
                1,
                (0, 0, 1024, 1024),
                frame_id as u8,
            );
            push_test_op(&mut bytes, &mut count, 12, 0, &frame_id.to_le_bytes());
            burst.push_frame(1920, 1080, count, bytes);
        }
        let (packet, has_bitmap) = burst.take_packet_for_ipc(5);
        assert!(has_bitmap);
        assert!(!burst.has_pending());
        let header = u32::from_le_bytes(packet[8..12].try_into().unwrap());
        assert_eq!(header & GPU_MORE_PENDING_FLAG, 0);
        // Only frame 3's bitmap + 3 endFrames remain (4 ops total, ~4 MiB instead of 12 MiB).
        assert_eq!(header & GPU_OP_COUNT_MASK, 4);
        assert!(packet.len() < 4 * 1024 * 1024 + 128);
    }

    #[test]
    fn gpu_queue_compacts_overlapping_bitmaps_before_backpressure_and_past_16mb() {
        let mut burst = GpuQueue::default();
        for frame_id in 1..=5_u32 {
            let (mut bytes, mut count) = (Vec::new(), 0_u32);
            push_test_bitmap(
                &mut bytes,
                &mut count,
                1,
                (0, 0, 1024, 1024),
                frame_id as u8,
            );
            push_test_op(&mut bytes, &mut count, 12, 0, &frame_id.to_le_bytes());
            burst.push_frame(1920, 1080, count, bytes);
        }
        // 5 * 4 MiB overlapping frames stay compacted well below the 16 MiB backpressure threshold.
        assert!(!burst.is_backpressured());

        let (packet, has_bitmap) = burst.take_packet_for_ipc(9);
        assert!(has_bitmap);
        assert!(!burst.has_pending());
        let header = u32::from_le_bytes(packet[8..12].try_into().unwrap());
        assert_eq!(header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(header & GPU_OP_COUNT_MASK, 6);
        assert!(packet.len() < 4 * 1024 * 1024 + 256);
    }

    #[test]
    fn gpu_packet_deflate_raw_roundtrips_and_skips_incompressible() {
        let mut packet = Vec::with_capacity(12 + 128 * 1024);
        packet.extend_from_slice(&3_u32.to_le_bytes());
        packet.extend_from_slice(&1920_u16.to_le_bytes());
        packet.extend_from_slice(&1080_u16.to_le_bytes());
        packet.extend_from_slice(&(GPU_PACKET_FLAG | 2).to_le_bytes());
        packet.extend_from_slice(&vec![0x42_u8; 128 * 1024]);
        let original = packet.clone();

        let (compressed, did_compress) = compress_gpu_packet_with_result(packet);
        assert!(did_compress);
        assert!(compressed.len() < 4096);
        let flags = u32::from_le_bytes(compressed[8..12].try_into().unwrap());
        assert_ne!(flags & GPU_DEFLATE_FLAG, 0);
        assert_eq!(flags & GPU_OP_COUNT_MASK, 2);

        let mut decoder = DeflateDecoder::new(&compressed[12..]);
        let mut inflated = Vec::new();
        decoder.read_to_end(&mut inflated).unwrap();
        assert_eq!(inflated, original[12..]);

        // Small packet below 96 KiB threshold is returned untouched.
        let mut small = vec![0x42_u8; 12 + 32 * 1024];
        small[8..12].copy_from_slice(&(GPU_PACKET_FLAG | 1).to_le_bytes());
        let (small_out, small_compressed) = compress_gpu_packet_with_result(small.clone());
        assert!(!small_compressed);
        assert_eq!(small_out, small);

        // Incompressible pseudo-random payload above threshold is left uncompressed.
        let mut random_pkt = vec![0u8; 12 + 128 * 1024];
        random_pkt[8..12].copy_from_slice(&(GPU_PACKET_FLAG | 1).to_le_bytes());
        let mut state = 0x1234_5678_9ABC_DEF0_u64;
        for byte in &mut random_pkt[12..] {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = state as u8;
        }
        let (random_out, random_compressed) = compress_gpu_packet_with_result(random_pkt.clone());
        assert!(!random_compressed);
        assert_eq!(random_out, random_pkt);

        // Low-gain payload (~25% compressible, ~75% compressed ratio) fails the 60% ratio bar.
        let mut low_gain_pkt = vec![0u8; 12 + 128 * 1024];
        low_gain_pkt[8..12].copy_from_slice(&(GPU_PACKET_FLAG | 1).to_le_bytes());
        let prng_end = 12 + 96 * 1024;
        for byte in &mut low_gain_pkt[12..prng_end] {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            *byte = state as u8;
        }
        let (low_gain_out, low_gain_compressed) =
            compress_gpu_packet_with_result(low_gain_pkt.clone());
        assert!(!low_gain_compressed);
        assert_eq!(low_gain_out, low_gain_pkt);
    }
}
