use super::Rect;

const MAX_PIXELS: usize = 3840 * 2160;

#[derive(Default)]
pub(crate) struct Frame {
    width: u16,
    height: u16,
    rgba: Vec<u8>,
    dirty: Option<Rect>,
    has_image: bool,
}

impl Frame {
    pub(crate) fn resize(&mut self, width: u16, height: u16) -> Result<(), String> {
        let pixels = usize::from(width) * usize::from(height);
        if pixels == 0 || pixels > MAX_PIXELS || width > 8192 || height > 8192 {
            return Err("Remote desktop dimensions are unsupported".into());
        }
        if (self.width, self.height) != (width, height) {
            self.width = width;
            self.height = height;
            self.rgba = vec![0; pixels * 4];
            self.dirty = None;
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
        self.dirty = Some(match self.dirty {
            None => r,
            Some(d) => {
                let x = d.x.min(r.x);
                let y = d.y.min(r.y);
                Rect {
                    x,
                    y,
                    w: (d.x + d.w).max(r.x + r.w) - x,
                    h: (d.y + d.h).max(r.y + r.h) - y,
                }
            }
        });
    }

    pub(super) fn patch(&mut self, r: Rect, rgba: &[u8], stride: usize) -> Result<(), String> {
        let len = usize::from(r.w) * 4;
        if !self.valid(r) || stride < len || rgba.len() < stride * (usize::from(r.h) - 1) + len {
            return Err("Invalid remote desktop rectangle".into());
        }
        for row in 0..r.h {
            let from = usize::from(row) * stride;
            let to = self.offset(r.x, r.y + row);
            self.rgba[to..to + len].copy_from_slice(&rgba[from..from + len]);
        }
        self.damage(r);
        Ok(())
    }

    pub(super) fn copy(&mut self, dst: Rect, src: Rect) -> Result<(), String> {
        if !self.valid(dst) || !self.valid(src) || (dst.w, dst.h) != (src.w, src.h) {
            return Err("Invalid remote desktop copy rectangle".into());
        }
        let len = usize::from(src.w) * 4;
        for i in 0..src.h {
            let row = if dst.y > src.y { src.h - i - 1 } else { i };
            let from = self.offset(src.x, src.y + row);
            let to = self.offset(dst.x, dst.y + row);
            self.rgba.copy_within(from..from + len, to);
        }
        self.damage(dst);
        Ok(())
    }

    pub(crate) fn packet(&mut self, full: bool) -> Vec<u8> {
        if !self.has_image {
            return Vec::new();
        }
        let r = if full {
            self.dirty = None;
            Rect {
                x: 0,
                y: 0,
                w: self.width,
                h: self.height,
            }
        } else {
            let Some(rect) = self.dirty.take() else {
                return Vec::new();
            };
            rect
        };
        let len = usize::from(r.w) * 4;
        let mut bytes = Vec::with_capacity(12 + len * usize::from(r.h));
        for word in [self.width, self.height, r.x, r.y, r.w, r.h] {
            bytes.extend_from_slice(&word.to_le_bytes());
        }
        for row in 0..r.h {
            let from = self.offset(r.x, r.y + row);
            bytes.extend_from_slice(&self.rgba[from..from + len]);
            let start = bytes.len() - len;
            for alpha in bytes[start..].iter_mut().skip(3).step_by(4) {
                *alpha = 255;
            }
        }
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resizes_and_coalesces_copy_rect_in_delivery_order() {
        let mut frame = Frame::default();
        frame.resize(3, 2).unwrap();
        assert!(frame.packet(true).is_empty());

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
            frame.packet(false),
            [3, 0, 2, 0, 0, 0, 0, 0, 3, 0, 1, 0, 1, 2, 3, 255, 1, 2, 3, 255, 4, 5, 6, 255,]
        );
        assert!(frame.packet(false).is_empty());
        assert_eq!(frame.packet(true).len(), 36);
        assert!(frame.patch(Rect { x: 2, ..top }, &[0; 12], 12).is_err());
        assert!(frame.resize(8192, 8192).is_err());

        frame.resize(4, 1).unwrap();
        assert!(frame.packet(true).is_empty());
    }
}
