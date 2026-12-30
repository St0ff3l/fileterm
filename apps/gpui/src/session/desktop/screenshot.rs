use super::*;
use image::{ImageEncoder, codecs::png::PngEncoder};
type PixelsTile = (u16, u16, u16, u16, Arc<RenderImage>);

fn encode(size: (u16, u16), tiles: Vec<PixelsTile>) -> Result<Vec<u8>, String> {
    let (width, height) = (usize::from(size.0), usize::from(size.1));
    if width == 0 || height == 0 || width * height > 8192 * 4320 {
        return Err("Invalid desktop dimensions".into());
    }
    let mut rgba = vec![0; width * height * 4];
    for (x, y, w, h, image) in tiles {
        let (x, y, w, h) = (x as usize, y as usize, w as usize, h as usize);
        let data = image.as_bytes(0).ok_or("Missing desktop image")?;
        if w == 0 || h == 0 || x + w > width || y + h > height || data.len() != w * h * 4 {
            return Err("Invalid desktop image".into());
        }
        for (i, src) in data.chunks_exact(4 * w).enumerate() {
            let start = ((y + i) * width + x) * 4;
            rgba[start..start + 4 * w].copy_from_slice(src);
        }
    }
    for pixel in rgba.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let mut png = vec![];
    PngEncoder::new(&mut png)
        .write_image(
            &rgba,
            width as u32,
            height as u32,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| e.to_string())?;
    if png.len() > 64 * 1024 * 1024 {
        return Err("Invalid PNG screenshot size".into());
    }
    Ok(png)
}

impl Workspace {
    pub(super) fn desktop_screenshot(&self, save: bool, cx: &mut Context<Self>) {
        let Some(d) = &self.sessions.desktop else {
            return;
        };
        if d.images.is_empty() {
            return;
        }
        let id = d.id.clone();
        let generation = d.surface.as_ref().map(Surface::generation);
        let size = d.size;
        let tiles = d
            .images
            .iter()
            .map(|(&(x, y), tile)| (x, y, tile.width, tile.height, tile.data.clone()))
            .collect();
        let dialog = save.then(|| {
            let dir = dirs::picture_dir()
                .or_else(dirs::home_dir)
                .unwrap_or_default();
            let name = chrono::Local::now()
                .format("remote-desktop-%Y%m%d-%H%M%S.png")
                .to_string();
            cx.prompt_for_new_path(&dir, Some(&name))
        });
        cx.spawn(async move |view, cx| {
            let path = if let Some(dialog) = dialog {
                match dialog.await {
                    Ok(Ok(Some(path))) => Some(path),
                    Ok(Err(err)) => {
                        let _ = view.update(cx, |ws, cx| ws.show_error(err.to_string(), cx));
                        return;
                    }
                    _ => return,
                }
            } else {
                None
            };
            let active = |ws: &Workspace| {
                !ws.store.locked
                    && ws.sessions.active.as_ref() == Some(&id)
                    && ws.sessions.desktop.as_ref().is_some_and(|d| {
                        d.id == id
                            && d.surface
                                .as_ref()
                                .is_some_and(|s| !s.closed() && Some(s.generation()) == generation)
                    })
            };
            if !view.read_with(cx, |ws, _| active(ws)).unwrap_or(false) {
                return;
            }
            let result = cx
                .background_executor()
                .spawn(async move {
                    let png = encode(size, tiles)?;
                    if let Some(path) = path {
                        crate::manager::write_export(&path, &png).map_err(|e| e.to_string())?;
                        Ok::<_, String>(None)
                    } else {
                        Ok(Some(png))
                    }
                })
                .await;
            let _ = view.update(cx, |ws, cx| {
                if active(ws) {
                    let message = match result {
                        Ok(Some(png)) => {
                            cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(
                                ImageFormat::Png,
                                png,
                            )));
                            tr(
                                ws.zh,
                                "已复制截图到剪贴板",
                                "Screenshot copied to clipboard",
                            )
                        }
                        Ok(None) => tr(ws.zh, "截图已保存", "Screenshot saved"),
                        Err(err) => return ws.show_error(err, cx),
                    };
                    if let Some(d) = ws.sessions.desktop.as_mut() {
                        d.show_toast(message.into(), cx);
                    }
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::{FrameUpdate, convert, encode};
    use fileterm_lib::commands::native_desktop::Tile;
    #[test]
    fn native_surface_tiles_roundtrip_bgra_and_png() {
        let tile = |x, rgba: Vec<u8>| Tile {
            x,
            y: 0,
            width: 1,
            height: 1,
            rgba,
        };
        let (size, tiles) = convert(FrameUpdate {
            width: 2,
            height: 1,
            tiles: vec![
                tile(0, vec![11, 42, 90, 255]),
                tile(1, vec![255, 1, 0, 255]),
            ],
        });
        assert_eq!(tiles[0].1.data.as_bytes(0).unwrap(), [90, 42, 11, 255]);
        let png = encode(
            size,
            tiles
                .into_iter()
                .map(|((x, y), t)| (x, y, t.width, t.height, t.data))
                .collect(),
        )
        .unwrap();
        assert_eq!(
            image::load_from_memory(&png).unwrap().to_rgba8().into_raw(),
            [11, 42, 90, 255, 255, 1, 0, 255]
        );
    }
}
