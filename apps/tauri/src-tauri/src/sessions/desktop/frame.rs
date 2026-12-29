use super::Rect;

const MAX_PIXELS: usize = 8192 * 4320;
const MAX_DAMAGE_REGIONS: usize = 64;

impl Rect {
    fn area(self) -> usize {
        usize::from(self.w) * usize::from(self.h)
    }

    fn bounds(self, other: Self) -> Self {
        let x = self.x.min(other.x);
        let y = self.y.min(other.y);
        Self {
            x,
            y,
            w: (self.x + self.w).max(other.x + other.w) - x,
            h: (self.y + self.h).max(other.y + other.h) - y,
        }
    }
}

#[derive(Default)]
pub(super) struct Damage(Vec<Rect>);

impl Damage {
    pub(super) fn add(&mut self, mut rect: Rect) {
        let mut index = 0;
        while index < self.0.len() {
            let region = self.0[index];
            let merged = rect.bounds(region);
            // Keep sparse changes separate when merging would send more pixels.
            if merged.area() <= rect.area() + region.area() {
                rect = merged;
                self.0.swap_remove(index);
                index = 0;
            } else {
                index += 1;
            }
        }
        self.0.push(rect);
        if self.0.len() > MAX_DAMAGE_REGIONS {
            // Collapse only the pair whose bounding box introduces the fewest extra pixels,
            // avoiding catastrophic full-screen expansion when many sparse tiles arrive.
            let mut best_pair = (0, 1);
            let mut best_waste = usize::MAX;
            let mut best_merged = self.0[0].bounds(self.0[1]);
            for (i, a) in self.0.iter().copied().enumerate() {
                let a_area = a.area();
                for (j, b) in self.0.iter().copied().enumerate().skip(i + 1) {
                    let merged = a.bounds(b);
                    let waste = merged.area().saturating_sub(a_area + b.area());
                    if waste < best_waste {
                        best_waste = waste;
                        best_pair = (i, j);
                        best_merged = merged;
                        if waste == 0 {
                            break;
                        }
                    }
                }
                if best_waste == 0 {
                    break;
                }
            }
            self.0[best_pair.0] = best_merged;
            self.0.swap_remove(best_pair.1);
        }
    }

    pub(super) fn take(&mut self) -> Vec<Rect> {
        std::mem::take(&mut self.0)
    }
}

#[derive(Default)]
pub(crate) struct Frame {
    width: u16,
    height: u16,
    rgba: Vec<u8>,
    dirty: Damage,
    has_image: bool,
}

impl Frame {
    pub(crate) fn dimensions(&self) -> (u16, u16) {
        (self.width, self.height)
    }

    pub(crate) fn resize(&mut self, width: u16, height: u16) -> Result<(), String> {
        let pixels = usize::from(width) * usize::from(height);
        if pixels == 0 || pixels > MAX_PIXELS || width > 8192 || height > 8192 {
            return Err("Remote desktop dimensions are unsupported".into());
        }
        if (self.width, self.height) != (width, height) {
            self.width = width;
            self.height = height;
            self.rgba = vec![0; pixels * 4];
            self.dirty.0.clear();
            self.has_image = false;
        }
        Ok(())
    }

    fn valid(&self, r: Rect) -> bool {
        r.w > 0
            && r.h > 0
            && u32::from(r.x) + u32::from(r.w) <= u32::from(self.width)
            && u32::from(r.y) + u32::from(r.h) <= u32::from(self.height)
    }

    fn offset(&self, x: u16, y: u16) -> usize {
        (usize::from(y) * usize::from(self.width) + usize::from(x)) * 4
    }

    fn damage(&mut self, r: Rect) {
        self.has_image = true;
        self.dirty.add(r);
    }

    pub(crate) fn has_pending_packet(&self, full: bool) -> bool {
        self.has_image && (full || !self.dirty.0.is_empty())
    }

    pub(super) fn patch(&mut self, r: Rect, rgba: &[u8], stride: usize) -> Result<(), String> {
        let len = usize::from(r.w) * 4;
        if !self.valid(r) || stride < len || rgba.len() < stride * (usize::from(r.h) - 1) + len {
            return Err("Invalid remote desktop rectangle".into());
        }
        if r.x == 0 && r.w == self.width && stride == len {
            let total = usize::from(r.h) * len;
            let to = self.offset(0, r.y);
            self.rgba[to..to + total].copy_from_slice(&rgba[..total]);
        } else {
            for row in 0..r.h {
                let from = usize::from(row) * stride;
                let to = self.offset(r.x, r.y + row);
                self.rgba[to..to + len].copy_from_slice(&rgba[from..from + len]);
            }
        }
        self.damage(r);
        Ok(())
    }

