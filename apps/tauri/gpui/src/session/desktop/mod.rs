mod audio;
mod input;
mod resize;
mod screenshot;
mod shares;
mod toolbar;
use super::{Sessions, Workspace, commands, icon, tr};
use fileterm_lib::commands::native_desktop::{self, DesktopInput, FrameUpdate, Surface};
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::{cell::Cell, collections::HashMap, rc::Rc, sync::Arc, time::Duration};

#[derive(Default)]
pub(super) struct Options {
    read_only: bool,
    capture: bool,
    view_mode: String,
    map_cmd: bool,
    display_busy: bool,
    scale_pending: Option<u32>,
    retina: bool,
    resolution: String,
    rdp_scale: Option<u32>,
    rate: u64,
    volume: u8,
    muted: bool,
}

struct Tile {
    data: Arc<RenderImage>,
    width: u16,
    height: u16,
}

type ImageTiles = Vec<((u16, u16), Tile)>;
fn convert(frame: FrameUpdate) -> ((u16, u16), ImageTiles) {
    let tiles = frame
        .tiles
        .into_iter()
        .filter_map(|mut tile| {
            for pixel in tile.rgba.as_chunks_mut::<4>().0 {
                pixel.swap(0, 2);
            }
            let buf = image::RgbaImage::from_raw(tile.width.into(), tile.height.into(), tile.rgba)?;
            let data = Arc::new(RenderImage::new(vec![image::Frame::new(buf)]));
            Some((
                (tile.x, tile.y),
                Tile {
                    data,
                    width: tile.width,
                    height: tile.height,
                },
            ))
        })
        .collect();
    ((frame.width, frame.height), tiles)
}

pub(super) struct Desktop {
    id: String,
    surface: Option<Surface>,
    size: (u16, u16),
    images: HashMap<(u16, u16), Tile>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    keys: HashMap<String, native_desktop::Release>,
    pointer_release: Option<native_desktop::Release>,
    pointer: (u16, u16, u8),
    resize: resize::Resize,
    audio: audio::Audio,
    volume_control: Option<toolbar::volume::VolumeControl>,
    _task: Task<()>,
}

impl Desktop {
    fn clear(&mut self, w: &mut Window) {
        for (_, tile) in self.images.drain() {
            let _ = w.drop_image(tile.data);
        }
    }
    fn send(&self, event: DesktopInput) -> Result<(), &'static str> {
        self.surface
            .as_ref()
            .ok_or("Remote desktop disconnected")?
            .send(event)
    }
}

impl Sessions {
    pub(crate) fn is_desktop(&self) -> bool {
        self.active.as_ref().is_some_and(|id| {
            self.tabs.iter().any(|tab| {
                tab["id"] == *id && matches!(tab["sessionType"].as_str(), Some("rdp" | "vnc"))
            })
        })
    }
}

