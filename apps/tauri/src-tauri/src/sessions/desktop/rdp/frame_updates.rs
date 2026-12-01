use std::time::Duration;

use ironrdp_pdu::geometry::{InclusiveRectangle, Rectangle};
use ironrdp_session::image::DecodedImage;
use tokio::time::Instant;

use crate::sessions::desktop::{frame::Damage, Rect, Surface};

// shortcut: legacy bitmap updates lack a frame boundary; use the server's frame
// boundary when the negotiated graphics path exposes one.
const QUIET_PERIOD: Duration = Duration::from_millis(16);
const MAX_BATCH_DELAY: Duration = Duration::from_millis(40);

#[derive(Default)]
pub(super) struct FrameUpdates {
    pending: Option<PendingUpdate>,
}

struct PendingUpdate {
    damage: Damage,
    started: Instant,
    last_update: Instant,
}

impl FrameUpdates {
    pub(super) async fn resize(
        &mut self,
        surface: &Surface,
        width: u16,
        height: u16,
    ) -> Result<(), String> {
        self.pending = None;
        surface.lock().await.resize(width, height)
    }

    pub(super) fn queue(&mut self, rect: InclusiveRectangle, image: &DecodedImage, now: Instant) {
        if rect.right >= image.width()
            || rect.bottom >= image.height()
            || rect.left > rect.right
            || rect.top > rect.bottom
        {
            return;
        }
        let batch = self.pending.get_or_insert_with(|| PendingUpdate {
            damage: Damage::default(),
            started: now,
            last_update: now,
        });
        batch.damage.add(Rect {
            x: rect.left,
            y: rect.top,
            w: rect.width(),
            h: rect.height(),
        });
        batch.last_update = now;
    }

    pub(super) fn deadline(&self) -> Option<Instant> {
        self.pending
            .as_ref()
            .map(|batch| (batch.last_update + QUIET_PERIOD).min(batch.started + MAX_BATCH_DELAY))
    }

    pub(super) async fn publish_due(
        &mut self,
        now: Instant,
        surface: &Surface,
        image: &DecodedImage,
    ) -> Result<bool, String> {
        if self.deadline().is_some_and(|deadline| now >= deadline) {
            return self.publish(surface, image).await;
        }
        Ok(false)
    }

