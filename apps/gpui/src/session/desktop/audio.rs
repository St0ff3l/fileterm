use super::*;
use rodio::{OutputStreamBuilder, Sink, buffer::SamplesBuffer};
use std::sync::atomic::{AtomicU8, Ordering};

#[derive(Default)]
pub(super) struct Audio {
    volume: Arc<AtomicU8>,
    worker: Option<Task<()>>,
}
fn decode(data: &[u8]) -> Option<(u16, u32, Vec<f32>)> {
    let header = data.get(..8)?;
    let rate = u32::from_le_bytes(header[..4].try_into().ok()?);
    let channels = u16::from_le_bytes(header[4..6].try_into().ok()?);
    if !(1..=2).contains(&channels) || !(8000..=192000).contains(&rate) {
        return None;
    }
    let frame = channels as usize * 2;
    let len = (data.len() - 8) / frame * frame;
    if len == 0 {
        return None;
    }
    let pcm = data[8..8 + len]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| i16::from_le_bytes([pair[0], pair[1]]) as f32 / 32768.)
        .collect();
    Some((channels, rate, pcm))
}
impl Audio {
    pub fn gain(&self, o: &Options) {
        self.volume
            .store(if o.muted { 0 } else { o.volume }, Ordering::Relaxed);
    }
    pub fn start(&mut self, surface: Surface, cx: &mut Context<Workspace>) {
        let (tx, rx) = std::sync::mpsc::sync_channel::<Vec<u8>>(8);
        let volume = self.volume.clone();
        // Device creation and playback stay off the UI thread. Closing the view drops the sender.
        let device = std::thread::Builder::new()
            .name("rdp-audio".into())
            .spawn(move || {
                let mut player = None;
                while let Ok(packet) = rx.recv() {
                    let Some((channels, rate, pcm)) = decode(&packet) else {
                        continue;
                    };
                    if player.is_none() {
                        let Ok(mut stream) = OutputStreamBuilder::open_default_stream() else {
                            return;
                        };
                        stream.log_on_drop(false);
                        let sink = Sink::connect_new(stream.mixer());
                        player = Some((stream, sink));
                    }
                    if let Some((_, sink)) = &player {
                        sink.set_volume(volume.load(Ordering::Relaxed) as f32 / 100.);
                        let max_chunks = (rate as usize * channels as usize / 4 / pcm.len()).max(1);
                        if sink.len() < max_chunks {
                            sink.append(SamplesBuffer::new(channels, rate, pcm));
                        }
                    }
                }
            });
        if device.is_err() {
            return;
        }
        self.worker = Some(cx.spawn(async move |view, cx| {
            while let Some(packet) = surface.next_audio().await {
                if let Err(std::sync::mpsc::TrySendError::Disconnected(_)) = tx.try_send(packet) {
                    let _ = view.update(cx, |ws, cx| {
                        ws.show_error(
                            tr(
                                ws.zh,
                                "无法打开音频输出设备。",
                                "Cannot open the audio output device.",
                            )
                            .into(),
                            cx,
                        )
                    });
                    break;
                }
            }
        }));
    }
}
#[cfg(test)]
mod tests {
    use super::decode;
    #[test]
    fn validates_pcm_and_only_decodes_complete_frames() {
        let packet = [128, 187, 0, 0, 2, 0, 0, 0, 0, 128, 0, 64, 7];
        let (channels, rate, samples) = decode(&packet).unwrap();
        assert_eq!((channels, rate), (2, 48000));
        assert_eq!(samples, [-1., 0.5]);
        assert!(decode(&packet[..11]).is_none());
        assert!(decode(&[0; 12]).is_none());
    }
}