impl Workspace {
    pub(crate) fn sync_desktop(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked
            || self
                .sessions
                .open_shares
                .as_ref()
                .is_some_and(|(tab, _)| Some(tab) != self.sessions.active.as_ref())
        {
            self.sessions.open_shares = None;
        }
        let active = self
            .sessions
            .active
            .as_ref()
            .filter(|id| {
                !self.store.locked
                    && self.sessions.is_desktop()
                    && self.sessions.snapshot["sessions"][*id]["connected"] == true
            })
            .cloned();
        if let Some(d) = &self.sessions.desktop
            && Some(&d.id) == active.as_ref()
            && d.surface.as_ref().is_none_or(|s| !s.closed())
        {
            return;
        }
        if let Some(mut old) = self.sessions.desktop.take() {
            old.release();
            old.clear(w);
        }
        let Some(id) = active else { return };
        let profile = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .and_then(|t| {
                self.store
                    .profiles
                    .iter()
                    .find(|p| p["id"] == t["profileId"])
            })
            .unwrap_or(&Value::Null);
        self.sessions
            .desktop_settings
            .entry(id.clone())
            .or_insert_with(|| Options {
                view_mode: profile["desktopViewMode"].as_str().unwrap_or("fit").into(),
                rate: profile["desktopFrameRate"]
                    .as_u64()
                    .unwrap_or(60)
                    .clamp(1, 60),
                volume: 100,
                map_cmd: profile["desktopMapCmdToCtrl"] == true,
                retina: profile["desktopRetinaScale"] != false,
                resolution: profile["desktopResolution"]
                    .as_str()
                    .unwrap_or(if profile["type"] == "rdp" {
                        "follow"
                    } else {
                        "keep"
                    })
                    .to_owned(),
                rdp_scale: profile["rdpDesktopScale"]
                    .as_u64()
                    .and_then(|n| u32::try_from(n).ok())
                    .filter(|v| *v > 0),
                ..Default::default()
            });
        let audio_enabled = profile["type"] == "rdp"
            && profile["rdpStandardSecurity"] != true
            && self.sessions.snapshot["sessions"][&id]["rdpStandardSecurity"] != true;
        let job = self
            .store
            .runtime
            .spawn(native_desktop::attach(self.store.app.clone(), id.clone()));
        let task = cx.spawn_in(w, async move |view, cx| {
            let Ok(Some(surface)) = job.await else { return };
            let _ = view.update_in(cx, |ws, _, cx| {
                if let Some(d) = &mut ws.sessions.desktop {
                    d.surface = Some(surface.clone());
                    cx.notify();
                }
            });
            let mut full = true;
            loop {
                let start = cx.background_executor().now();
                let source = surface.clone();
                let frame = cx
                    .background_executor()
                    .spawn(async move { source.next_frame(full).await.map(convert) })
                    .await;
                let Some((size, tiles)) = frame else {
                    let _ = view.update_in(cx, |ws, w, cx| {
                        if let Some(d) = &mut ws.sessions.desktop {
                            d.clear(w);
                        }
                        cx.notify();
                    });
                    break;
                };
                full = false;
                let Some(rate) = view
                    .update_in(cx, |ws, w, cx| {
                        let Some(d) = &mut ws.sessions.desktop else {
                            return None;
                        };
                        if d.surface.as_ref().map(Surface::generation) != Some(surface.generation())
                        {
                            return None;
                        }
                        if d.size == (0, 0) && audio_enabled {
                            d.audio.start(surface.clone(), cx);
                            if let Some(o) = ws.sessions.desktop_settings.get(&d.id) {
                                d.audio.gain(o);
                            }
                        }
                        if d.size != size {
                            d.clear(w);
                            d.size = size;
                        }
                        for (key, tile) in tiles {
                            if let Some(old) = d.images.insert(key, tile) {
                                let _ = w.drop_image(old.data);
                            }
                        }
                        let rate = ws.sessions.desktop_settings.get(&d.id)?.rate;
                        cx.notify();
                        Some(rate)
                    })
                    .ok()
                    .flatten()
                else {
                    break;
                };
                let remaining = Duration::from_secs_f64(1. / rate as f64)
                    .saturating_sub(cx.background_executor().now() - start);
                if !remaining.is_zero() {
                    cx.background_executor().timer(remaining).await;
                }
            }
        });
        let volume_control = audio_enabled.then(|| {
            toolbar::volume::VolumeControl::new(
                id.clone(),
                &self.sessions.desktop_settings[&id],
                w,
                cx,
            )
        });
        self.sessions.desktop = Some(Desktop {
            id,
            surface: None,
            size: (0, 0),
            images: HashMap::new(),
            bounds: Default::default(),
            keys: Default::default(),
            pointer_release: None,
            pointer: (0, 0, 0),
            resize: Default::default(),
            audio: Default::default(),
            volume_control,
            _task: task,
        });
    }

