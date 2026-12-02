use std::collections::BTreeSet;

use ironrdp_egfx::pdu::WireToSurface2Pdu;
use ironrdp_graphics::{
    progressive::{TILE_BYTES_PER_PIXEL, TILE_DIM},
    rectangle_processing::Region,
    rfx,
};
use ironrdp_pdu::{geometry::InclusiveRectangle, pdu_other_err, PduResult};

use super::super::egfx_wire::crop_rgba_rect;
use super::EgfxPassthroughClient;

const MAX_RFX_CLIPPING_WORK: usize = 1 << 20;

impl EgfxPassthroughClient {
    pub(super) fn decode_remotefx(
        &mut self,
        surface_id: u16,
        dest_rect: &ironrdp_pdu::geometry::ExclusiveRectangle,
        bitmap_data: &[u8],
        surface_w: u16,
        surface_h: u16,
    ) -> PduResult<()> {
        let message = self
            .rfx_decoder
            .parse(bitmap_data)
            .map_err(|e| pdu_other_err!("RemoteFX decode", source: e))?;
        let bound_right = u32::from(dest_rect.right.min(surface_w));
        let bound_bottom = u32::from(dest_rect.bottom.min(surface_h));
        let clip = |left: u32, top: u32, width: u32, height: u32| {
            let right = left.saturating_add(width).min(bound_right);
            let bottom = top.saturating_add(height).min(bound_bottom);
            (left < right && top < bottom).then(|| InclusiveRectangle {
                left: left as u16,
                top: top as u16,
                right: (right - 1) as u16,
                bottom: (bottom - 1) as u16,
            })
        };
        let origin_x = u32::from(dest_rect.left);
        let origin_y = u32::from(dest_rect.top);
        let mut work = 0usize;
        let mut regions = Vec::with_capacity(message.frames.len());
        for frame in &message.frames {
            let mut region = Region::new();
            let rects: Vec<InclusiveRectangle> = if frame.rectangles.is_empty() {
                clip(origin_x, origin_y, u32::MAX, u32::MAX)
                    .into_iter()
                    .collect()
            } else {
                frame
                    .rectangles
                    .iter()
                    .filter_map(|r| {
                        clip(
                            origin_x + u32::from(r.x),
                            origin_y + u32::from(r.y),
                            u32::from(r.width),
                            u32::from(r.height),
                        )
                    })
                    .collect()
            };
            for rectangle in rects {
                work = work.saturating_add(region.rectangles.len().saturating_add(1));
                if work > MAX_RFX_CLIPPING_WORK {
                    return Err(pdu_other_err!("RemoteFX region clipping limit"));
                }
                region.union_rectangle(rectangle);
            }
            work = work.saturating_add(
                frame
                    .tile_set
                    .tiles
                    .len()
                    .saturating_mul(region.rectangles.len().max(1)),
            );
            if work > MAX_RFX_CLIPPING_WORK {
                return Err(pdu_other_err!("RemoteFX tile clipping limit"));
            }
            regions.push(region);
        }

        let tile_size = u32::from(rfx::TILE_SIZE);
        for (frame, region) in message.frames.iter().zip(&regions) {
            let tile_set = &frame.tile_set;
            let mut seen = BTreeSet::new();
            for tile in tile_set.tiles.iter().rev() {
                if !seen.insert((tile.x, tile.y)) {
                    continue;
                }
                let tile_left = origin_x + u32::from(tile.x) * tile_size;
                let tile_top = origin_y + u32::from(tile.y) * tile_size;
                let Some(tile_rect) = clip(tile_left, tile_top, tile_size, tile_size) else {
                    continue;
                };
                let visible = region.intersect_rectangle(&tile_rect).rectangles;
                if visible.is_empty() {
                    continue;
                }
                let pixels = self
                    .rfx_tiles
                    .decode(tile, &tile_set.quants, tile_set.entropy_algorithm)
                    .map_err(|e| pdu_other_err!("RemoteFX tile decode", source: e))?;
                for r in visible {
                    let w = r.right - r.left + 1;
                    let h = r.bottom - r.top + 1;
                    let cropped = crop_rgba_rect(
                        pixels,
                        tile_size as usize,
                        usize::from(r.left) - tile_left as usize,
                        usize::from(r.top) - tile_top as usize,
                        usize::from(w),
                        usize::from(h),
                    );
                    self.ops
                        .push_bitmap_rgba(surface_id, r.left, r.top, w, h, &cropped);
                }
            }
        }
        Ok(())
    }

    pub(super) fn handle_wire_to_surface2(&mut self, pdu: WireToSurface2Pdu) -> PduResult<()> {
        self.stats.other = self.stats.other.saturating_add(1);
        let &(surface_width, surface_height) = self
            .surfaces
            .get(&pdu.surface_id)
            .ok_or_else(|| pdu_other_err!("unknown surface in WireToSurface2"))?;
        let tiles = self
            .progressive_decoder
            .decode_bitmap(
                pdu.surface_id,
                pdu.codec_context_id,
                surface_width,
                surface_height,
                &pdu.bitmap_data,
            )
            .map_err(|_| pdu_other_err!("Progressive decode"))?;
        for tile in tiles {
            let tile_left = tile.x_idx.saturating_mul(TILE_DIM);
            let tile_top = tile.y_idx.saturating_mul(TILE_DIM);
            let tile_width = surface_width.saturating_sub(tile_left).min(TILE_DIM);
            let tile_height = surface_height.saturating_sub(tile_top).min(TILE_DIM);
            if tile_width == 0 || tile_height == 0 {
                continue;
            }
            for rect in tile.update_rectangles {
                let right = rect.right.min(surface_width);
                let bottom = rect.bottom.min(surface_height);
                if rect.left >= right || rect.top >= bottom {
                    continue;
                }
                let w = right - rect.left;
                let h = bottom - rect.top;
                let local_x = usize::from(rect.left - tile_left);
                let local_y = usize::from(rect.top - tile_top);
                let rgba = if w == TILE_DIM && h == TILE_DIM && local_x == 0 && local_y == 0 {
                    tile.pixels.clone()
                } else {
                    let row_bytes = usize::from(w) * TILE_BYTES_PER_PIXEL;
                    let src_stride = usize::from(TILE_DIM) * TILE_BYTES_PER_PIXEL;
                    let mut out = Vec::with_capacity(row_bytes * usize::from(h));
                    for row in 0..usize::from(h) {
                        let start = (local_y + row) * src_stride + local_x * TILE_BYTES_PER_PIXEL;
                        if let Some(slice) = tile.pixels.get(start..start + row_bytes) {
                            out.extend_from_slice(slice);
                        }
                    }
                    out
                };
                self.ops
                    .push_bitmap_rgba(pdu.surface_id, rect.left, rect.top, w, h, &rgba);
            }
        }
        Ok(())
    }
}
