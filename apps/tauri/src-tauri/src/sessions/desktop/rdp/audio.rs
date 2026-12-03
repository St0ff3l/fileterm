use std::{
    collections::VecDeque,
    sync::{Arc, Mutex},
};

use ironrdp_core::{impl_as_any, WriteCursor};
use ironrdp_dvc::{DvcClientProcessor, DvcEncode, DvcMessage, DvcProcessor};
use ironrdp_pdu::{gcc::ChannelName, pdu_other_err, PduResult};
use ironrdp_svc::{SvcClientProcessor, SvcMessage, SvcProcessor};
use tokio::sync::Notify;

const MAX_AUDIO_CHUNKS: usize = 16;
const HEADER_SIZE: usize = 4;

const SNDC_CLOSE: u8 = 0x01;
const SNDC_WAVE: u8 = 0x02;
const SNDC_SETVOLUME: u8 = 0x03;
const SNDC_SETPITCH: u8 = 0x04;
const SNDC_WAVECONFIRM: u8 = 0x05;
const SNDC_TRAINING: u8 = 0x06;
const SNDC_FORMATS: u8 = 0x07;
const SNDC_QUALITYMODE: u8 = 0x0C;
const SNDC_WAVE2: u8 = 0x0D;

const WAVE_FORMAT_PCM: u16 = 1;
const TSSNDCAPS_ALIVE: u32 = 0x0000_0001;
const TSSNDCAPS_VOLUME: u32 = 0x0000_0002;
const HIGH_QUALITY: u16 = 0x0002;

pub(crate) type SharedAudioQueue = Arc<Mutex<AudioQueue>>;

#[derive(Debug, Clone)]
pub(crate) struct AudioChunk {
    pub sample_rate: u32,
    pub channels: u16,
    pub pcm: Vec<u8>,
}

#[derive(Debug, Default)]
pub(crate) struct AudioQueue {
    chunks: VecDeque<AudioChunk>,
    generation: u32,
}

impl AudioQueue {
    pub(crate) fn has_pending(&self) -> bool {
        !self.chunks.is_empty()
    }

    pub(crate) fn push(&mut self, chunk: AudioChunk) {
        if chunk.pcm.is_empty() {
            return;
        }
        while self.chunks.len() >= MAX_AUDIO_CHUNKS {
            self.chunks.pop_front();
        }
        self.chunks.push_back(chunk);
    }

    pub(crate) fn take_packet(&mut self, generation: u32) -> Vec<u8> {
        self.generation = generation;
        let Some(chunk) = self.chunks.pop_front() else {
            return Vec::new();
        };
        let mut out = Vec::with_capacity(8 + chunk.pcm.len());
        out.extend_from_slice(&chunk.sample_rate.to_le_bytes());
        out.extend_from_slice(&chunk.channels.to_le_bytes());
        out.extend_from_slice(&0_u16.to_le_bytes());
        out.extend_from_slice(&chunk.pcm);
        out
    }
}

pub(crate) fn lock_audio_queue(queue: &SharedAudioQueue) -> std::sync::MutexGuard<'_, AudioQueue> {
    queue.lock().unwrap_or_else(|poison| poison.into_inner())
}

#[derive(Debug, Clone)]
struct AudioFormatRecord {
    channels: u16,
    samples_per_sec: u32,
    raw: Vec<u8>,
}

#[derive(Debug)]
struct PendingWave {
    timestamp: u16,
    format_no: usize,
    block_no: u8,
    head: [u8; 4],
}

#[derive(Debug)]
struct RdpsndCore {
    queue: SharedAudioQueue,
    ready: Arc<Notify>,
    formats: Vec<AudioFormatRecord>,
    pending_wave: Option<PendingWave>,
}

impl RdpsndCore {
    fn new(queue: SharedAudioQueue, ready: Arc<Notify>) -> Self {
        Self {
            queue,
            ready,
            formats: Vec::new(),
            pending_wave: None,
        }
    }