    pub(super) fn copy(&mut self, dst: Rect, src: Rect) -> Result<(), String> {
        if !self.valid(dst) || !self.valid(src) || (dst.w, dst.h) != (src.w, src.h) {
            return Err("Invalid remote desktop copy rectangle".into());
        }
        let len = usize::from(src.w) * 4;
        if src.x == 0 && dst.x == 0 && src.w == self.width {
            let from = self.offset(0, src.y);
            let to = self.offset(0, dst.y);
            let total = usize::from(src.h) * len;
            self.rgba.copy_within(from..from + total, to);
        } else {
            for i in 0..src.h {
                let row = if dst.y > src.y { src.h - i - 1 } else { i };
                let from = self.offset(src.x, src.y + row);
                let to = self.offset(dst.x, dst.y + row);
                self.rgba.copy_within(from..from + len, to);
            }
        }
        self.damage(dst);
        Ok(())
    }

    pub(super) fn publish_to(&mut self, published: &mut Self, resized: bool) -> Result<(), String> {
        let regions = self.dirty.take();
        if resized {
            published.width = self.width;
            published.height = self.height;
            published.rgba.clone_from(&self.rgba);
            published.dirty.0.clear();
            published.damage(Rect {
                x: 0,
                y: 0,
                w: self.width,
                h: self.height,
            });
        } else {
            let stride = usize::from(self.width) * 4;
            for region in regions {
                published.patch(
                    region,
                    &self.rgba[self.offset(region.x, region.y)..],
                    stride,
                )?;
            }
        }
        Ok(())
    }

    // Return disjoint tiles so an unchanged part of a native window keeps its GPU image.
    pub(crate) fn take_tiles(&mut self, full: bool) -> Vec<crate::commands::native_desktop::Tile> {
        use crate::commands::native_desktop::{Tile, TILE_SIZE};
        if !self.has_pending_packet(full) {
            return Vec::new();
        }
        let columns = self.width.div_ceil(TILE_SIZE);
        let rows = self.height.div_ceil(TILE_SIZE);
        let mut dirty = vec![full; usize::from(rows * columns)];
        for rect in self.dirty.take() {
            for row in rect.y / TILE_SIZE..(rect.y + rect.h).div_ceil(TILE_SIZE) {
                for col in rect.x / TILE_SIZE..(rect.x + rect.w).div_ceil(TILE_SIZE) {
                    dirty[usize::from(row * columns + col)] = true;
                }
            }
        }
        dirty
            .into_iter()
            .enumerate()
            .filter(|(_, changed)| *changed)
            .map(|(index, _)| {
                let x = index as u16 % columns * TILE_SIZE;
                let y = index as u16 / columns * TILE_SIZE;
                let width = TILE_SIZE.min(self.width - x);
                let height = TILE_SIZE.min(self.height - y);
                let len = usize::from(width) * 4;
                let mut rgba = Vec::with_capacity(len * usize::from(height));
                for line in y..y + height {
                    let offset = self.offset(x, line);
                    rgba.extend_from_slice(&self.rgba[offset..offset + len]);
                }
                Tile {
                    x,
                    y,
                    width,
                    height,
                    rgba,
                }
            })
            .collect()
    }