    pub(super) fn desktop_view(&self, id: &str, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let tab = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .unwrap_or(&Value::Null);
        let session = &self.sessions.snapshot["sessions"][id];
        let mut panel = div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(self.terminal_colors.bg)
            .child(self.desktop_toolbar(id, tab, w, cx));
        let Some(d) = self
            .sessions
            .desktop
            .as_ref()
            .filter(|d| d.size.0 > 0 && d.id == id)
        else {
            let message = if session["connected"] == true || tab["status"] == "connecting" {
                tr(self.zh, "正在连接…", "Connecting…")
            } else {
                session["terminalTranscript"]
                    .as_str()
                    .and_then(|s| s.lines().last())
                    .unwrap_or(tr(self.zh, "连接已断开", "Disconnected"))
            };
            return panel.child(
                div()
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(p.muted)
                    .child(message.to_owned()),
            );
        };
        let options = &self.sessions.desktop_settings[id];
        let mode = options.view_mode.clone();
        let dpr = if options.retina {
            w.scale_factor().clamp(1., 3.)
        } else {
            1.
        };
        let resize = d.resize.target.clone();
        let owner = cx.weak_entity();
        let rdp = tab["sessionType"] == "rdp";
        let resolution = options.resolution.clone();
        let scale = options.rdp_scale;
        let resizable =
            !options.read_only && session["rdpResizeOnReconnect"] != true && resolution != "keep";
        let generation = d.surface.as_ref().map(Surface::generation);
        let actual = mode == "actual";
        let (width, height) = d.size;
        let bounds = d.bounds.clone();
        let tiles = d
            .images
            .iter()
            .map(|(&(x, y), t)| (x, y, t.width, t.height, t.data.clone()))
            .collect::<Vec<_>>();
        let paint = canvas(
            |_, _, _| (),
            move |area, _, w, _| {
                let target = display(area, (width, height), &mode, dpr);
                bounds.set(target);
                let at = |x: u16, y: u16| {
                    point(
                        target.origin.x + target.size.width * (x as f32 / width as f32),
                        target.origin.y + target.size.height * (y as f32 / height as f32),
                    )
                };
                for (x, y, tw, th, data) in tiles {
                    let origin = at(x, y);
                    let end = at(x + tw, y + th);
                    let rect = Bounds::new(origin, size(end.x - origin.x, end.y - origin.y));
                    if rect.intersects(&area) {
                        let _ = w.paint_image(rect, rect, Default::default(), data, 0, false);
                    }
                }
            },
        )
        .size_full();
        let viewport = div()
            .id("remote-desktop")
            .flex_1()
            .min_h_0()
            .relative()
            .track_focus(&self.sessions.focus)
            .child(
                canvas(
                    |_, _, _| (),
                    move |area, _, w, _| {
                        let next = if resizable {
                            resize::request(area.size, dpr, &resolution, rdp, scale)
                        } else {
                            None
                        };
                        if resize.replace(next) != next {
                            let owner = owner.clone();
                            w.on_next_frame(move |_, cx| {
                                let _ = owner.update(cx, |ws, cx| {
                                    ws.queue_desktop_resize(generation, next, cx)
                                });
                            });
                        }
                    },
                )
                .absolute()
                .size_full(),
            )
            .when(actual, |d| d.overflow_scroll())
            .when(!actual, |d| d.overflow_hidden())
            .child(
                div()
                    .size_full()
                    .when(actual, |d| {
                        d.min_w(px((width as f32 / dpr).round()))
                            .min_h(px((height as f32 / dpr).round()))
                    })
                    .child(paint),
            );
        panel = panel.child(self.desktop_input(viewport, cx));
        panel
    }
}

fn display(
    area: Bounds<Pixels>,
    (width, height): (u16, u16),
    mode: &str,
    dpr: f32,
) -> Bounds<Pixels> {
    if mode == "stretch" {
        return area;
    }
    let factor = if mode == "actual" {
        1. / dpr
    } else {
        1f32.min(f32::from(area.size.width) / width as f32)
            .min(f32::from(area.size.height) / height as f32)
    };
    let w = px((width as f32 * factor).round());
    let h = px((height as f32 * factor).round());
    Bounds::new(
        point(
            area.origin.x + (area.size.width - w) * 0.5,
            area.origin.y + (area.size.height - h) * 0.5,
        ),
        size(w, h),
    )
}