    fn process(&mut self, payload: &[u8]) -> PduResult<Vec<Vec<u8>>> {
        if let Some(pending) = self.pending_wave.take() {
            self.push_wave_data(&pending, payload);
            return Ok(vec![encode_wave_confirm(
                pending.timestamp,
                pending.block_no,
            )]);
        }
        if payload.len() < HEADER_SIZE {
            return Err(pdu_other_err!("RDPSND PDU shorter than 4 bytes"));
        }
        let msg_type = payload[0];
        let body_size = usize::from(u16::from_le_bytes([payload[2], payload[3]]));
        let body_end = HEADER_SIZE.saturating_add(body_size).min(payload.len());
        let body = &payload[HEADER_SIZE..body_end];

        match msg_type {
            SNDC_FORMATS => self.handle_formats(body),
            SNDC_TRAINING => Ok(handle_training(body)),
            SNDC_WAVE => {
                self.handle_wave_header(body);
                Ok(Vec::new())
            }
            SNDC_WAVE2 => Ok(self.handle_wave2(body)),
            SNDC_CLOSE => {
                self.pending_wave = None;
                Ok(Vec::new())
            }
            SNDC_SETVOLUME | SNDC_SETPITCH => Ok(Vec::new()),
            _ => Ok(Vec::new()),
        }
    }

    fn handle_formats(&mut self, body: &[u8]) -> PduResult<Vec<Vec<u8>>> {
        if body.len() < 20 {
            return Err(pdu_other_err!("RDPSND server formats PDU too short"));
        }
        // MS-RDPEA 2.2.2.1: dwFlags(4), dwVolume(4), dwPitch(4), wDGramPort(2),
        // wNumberOfFormats(2) @14..16, cLastBlockConfirmed(1) @16, wVersion(2) @17..19, bPad(1) @19
        let count = usize::from(u16::from_le_bytes([body[14], body[15]]));
        let version = u16::from_le_bytes([body[17], body[18]]);
        let mut cursor = 20_usize;
        self.formats.clear();

        for _ in 0..count {
            if cursor + 18 > body.len() {
                break;
            }
            let format_tag = u16::from_le_bytes([body[cursor], body[cursor + 1]]);
            let channels = u16::from_le_bytes([body[cursor + 2], body[cursor + 3]]);
            let samples_per_sec = u32::from_le_bytes([
                body[cursor + 4],
                body[cursor + 5],
                body[cursor + 6],
                body[cursor + 7],
            ]);
            let bits_per_sample = u16::from_le_bytes([body[cursor + 14], body[cursor + 15]]);
            let extra_size =
                usize::from(u16::from_le_bytes([body[cursor + 16], body[cursor + 17]]));
            let record_end = cursor.saturating_add(18).saturating_add(extra_size);
            if record_end > body.len() {
                break;
            }
            if format_tag == WAVE_FORMAT_PCM
                && bits_per_sample == 16
                && (1..=2).contains(&channels)
                && (8_000..=96_000).contains(&samples_per_sec)
            {
                self.formats.push(AudioFormatRecord {
                    channels,
                    samples_per_sec,
                    raw: body[cursor..record_end].to_vec(),
                });
            }
            cursor = record_end;
        }

        let mut format_bytes = Vec::new();
        for format in &self.formats {
            format_bytes.extend_from_slice(&format.raw);
        }
        let mut response_body = Vec::with_capacity(20 + format_bytes.len());
        response_body.extend_from_slice(&(TSSNDCAPS_ALIVE | TSSNDCAPS_VOLUME).to_le_bytes());
        response_body.extend_from_slice(&0xFFFF_FFFF_u32.to_le_bytes());
        response_body.extend_from_slice(&0_u32.to_le_bytes());
        response_body.extend_from_slice(&0_u16.to_le_bytes()); // wDGramPort
        response_body.extend_from_slice(&(self.formats.len() as u16).to_le_bytes()); // wNumberOfFormats
        response_body.push(0); // cLastBlockConfirmed
        response_body.extend_from_slice(&version.min(6).to_le_bytes()); // wVersion
        response_body.push(0); // bPad
        response_body.extend_from_slice(&format_bytes);

        let mut replies = vec![encode_pdu(SNDC_FORMATS, &response_body)];
        if version >= 6 {
            let mut quality = Vec::with_capacity(4);
            quality.extend_from_slice(&HIGH_QUALITY.to_le_bytes());
            quality.extend_from_slice(&0_u16.to_le_bytes());
            replies.push(encode_pdu(SNDC_QUALITYMODE, &quality));
        }
        Ok(replies)
    }

    fn handle_wave_header(&mut self, body: &[u8]) {
        if body.len() < 12 {
            return;
        }
        let timestamp = u16::from_le_bytes([body[0], body[1]]);
        let format_no = usize::from(u16::from_le_bytes([body[2], body[3]]));
        let block_no = body[4];
        let mut head = [0_u8; 4];
        head.copy_from_slice(&body[8..12]);
        self.pending_wave = Some(PendingWave {
            timestamp,
            format_no,
            block_no,
            head,
        });
    }