    pub(crate) fn packet(&mut self, generation: u32, full: bool) -> Vec<u8> {
        if !self.has_image || (!full && self.dirty.0.is_empty()) {
            return Vec::new();
        }
        let full_rect = Rect {
            x: 0,
            y: 0,
            w: self.width,
            h: self.height,
        };
        let mut regions = self.dirty.take();
        let mut payload = regions.iter().map(|r| r.area() * 4 + 8).sum::<usize>();
        let full_payload = full_rect.area() * 4 + 8;
        if full || payload >= full_payload {
            regions.clear();
            regions.push(full_rect);
            payload = full_payload;
        }
        let mut bytes = Vec::with_capacity(12 + payload);
        bytes.extend_from_slice(&generation.to_le_bytes());
        bytes.extend_from_slice(&self.width.to_le_bytes());
        bytes.extend_from_slice(&self.height.to_le_bytes());
        bytes.extend_from_slice(&(regions.len() as u32).to_le_bytes());
        for rect in regions {
            for word in [rect.x, rect.y, rect.w, rect.h] {
                bytes.extend_from_slice(&word.to_le_bytes());
            }
            let len = usize::from(rect.w) * 4;
            if rect.x == 0 && rect.w == self.width {
                let offset = self.offset(0, rect.y);
                let total = usize::from(rect.h) * len;
                bytes.extend_from_slice(&self.rgba[offset..offset + total]);
            } else {
                for row in 0..rect.h {
                    let offset = self.offset(rect.x, rect.y + row);
                    bytes.extend_from_slice(&self.rgba[offset..offset + len]);
                }
            }
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packet_keeps_distant_dirty_regions_separate() {
        let mut frame = Frame::default();
        frame.resize(2560, 1440).unwrap();
        for rect in [
            Rect {
                x: 0,
                y: 0,
                w: 1,
                h: 1,
            },
            Rect {
                x: 2559,
                y: 1439,
                w: 1,
                h: 1,
            },
        ] {
            frame.patch(rect, &[1, 2, 3, 0], 4).unwrap();
        }
        let packet = frame.packet(42, false);
        assert_eq!(&packet[..4], &42_u32.to_le_bytes());
        assert_eq!(&packet[8..12], &2_u32.to_le_bytes());
        assert_eq!(packet.len(), 12 + 2 * (8 + 4));
    }

    #[test]
    fn resizes_and_coalesces_copy_rect_in_delivery_order() {
        let mut frame = Frame::default();
        frame.resize(3, 2).unwrap();
        assert!(frame.packet(0, true).is_empty());

        let top = Rect {
            x: 0,
            y: 0,
            w: 3,
            h: 1,
        };
        frame
            .patch(top, &[1, 2, 3, 0, 4, 5, 6, 0, 7, 8, 9, 0], 12)
            .unwrap();
        frame
            .copy(
                Rect {
                    x: 1,
                    y: 0,
                    w: 2,
                    h: 1,
                },
                Rect { w: 2, ..top },
            )
            .unwrap();
        assert_eq!(
            frame.packet(0, false),
            [
                0, 0, 0, 0, 3, 0, 2, 0, 1, 0, 0, 0, 0, 0, 0, 0, 3, 0, 1, 0, 1, 2, 3, 0, 1, 2, 3, 0,
                4, 5, 6, 0,
            ]
        );
        assert!(frame.packet(0, false).is_empty());
        assert_eq!(frame.packet(0, true).len(), 44);
        assert!(frame.patch(Rect { x: 2, ..top }, &[0; 12], 12).is_err());
        assert!(frame.resize(8192, 8192).is_err());

        frame.resize(4, 1).unwrap();
        assert!(frame.packet(0, true).is_empty());
    }

    #[test]
    fn sparse_updates_past_region_limit_merge_nearest_pair_instead_of_full_screen() {
        let mut frame = Frame::default();
        frame.resize(2560, 1440).unwrap();
        for i in 0..64_u16 {
            frame
                .patch(
                    Rect {
                        x: i * 3,
                        y: (i % 4) * 3,
                        w: 1,
                        h: 1,
                    },
                    &[9, 8, 7, 0],
                    4,
                )
                .unwrap();
        }
        frame
            .patch(
                Rect {
                    x: 2559,
                    y: 1439,
                    w: 1,
                    h: 1,
                },
                &[1, 2, 3, 0],
                4,
            )
            .unwrap();
        assert!(frame.has_pending_packet(false));
        let packet = frame.packet(7, false);
        let region_count = u32::from_le_bytes(packet[8..12].try_into().unwrap());
        assert!(region_count <= 64);
        assert!(packet.len() < 4096);
    }
}

#[test]
fn native_tiles_clip_edges_and_retain_untouched_regions() {
    let mut frame = Frame::default();
    frame.resize(514, 257).unwrap();
    let patch = Rect {
        x: 511,
        y: 256,
        w: 3,
        h: 1,
    };
    frame.patch(patch, &[7; 12], 12).unwrap();
    let tiles = frame.take_tiles(true);
    assert_eq!(tiles.len(), 6);
    assert_eq!(tiles[5].rgba, [7; 8]);
    assert!(frame.take_tiles(false).is_empty());
    frame.patch(patch, &[8; 12], 12).unwrap();
    let changed = frame.take_tiles(false);
    assert_eq!(changed.len(), 2);
    assert_eq!(changed[1].rgba, [8; 8]);
}
