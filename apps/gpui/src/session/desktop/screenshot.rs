use super::*;
use crate::ui::{text, unit};
use gpui_kit::component::{Disableable, button::ButtonVariants};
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

fn screenshot_name(title: &str) -> String {
    if title.is_empty() {
        return "remote-desktop.png".into();
    }
    // The renderer's regex replaces each UTF-16 code unit, including surrogate pairs.
    let mut name: String = title
        .encode_utf16()
        .map(|unit| match u8::try_from(unit) {
            Ok(c) if c.is_ascii_alphanumeric() || matches!(c, b'-' | b'_') => char::from(c),
            _ => '_',
        })
        .collect();
    name.push_str(".png");
    name
}

impl Workspace {
    pub(super) fn screenshot_menu(
        &self,
        id: &str,
        ready: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let owner = cx.weak_entity();
        let id = id.to_owned();
        let desktop = self.sessions.desktop.as_ref();
        let generation = desktop
            .and_then(|d| d.surface.as_ref())
            .map(Surface::generation);
        let busy = desktop.is_some_and(|d| d.screenshot_busy);
        gpui_kit::base::Popover::new("desktop-screenshot-popover")
            .anchor(Anchor::TopRight)
            .offset(unit(6.))
            .trigger_with(move |open, _, _| {
                let button = p
                    .icon_button("desktop-screenshot")
                    .ghost()
                    .size(unit(24.))
                    .p_0()
                    .map(crate::ui::button_tip(tr(zh, "截图", "Screenshot")))
                    .when(open, |b| b.bg(p.accent_muted))
                    .child(icon(
                        "app-camera",
                        14.,
                        if open { p.highlight } else { p.muted },
                    ));
                PopoverTrigger {
                    key: "desktop-screenshot-focus",
                    button,
                    open,
                    disabled: !ready,
                }
                .into_any_element()
            })
            .content(move |_, w, cx| {
                let mut list = div()
                    .id("desktop-screenshot-panel")
                    .test_support()
                    .flex()
                    .flex_col()
                    .gap(unit(1.))
                    .w(unit(182.).min(w.viewport_size().width - unit(24.)))
                    .p(unit(8.))
                    .bg(p.context_menu)
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.menu_border)
                    .shadow_md();
                for (key, glyph, label, save) in [
                    (
                        "desktop-copy-png",
                        "app-copy",
                        tr(zh, "复制 PNG 到剪贴板", "Copy PNG to clipboard"),
                        false,
                    ),
                    (
                        "desktop-save-png",
                        "app-download",
                        tr(zh, "保存 PNG 截图", "Save PNG screenshot"),
                        true,
                    ),
                ] {
                    let owner = owner.clone();
                    let id = id.clone();
                    list = list.child(
                        p.flat_button(key, cx)
                            .w_full()
                            .min_h(unit(24.))
                            .h_auto()
                            .px(unit(6.))
                            .py(unit(3.))
                            .rounded(unit(4.))
                            .disabled(busy || !ready)
                            .accessibility_label(label)
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .w_full()
                                    .gap(unit(6.))
                                    .child(
                                        div()
                                            .w(unit(15.))
                                            .flex()
                                            .justify_center()
                                            .child(icon(glyph, 14., p.muted)),
                                    )
                                    .child(
                                        div()
                                            .text_size(text(11.))
                                            .font_weight(gpui::FontWeight::NORMAL)
                                            .line_height(text(16.))
                                            .child(label),
                                    ),
                            )
                            .on_click(cx.listener(move |popover, _, w, cx| {
                                popover.dismiss(w, cx);
                                let _ = owner.update(cx, |ws, cx| {
                                    ws.desktop_screenshot(&id, generation, save, cx)
                                });
                            })),
                    );
                }
                list
            })
    }

    fn desktop_screenshot(
        &mut self,
        id: &str,
        generation: Option<u32>,
        save: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(generation) = generation else { return };
        let id = id.to_owned();
        let active = move |ws: &Workspace| {
            !ws.store.locked
                && ws.sessions.active.as_ref() == Some(&id)
                && ws.sessions.snapshot["sessions"][&id]["connected"] == true
                && !ws
                    .sessions
                    .desktop_settings
                    .get(&id)
                    .is_some_and(|o| o.connection_busy)
                && ws.sessions.desktop.as_ref().is_some_and(|d| {
                    d.owns_surface(&id, generation)
                        && d.surface.as_ref().is_some_and(|s| !s.closed())
                })
        };
        if !active(self) {
            return;
        }
        let Some(d) = self
            .sessions
            .desktop
            .as_mut()
            .filter(|d| !d.screenshot_busy && !d.images.is_empty())
        else {
            return;
        };
        let id = d.id.clone();
        let Some(options) = self.sessions.desktop_settings.get(&id) else {
            return;
        };
        let next = options.next_action();
        let title = self
            .sessions
            .tabs
            .iter()
            .find(|tab| tab["id"] == id)
            .and_then(|tab| tab["title"].as_str())
            .unwrap_or_default();
        let name = screenshot_name(title);
        d.screenshot_busy = true;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let _turn = next.await;
            enum Outcome {
                Saved,
                Clipboard(Vec<u8>),
            }
            let result = async {
                let Some((size, tiles)) = view
                    .update(cx, |ws, cx| {
                        if !active(ws) {
                            return None;
                        }
                        if ws
                            .sessions
                            .desktop_settings
                            .get_mut(&id)?
                            .connection_error
                            .take()
                            .is_some()
                        {
                            cx.notify();
                        }
                        let d = ws.sessions.desktop.as_ref()?;
                        let tiles = d
                            .images
                            .iter()
                            .map(|(&(x, y), tile)| {
                                (x, y, tile.width, tile.height, tile.data.clone())
                            })
                            .collect();
                        (!d.images.is_empty()).then_some((d.size, tiles))
                    })
                    .ok()
                    .flatten()
                else {
                    return Ok(None);
                };
                let png = cx
                    .background_executor()
                    .spawn(async move { encode(size, tiles) })
                    .await?;
                if !save {
                    return Ok(Some(Outcome::Clipboard(png)));
                }
                let picker = view
                    .update(cx, |ws, cx| {
                        active(ws)
                            .then(|| crate::services::save::Save::Screenshot.pick(cx, &name, None))
                    })
                    .ok()
                    .flatten();
                let Some(picker) = picker else {
                    return Ok(None);
                };
                let Some(target) = picker.await.map_err(|e| e.to_string())? else {
                    return Ok(None);
                };
                if !view.read_with(cx, |ws, _| active(ws)).unwrap_or(false) {
                    return Ok(None);
                }
                cx.background_executor()
                    .spawn(async move { target.write(&png) })
                    .await
                    .map_err(|e| e.to_string())?;
                Ok::<_, String>(Some(Outcome::Saved))
            }
            .await;
            let _ = view.update(cx, |ws, cx| {
                if let Some(d) = ws
                    .sessions
                    .desktop
                    .as_mut()
                    .filter(|d| d.owns_surface(&id, generation))
                {
                    d.screenshot_busy = false;
                    cx.notify();
                }
                if !active(ws) {
                    return;
                }
                let message = match result {
                    Ok(None) => return,
                    Ok(Some(Outcome::Saved)) => tr(ws.zh, "截图已保存", "Screenshot saved"),
                    Ok(Some(Outcome::Clipboard(png))) => {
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
                    Err(err) => return ws.show_error(err, cx),
                };
                if let Some(d) = ws.sessions.desktop.as_mut() {
                    d.show_toast(message.into(), cx);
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
    fn screenshot_name_matches_renderer_utf16_replacement() {
        assert_eq!(super::screenshot_name(""), "remote-desktop.png");
        assert_eq!(super::screenshot_name("a.B/服😀-1"), "a_B____-1.png");
    }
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