    fn push_wave_data(&self, pending: &PendingWave, payload: &[u8]) {
        let Some(format) = self.formats.get(pending.format_no) else {
            return;
        };
        let rest = if payload.len() >= 4 {
            &payload[4..]
        } else {
            &[]
        };
        let mut pcm = Vec::with_capacity(4 + rest.len());
        pcm.extend_from_slice(&pending.head);
        pcm.extend_from_slice(rest);
        lock_audio_queue(&self.queue).push(AudioChunk {
            sample_rate: format.samples_per_sec,
            channels: format.channels,
            pcm,
        });
        self.ready.notify_one();
    }

    fn handle_wave2(&self, body: &[u8]) -> Vec<Vec<u8>> {
        if body.len() < 12 {
            return Vec::new();
        }
        let timestamp = u16::from_le_bytes([body[0], body[1]]);
        let format_no = usize::from(u16::from_le_bytes([body[2], body[3]]));
        let block_no = body[4];
        if let Some(format) = self.formats.get(format_no) {
            let pcm = body[12..].to_vec();
            if !pcm.is_empty() {
                lock_audio_queue(&self.queue).push(AudioChunk {
                    sample_rate: format.samples_per_sec,
                    channels: format.channels,
                    pcm,
                });
                self.ready.notify_one();
            }
        }
        vec![encode_wave_confirm(timestamp, block_no)]
    }
}

fn handle_training(body: &[u8]) -> Vec<Vec<u8>> {
    if body.len() < 4 {
        return Vec::new();
    }
    let mut reply = Vec::with_capacity(4);
    reply.extend_from_slice(&body[0..2]);
    reply.extend_from_slice(&0_u16.to_le_bytes());
    vec![encode_pdu(SNDC_TRAINING, &reply)]
}

fn encode_wave_confirm(timestamp: u16, block_no: u8) -> Vec<u8> {
    let mut body = Vec::with_capacity(4);
    body.extend_from_slice(&timestamp.to_le_bytes());
    body.push(block_no);
    body.push(0);
    encode_pdu(SNDC_WAVECONFIRM, &body)
}

fn encode_pdu(msg_type: u8, body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(HEADER_SIZE + body.len());
    out.push(msg_type);
    out.push(0);
    out.extend_from_slice(&(body.len() as u16).to_le_bytes());
    out.extend_from_slice(body);
    out
}

struct RawDvcPdu(Vec<u8>);

impl ironrdp_core::Encode for RawDvcPdu {
    fn encode(&self, dst: &mut WriteCursor<'_>) -> ironrdp_core::EncodeResult<()> {
        ironrdp_core::ensure_size!(in: dst, size: self.0.len());
        dst.write_slice(&self.0);
        Ok(())
    }

    fn name(&self) -> &'static str {
        "RdpsndDvcPdu"
    }

    fn size(&self) -> usize {
        self.0.len()
    }
}

impl DvcEncode for RawDvcPdu {}

pub(super) struct AudioPlaybackDvcClient {
    core: RdpsndCore,
}

impl AudioPlaybackDvcClient {
    pub(super) fn new(queue: SharedAudioQueue, ready: Arc<Notify>) -> Self {
        Self {
            core: RdpsndCore::new(queue, ready),
        }
    }
}

impl_as_any!(AudioPlaybackDvcClient);

impl DvcProcessor for AudioPlaybackDvcClient {
    fn channel_name(&self) -> &str {
        "AUDIO_PLAYBACK_DVC"
    }

    fn start(&mut self, _channel_id: u32) -> PduResult<Vec<DvcMessage>> {
        Ok(Vec::new())
    }

    fn process(&mut self, _channel_id: u32, payload: &[u8]) -> PduResult<Vec<DvcMessage>> {
        let replies = self.core.process(payload)?;
        Ok(replies
            .into_iter()
            .map(|bytes| Box::new(RawDvcPdu(bytes)) as DvcMessage)
            .collect())
    }
}

impl DvcClientProcessor for AudioPlaybackDvcClient {}

#[derive(Debug)]
pub(super) struct RdpsndSvcClient {
    core: RdpsndCore,
}

impl RdpsndSvcClient {
    pub(super) fn new(queue: SharedAudioQueue, ready: Arc<Notify>) -> Self {
        Self {
            core: RdpsndCore::new(queue, ready),
        }
    }
}

impl_as_any!(RdpsndSvcClient);