    pub(super) async fn publish(
        &mut self,
        surface: &Surface,
        image: &DecodedImage,
    ) -> Result<bool, String> {
        let Some(mut batch) = self.pending.take() else {
            return Ok(false);
        };
        let mut frame = surface.lock().await;
        for rect in batch.damage.take() {
            let source = InclusiveRectangle {
                left: rect.x,
                top: rect.y,
                right: rect.x + rect.w - 1,
                bottom: rect.y + rect.h - 1,
            };
            frame.patch(rect, image.data_for_rect(&source), image.stride())?;
        }
        Ok(true)
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ironrdp_core::encode_vec;
    use ironrdp_graphics::image_processing::PixelFormat;
    use ironrdp_pdu::{
        bitmap::{BitmapData, BitmapUpdateData, Compression},
        fast_path::{
            EncryptionFlags, FastPathHeader, FastPathUpdatePdu, Fragmentation, UpdateCode,
        },
        Action,
    };
    use ironrdp_session::{ActiveStageBuilder, ActiveStageOutput};
    use tokio::sync::Mutex;

    use super::*;
    use crate::sessions::desktop::Frame;

    #[tokio::test]
    async fn separate_graphics_updates_publish_together_after_last_strip() {
        let mut image = DecodedImage::new(PixelFormat::RgbA32, 8, 6);
        let mut stage = ActiveStageBuilder {
            static_channels: Default::default(),
            user_channel_id: 1001,
            io_channel_id: 1003,
            message_channel_id: None,
            share_id: 1,
            compression_type: None,
            enable_server_pointer: false,
            pointer_software_rendering: false,
        }
        .build();
        let surface = Arc::new(Mutex::new(Frame::default()));
        let original = {
            let mut frame = surface.lock().await;
            frame.resize(8, 6).unwrap();
            frame
                .patch(
                    Rect {
                        x: 0,
                        y: 0,
                        w: 8,
                        h: 6,
                    },
                    &[0, 255, 0, 255].repeat(48),
                    8 * 4,
                )
                .unwrap();
            frame.packet(0, true)
        };
        let mut updates = FrameUpdates::default();
        let start = Instant::now();
        let mut receive_strip = |updates: &mut FrameUpdates, top, bgrx: [u8; 4], received| {
            let bitmap_data = bgrx.repeat(8);
            let bitmap = encode_vec(&BitmapUpdateData {
                rectangles: vec![BitmapData {
                    rectangle: InclusiveRectangle {
                        left: 2,
                        top,
                        right: 5,
                        bottom: top + 1,
                    },
                    width: 4,
                    height: 2,
                    bits_per_pixel: 32,
                    compression_flags: Compression::empty(),
                    compressed_data_header: None,
                    bitmap_data: &bitmap_data,
                }],
            })
            .unwrap();
            let update = encode_vec(&FastPathUpdatePdu {
                fragmentation: Fragmentation::Single,
                update_code: UpdateCode::Bitmap,
                compression_flags: None,
                compression_type: None,
                data: &bitmap,
            })
            .unwrap();
            let mut pdu =
                encode_vec(&FastPathHeader::new(EncryptionFlags::empty(), update.len())).unwrap();
            pdu.extend(update);
            for output in stage
                .process(&mut image, Action::FastPath, &pdu, None)
                .unwrap()
            {
                if let ActiveStageOutput::GraphicsUpdate(rect) = output {
                    updates.queue(rect, &image, received);
                }
            }
        };

        receive_strip(&mut updates, 1, [0, 0, 255, 0], start);
        assert_eq!(surface.lock().await.packet(0, true), original);

        let second = start + Duration::from_millis(10);
        receive_strip(&mut updates, 3, [255, 0, 0, 0], second);
        let poll = start + QUIET_PERIOD;
        assert!(!updates.publish_due(poll, &surface, &image).await.unwrap());
        assert!(surface.lock().await.packet(0, false).is_empty());

        assert!(updates
            .publish_due(second + QUIET_PERIOD, &surface, &image)
            .await
            .unwrap());
        let packet = surface.lock().await.packet(0, false);
        assert_eq!(
            &packet[4..20],
            &[8, 0, 6, 0, 1, 0, 0, 0, 2, 0, 1, 0, 4, 0, 4, 0]
        );
        assert_eq!(&packet[20..52], &[255, 0, 0, 255].repeat(8));
        assert_eq!(&packet[52..], &[0, 0, 255, 255].repeat(8));
        assert!(updates.deadline().is_none());
        assert!(surface.lock().await.packet(0, false).is_empty());
    }

    #[tokio::test]
    async fn desktop_resize_discards_pending_damage_from_the_old_image() {
        let mut updates = FrameUpdates::default();
        let surface = Arc::new(Mutex::new(Frame::default()));
        updates.resize(&surface, 8, 6).await.unwrap();
        let old_image = DecodedImage::new(PixelFormat::RgbA32, 8, 6);
        updates.queue(
            InclusiveRectangle {
                left: 0,
                top: 0,
                right: 7,
                bottom: 5,
            },
            &old_image,
            Instant::now(),
        );

        updates.resize(&surface, 4, 3).await.unwrap();
        assert!(updates.deadline().is_none());
        let image = DecodedImage::new(PixelFormat::RgbA32, 4, 3);
        assert!(!updates.publish(&surface, &image).await.unwrap());
        assert!(surface.lock().await.packet(0, true).is_empty());

        updates.queue(
            InclusiveRectangle {
                left: 0,
                top: 0,
                right: 3,
                bottom: 2,
            },
            &image,
            Instant::now(),
        );
        assert!(updates.publish(&surface, &image).await.unwrap());
        assert_eq!(&surface.lock().await.packet(0, false)[4..8], &[4, 0, 3, 0]);
    }

    #[tokio::test]
    async fn continuous_updates_publish_at_the_maximum_delay() {
        let image = DecodedImage::new(PixelFormat::RgbA32, 8, 6);
        let surface = Arc::new(Mutex::new(Frame::default()));
        surface.lock().await.resize(8, 6).unwrap();
        let mut updates = FrameUpdates::default();
        let start = Instant::now();
        for row in 0..4_u16 {
            let now = start + Duration::from_millis(u64::from(row) * 10);
            updates.queue(
                InclusiveRectangle {
                    left: 0,
                    top: row,
                    right: 7,
                    bottom: row,
                },
                &image,
                now,
            );
            assert!(!updates.publish_due(now, &surface, &image).await.unwrap());
        }
        let deadline = start + MAX_BATCH_DELAY;
        assert_eq!(updates.deadline(), Some(deadline));
        assert!(updates
            .publish_due(deadline, &surface, &image)
            .await
            .unwrap());
        assert_eq!(
            &surface.lock().await.packet(0, false)[4..20],
            &[8, 0, 6, 0, 1, 0, 0, 0, 0, 0, 0, 0, 8, 0, 4, 0]
        );
    }
}
