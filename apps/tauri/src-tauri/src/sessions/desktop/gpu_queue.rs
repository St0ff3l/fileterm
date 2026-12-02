use std::{
    collections::VecDeque,
    sync::{Arc, Mutex, MutexGuard},
};

pub(crate) const GPU_PACKET_FLAG: u32 = 0x8000_0000;
pub(crate) const GPU_MORE_PENDING_FLAG: u32 = 0x4000_0000;
const GPU_OP_COUNT_MASK: u32 = 0x3FFF_FFFF;
pub(crate) const MAX_IN_FLIGHT_GPU_FRAMES: usize = 6;
const MAX_BACKPRESSURED_GPU_BYTES: usize = 16 * 1024 * 1024;
const MAX_QUEUED_GPU_BYTES: usize = 32 * 1024 * 1024;

pub(crate) type SharedGpuQueue = Arc<Mutex<GpuQueue>>;

pub(crate) fn lock_gpu_queue(queue: &SharedGpuQueue) -> MutexGuard<'_, GpuQueue> {
    queue.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Default)]
pub(crate) struct GpuQueue {
    active: bool,
    width: u16,
    height: u16,
    frames: VecDeque<(u32, Vec<u8>)>,
    total_bytes: usize,
}

impl GpuQueue {
    pub(crate) fn push_frame(&mut self, width: u16, height: u16, op_count: u32, ops: Vec<u8>) {
        self.active = true;
        self.width = width;
        self.height = height;
        if op_count == 0 || ops.is_empty() {
            return;
        }
        if self.total_bytes.saturating_add(ops.len()) > MAX_QUEUED_GPU_BYTES {
            // Bounds unbounded growth from a misbehaving peer; backpressure stops normal flow earlier.
            return;
        }
        self.total_bytes += ops.len();
        self.frames.push_back((op_count, ops));
    }

    pub(crate) fn is_active(&self) -> bool {
        self.active
    }

    pub(crate) fn has_pending(&self) -> bool {
        !self.frames.is_empty()
    }

    pub(crate) fn is_backpressured(&self) -> bool {
        self.frames.len() >= MAX_IN_FLIGHT_GPU_FRAMES
            || self.total_bytes >= MAX_BACKPRESSURED_GPU_BYTES
    }

    pub(crate) fn queued_bytes(&self) -> usize {
        self.total_bytes
    }

    pub(crate) fn take_packet(&mut self, generation: u32) -> Vec<u8> {
        if self.frames.is_empty() {
            return Vec::new();
        }
        if self.frames.len() <= 2 {
            let Some((op_count, ops)) = self.frames.pop_front() else {
                return Vec::new();
            };
            self.total_bytes = self.total_bytes.saturating_sub(ops.len());
            let more = !self.frames.is_empty();
            let flags = GPU_PACKET_FLAG
                | if more { GPU_MORE_PENDING_FLAG } else { 0 }
                | op_count.min(GPU_OP_COUNT_MASK);
            let mut packet = Vec::with_capacity(12 + ops.len());
            packet.extend_from_slice(&generation.to_le_bytes());
            packet.extend_from_slice(&self.width.to_le_bytes());
            packet.extend_from_slice(&self.height.to_le_bytes());
            packet.extend_from_slice(&flags.to_le_bytes());
            packet.extend_from_slice(&ops);
            return packet;
        }
        let mut total_ops = 0u32;
        for (op_count, _) in &self.frames {
            total_ops = total_ops
                .saturating_add(*op_count)
                .min(GPU_OP_COUNT_MASK);
        }
        let mut packet = Vec::with_capacity(12 + self.total_bytes);
        packet.extend_from_slice(&generation.to_le_bytes());
        packet.extend_from_slice(&self.width.to_le_bytes());
        packet.extend_from_slice(&self.height.to_le_bytes());
        packet.extend_from_slice(&(GPU_PACKET_FLAG | total_ops).to_le_bytes());
        while let Some((_, ops)) = self.frames.pop_front() {
            packet.extend_from_slice(&ops);
        }
        self.total_bytes = 0;
        packet
    }
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(header_ops & GPU_OP_COUNT_MASK, (MAX_IN_FLIGHT_GPU_FRAMES as u32) * 2);
        assert_eq!(&packet[12..], &[0, 9, 1, 9, 2, 9, 3, 9, 4, 9, 5, 9]);
    }

    #[test]
    fn gpu_queue_delivers_shallow_bursts_one_by_one_with_more_flag() {
        let mut queue = GpuQueue::default();
        queue.push_frame(1920, 1080, 3, vec![1, 2]);
        queue.push_frame(1920, 1080, 4, vec![3, 4]);

        let first = queue.take_packet(7);
        assert!(queue.has_pending());
        let first_header = u32::from_le_bytes(first[8..12].try_into().unwrap());
        assert_ne!(first_header & GPU_PACKET_FLAG, 0);
        assert_ne!(first_header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(first_header & GPU_OP_COUNT_MASK, 3);
        assert_eq!(&first[12..], &[1, 2]);

        let second = queue.take_packet(7);
        assert!(!queue.has_pending());
        let second_header = u32::from_le_bytes(second[8..12].try_into().unwrap());
        assert_ne!(second_header & GPU_PACKET_FLAG, 0);
        assert_eq!(second_header & GPU_MORE_PENDING_FLAG, 0);
        assert_eq!(second_header & GPU_OP_COUNT_MASK, 4);
        assert_eq!(&second[12..], &[3, 4]);
    }
}