impl SvcProcessor for RdpsndSvcClient {
    fn channel_name(&self) -> ChannelName {
        ChannelName::from_static(b"rdpsnd\0\0")
    }

    fn process(&mut self, payload: &[u8]) -> PduResult<Vec<SvcMessage>> {
        let replies = self.core.process(payload)?;
        Ok(replies.into_iter().map(SvcMessage::from).collect())
    }
}

impl SvcClientProcessor for RdpsndSvcClient {}

#[cfg(test)]
mod tests {
    use super::*;

    fn pcm_format_record(channels: u16, sample_rate: u32) -> Vec<u8> {
        let mut rec = Vec::with_capacity(18);
        rec.extend_from_slice(&WAVE_FORMAT_PCM.to_le_bytes());
        rec.extend_from_slice(&channels.to_le_bytes());
        rec.extend_from_slice(&sample_rate.to_le_bytes());
        let block_align = channels * 2;
        let avg_bytes = sample_rate * u32::from(block_align);
        rec.extend_from_slice(&avg_bytes.to_le_bytes());
        rec.extend_from_slice(&block_align.to_le_bytes());
        rec.extend_from_slice(&16_u16.to_le_bytes());
        rec.extend_from_slice(&0_u16.to_le_bytes());
        rec
    }

    #[test]
    fn negotiates_pcm_formats_and_decodes_wave_and_wave2() {
        let queue = SharedAudioQueue::default();
        let ready = Arc::new(Notify::new());
        let mut core = RdpsndCore::new(queue.clone(), ready);

        let mut server_formats = vec![0_u8; 20];
        server_formats[14..16].copy_from_slice(&2_u16.to_le_bytes());
        server_formats[17..19].copy_from_slice(&6_u16.to_le_bytes());
        server_formats.extend_from_slice(&pcm_format_record(2, 48_000));
        // Non-PCM format should be filtered out.
        let mut adpcm = pcm_format_record(2, 44_100);
        adpcm[0..2].copy_from_slice(&2_u16.to_le_bytes());
        server_formats.extend_from_slice(&adpcm);

        let replies = core
            .process(&encode_pdu(SNDC_FORMATS, &server_formats))
            .unwrap();
        assert_eq!(replies.len(), 2);
        assert_eq!(replies[0][0], SNDC_FORMATS);
        assert_eq!(replies[1][0], SNDC_QUALITYMODE);
        assert_eq!(core.formats.len(), 1);

        let mut wave_header = vec![0_u8; 12];
        wave_header[0..2].copy_from_slice(&123_u16.to_le_bytes());
        wave_header[2..4].copy_from_slice(&0_u16.to_le_bytes());
        wave_header[4] = 7;
        wave_header[8..12].copy_from_slice(&[1, 2, 3, 4]);
        assert!(core
            .process(&encode_pdu(SNDC_WAVE, &wave_header))
            .unwrap()
            .is_empty());

        let confirm = core.process(&[0, 0, 0, 0, 5, 6, 7, 8]).unwrap();
        assert_eq!(confirm.len(), 1);
        assert_eq!(confirm[0][0], SNDC_WAVECONFIRM);

        let packet = lock_audio_queue(&queue).take_packet(1);
        assert_eq!(u32::from_le_bytes(packet[0..4].try_into().unwrap()), 48_000);
        assert_eq!(u16::from_le_bytes(packet[4..6].try_into().unwrap()), 2);
        assert_eq!(&packet[8..], &[1, 2, 3, 4, 5, 6, 7, 8]);

        let mut wave2 = vec![0_u8; 16];
        wave2[0..2].copy_from_slice(&200_u16.to_le_bytes());
        wave2[4] = 9;
        wave2[12..16].copy_from_slice(&[9, 10, 11, 12]);
        let confirm2 = core.process(&encode_pdu(SNDC_WAVE2, &wave2)).unwrap();
        assert_eq!(confirm2[0][0], SNDC_WAVECONFIRM);
        let packet2 = lock_audio_queue(&queue).take_packet(1);
        assert_eq!(&packet2[8..], &[9, 10, 11, 12]);
    }

    #[test]
    fn audio_queue_drops_oldest_when_full() {
        let mut queue = AudioQueue::default();
        for idx in 0..20_u8 {
            queue.push(AudioChunk {
                sample_rate: 44_100,
                channels: 2,
                pcm: vec![idx; 4],
            });
        }
        let first = queue.take_packet(1);
        assert_eq!(&first[8..], &[4, 4, 4, 4]);
    }
}
