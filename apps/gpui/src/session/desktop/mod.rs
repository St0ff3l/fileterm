mod audio;
mod clipboard_sync;
mod fullscreen;
#[cfg(all(test, target_os = "macos"))]
mod previews;
pub(super) use fullscreen::Fullscreen;
mod input;
mod resize;
mod screenshot;
mod shares;
mod stats;
mod status;
mod text;
mod toolbar;
use super::{Sessions, Workspace, commands, icon, tr};
use fileterm_lib::commands::native_desktop::{self, DesktopInput, FrameUpdate, Surface};
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::{cell::Cell, collections::HashMap, rc::Rc, sync::Arc, time::Duration};

#[derive(Default)]
pub(super) struct Options {
    pub(super) actions: Arc<tokio::sync::Mutex<()>>,
    read_only: bool,
    sync_clipboard: bool,
    capture: bool,
    view_mode: String,
    map_cmd: bool,
    pending: std::collections::HashSet<toolbar::Key>,
    pub(super) connection_error: Option<String>,
    pub(super) connection_busy: bool,
    pub(super) connection_pending: bool,
    scale_pending: Option<u32>,
    retina: bool,
    resolution: String,
    rdp_scale: Option<u32>,
    rate: u64,
    volume: u8,
    muted: bool,
}

impl Options {
    pub(super) fn owns_action(&self, turn: &tokio::sync::OwnedMutexGuard<()>) -> bool {
        Arc::ptr_eq(&self.actions, tokio::sync::OwnedMutexGuard::mutex(turn))
    }

    // Reserve immediately so a second click in this frame cannot jump ahead.
    fn next_action(&self) -> impl Future<Output = tokio::sync::OwnedMutexGuard<()>> + use<> {
        let queue = self.actions.clone();
        let reserved = queue.clone().try_lock_owned();
        async move {
            match reserved {
                Ok(turn) => turn,
                Err(_) => queue.lock_owned().await,
            }
        }
    }
}

// The tab snapshot can arrive before its frame handle. Dropping Desktop cancels this wait.
async fn wait_for_surface<T>(
    executor: &BackgroundExecutor,
    mut lookup: impl AsyncFnMut() -> Option<T>,
) -> T {
    loop {
        if let Some(surface) = lookup().await {
            return surface;
        }
        executor.timer(Duration::from_millis(250)).await;
    }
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

#[derive(Clone, Copy, Default, PartialEq, Eq)]
enum Monitor {
    #[default]
    All,
    First,
    Second,
}

impl Monitor {
    fn region(self, (width, height): (u16, u16)) -> (u16, (u16, u16)) {
        let half = width / 2;
        match self {
            Self::First if half > 0 => (0, (half, height)),
            Self::Second if half > 0 => (half, (width - half, height)),
            _ => (0, (width, height)),
        }
    }
}

pub(super) struct Desktop {
    monitor: Monitor,
    entry: text::Entry,
    shortcut_hint: Option<Task<()>>,
    toast: Option<(String, Task<()>)>,
    screenshot_busy: bool,
    clipboard: clipboard_sync::ClipboardSync,
    #[cfg(any(windows, target_os = "macos"))]
    right_alt: input::RightAlt,
    id: String,
    surface: Option<Surface>,
    size: (u16, u16),
    images: HashMap<(u16, u16), Tile>,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    keys: HashMap<String, native_desktop::Release>,
    pointer_release: Option<native_desktop::Release>,
    pointer: (u16, u16, u8),
    resize: resize::Resize,
    stats: stats::Stats,
    audio: audio::Audio,
    volume_control: Option<toolbar::volume::VolumeControl>,
    frames: Option<Task<()>>,
}

impl Desktop {
    fn owns_surface(&self, id: &str, generation: u32) -> bool {
        self.id == id && self.surface.as_ref().map(Surface::generation) == Some(generation)
    }

    fn show_toast(&mut self, message: String, cx: &mut Context<Workspace>) {
        let task = cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(2800))
                .await;
            let _ = view.update(cx, |ws, cx| {
                if let Some(d) = ws.sessions.desktop.as_mut() {
                    d.toast = None;
                    cx.notify();
                }
            });
        });
        self.toast = Some((message, task));
        cx.notify();
    }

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

// Component buttons suppress mouse focus. The popover restores the handle
// focused at mouse-down, so focus its trigger before the event reaches it.
#[derive(IntoElement)]
struct PopoverTrigger {
    key: &'static str,
    button: gpui_kit::component::button::Button,
    open: bool,
    disabled: bool,
}
impl RenderOnce for PopoverTrigger {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            key,
            button,
            open,
            disabled,
        } = self;
        use gpui_kit::component::Disableable;
        let focus = w
            .use_keyed_state(key, cx, |_, cx| cx.focus_handle())
            .read(cx)
            .clone();
        div()
            .child(
                button
                    .track_focus(&focus)
                    .disabled(disabled)
                    .aria_expanded(open),
            )
            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                if disabled {
                    cx.stop_propagation();
                } else if !open {
                    focus.focus(w, cx);
                }
            })
    }
}

impl Sessions {
    pub(crate) fn desktop_expanded(&self) -> bool {
        self.desktop_fullscreen.expanded
    }

    pub(crate) fn is_desktop(&self) -> bool {
        self.active.as_ref().is_some_and(|id| {
            self.tabs.iter().any(|tab| {
                tab["id"] == *id && matches!(tab["sessionType"].as_str(), Some("rdp" | "vnc"))
            })
        })
    }
}

impl Workspace {
    pub(crate) fn leave_desktop_view(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &mut self.sessions.desktop {
            d.release();
            self.sessions.desktop_fullscreen.set(false, w);
            if let Some(o) = self.sessions.desktop_settings.get_mut(&d.id) {
                o.capture = false;
            }
            self.focus.focus(w, cx);
            cx.notify();
        }
    }

    #[cfg(test)]
    pub(crate) fn desktop_fixture(
        &mut self,
        protocol: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let mut state: Value = serde_json::from_str(include_str!("../fixture.json")).unwrap();
        let name = format!("{} · Demo", protocol.to_uppercase());
        state["profiles"][0]["type"] = protocol.into();
        state["profiles"][0]["desktopResolution"] = "keep".into();
        state["profiles"][0]["name"] = name.clone().into();
        state["profiles"][0]["port"] = if protocol == "rdp" {
            3389.into()
        } else {
            5900.into()
        };
        state["tabs"][0]["sessionType"] = protocol.into();
        state["tabs"][0]["title"] = name.into();
        state["sessions"]["terminal-demo"]["summary"] = protocol.into();
        self.store.profiles = state["profiles"].as_array().unwrap().clone();
        self.sessions.active = None;
        self.sync_desktop(w, cx);
        self.sessions.desktop_settings.clear();
        state["workspaceRevision"] = (self.sessions.snapshot["workspaceRevision"]
            .as_u64()
            .unwrap_or_default()
            + 1)
        .into();
        self.sessions.apply(state, cx);
        self.sessions.active = Some("terminal-demo".into());
        self.sync_desktop(w, cx);
        let desktop = self.sessions.desktop.as_mut().unwrap();
        // A deterministic frame exercises the real tile conversion and scaling without a server.
        let pixels = image::RgbaImage::from_fn(1280, 720, |x, y| {
            image::Rgba(if x % 160 < 2 || y % 120 < 2 {
                [63, 94, 121, 255]
            } else if x < 16 || y < 16 || x >= 1264 || y >= 704 {
                [58, 156, 190, 255]
            } else {
                [25, 49, 75, 255]
            })
        });
        let (size, tiles) = convert(FrameUpdate {
            width: 1280,
            height: 720,
            tiles: vec![native_desktop::Tile {
                x: 0,
                y: 0,
                width: 1280,
                height: 720,
                rgba: pixels.into_raw(),
            }],
        });
        desktop.size = size;
        desktop.images.extend(tiles);
        cx.notify();
    }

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
        if self.store.locked
            || self
                .sessions
                .share_task
                .as_ref()
                .is_some_and(|(tab, _)| Some(tab) != self.sessions.active.as_ref())
        {
            self.sessions.share_task = None;
        }
        let active = self
            .sessions
            .active
            .as_ref()
            .filter(|_| !self.store.locked && self.sessions.is_desktop())
            .cloned();
        // A failed first connection still needs toolbar settings and a reconnect action.
        let connected = active
            .as_ref()
            .is_some_and(|id| self.sessions.snapshot["sessions"][id]["connected"] == true);
        if let Some(d) = &mut self.sessions.desktop
            && Some(&d.id) == active.as_ref()
            && d.frames.is_some() == connected
            && d.surface.as_ref().is_none_or(|s| !s.closed())
        {
            if d.monitor != Monitor::All
                && !self.sessions.tabs.iter().any(|tab| {
                    tab["id"] == d.id
                        && tab["sessionType"] == "rdp"
                        && self
                            .store
                            .profiles
                            .iter()
                            .any(|p| p["id"] == tab["profileId"] && p["rdpMonitorLayout"] == "dual")
                })
            {
                d.release();
                d.monitor = Monitor::All;
            }
            let fullscreen = &mut self.sessions.desktop_fullscreen;
            if fullscreen.sync(w) {
                d.release();
            }
            self.sync_desktop_clipboard(w, cx);
            return;
        }
        let mut monitor = Monitor::All;
        if let Some(mut old) = self.sessions.desktop.take() {
            if active.as_ref() == Some(&old.id) {
                monitor = old.monitor;
            }
            if let Some(settings) = self.sessions.desktop_settings.get_mut(&old.id) {
                settings.capture = false;
            }
            self.sessions.desktop_fullscreen.set(false, w);
            old.release();
            old.clear(w);
        } else {
            self.sessions.desktop_fullscreen.sync(w);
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
                sync_clipboard: profile["desktopClipboard"] == true,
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
        let configured_dual = profile["rdpMonitorLayout"] == "dual";
        let audio_enabled = profile["type"] == "rdp"
            && profile["rdpStandardSecurity"] != true
            && self.sessions.snapshot["sessions"][&id]["rdpStandardSecurity"] != true;
        let app = self.store.app.clone();
        let attach_id = id.clone();
        let frames = connected.then(|| {
            cx.spawn_in(w, async move |view, cx| {
                let surface = wait_for_surface(cx.background_executor(), async || {
                    native_desktop::attach(app.clone(), attach_id.clone())
                        .await
                        .filter(|s| !s.closed())
                })
                .await;
                let _ = view.update_in(cx, |ws, _, cx| {
                    if let Some(d) = ws.sessions.desktop.as_mut().filter(|d| d.id == attach_id) {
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
                        .spawn(async move {
                            source.next_frame(full).await.map(|(frame, read)| {
                                let start = std::time::Instant::now();
                                let bytes =
                                    frame.tiles.iter().map(|t| t.rgba.len() as u64).sum::<u64>();
                                (convert(frame), bytes, read + start.elapsed())
                            })
                        })
                        .await;
                    let Some(((size, tiles), bytes, read)) = frame else {
                        let _ = view.update_in(cx, |ws, w, cx| {
                            if let Some(d) = ws
                                .sessions
                                .desktop
                                .as_mut()
                                .filter(|d| d.owns_surface(&attach_id, surface.generation()))
                            {
                                d.release();
                                d.clear(w);
                                d.size = (0, 0);
                                cx.notify();
                            }
                        });
                        break;
                    };
                    full = false;
                    let Some(rate) = view
                        .update_in(cx, |ws, w, cx| {
                            let Some(d) = &mut ws.sessions.desktop else {
                                return None;
                            };
                            if !d.owns_surface(&attach_id, surface.generation()) {
                                return None;
                            }
                            d.stats.record(bytes, read, cx);
                            if d.size == (0, 0) && audio_enabled {
                                d.audio.start(surface.clone(), cx);
                                if let Some(o) = ws.sessions.desktop_settings.get(&d.id) {
                                    d.audio.gain(o);
                                }
                            }
                            if d.size != size {
                                d.clear(w);
                                d.resize.clear_feedback();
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
            })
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
            monitor: if configured_dual {
                monitor
            } else {
                Monitor::All
            },
            entry: text::Entry::new(w, cx),
            shortcut_hint: None,
            toast: None,
            screenshot_busy: false,
            clipboard: Default::default(),
            #[cfg(any(windows, target_os = "macos"))]
            right_alt: Default::default(),
            id,
            surface: None,
            size: (0, 0),
            images: HashMap::new(),
            bounds: Default::default(),
            keys: Default::default(),
            pointer_release: None,
            pointer: (0, 0, 0),
            resize: Default::default(),
            stats: Default::default(),
            audio: Default::default(),
            volume_control,
            frames,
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
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .overflow_hidden()
            .bg(p.bg)
            .child(self.desktop_toolbar(id, tab, w, cx));
        if let Some(error) = self
            .sessions
            .desktop_settings
            .get(id)
            .and_then(|o| o.connection_error.as_ref())
        {
            panel = panel.child(
                crate::ui::inline_notice(div())
                    .border_0()
                    .id("desktop-connection-error")
                    .test_support()
                    .role(Role::Alert)
                    .flex_shrink_0()
                    .px(crate::ui::unit(14.))
                    .py(crate::ui::unit(10.))
                    .text_color(p.muted)
                    .child(error.clone()),
            );
        }
        let Some(d) = self.sessions.desktop.as_ref().filter(|d| {
            session["connected"] == true
                && d.size.0 > 0
                && d.id == id
                && !self.sessions.desktop_settings[id].connection_busy
        }) else {
            let mut status = self.desktop_status(session, tab);
            if let Some(d) = self.sessions.desktop.as_ref().filter(|d| d.id == id) {
                let viewport = d.resize.viewport.clone();
                status = status.relative().child(
                    canvas(move |area, _, _| viewport.set(area.size), |_, _, _, _| ())
                        .absolute()
                        .size_full(),
                );
            }
            return panel.bg(p.terminal_surface).child(status);
        };
        let options = &self.sessions.desktop_settings[id];
        let mode = options.view_mode.clone();
        let dpr = if options.retina {
            w.scale_factor().clamp(1., 3.)
        } else {
            1.
        };
        let viewport_size = d.resize.viewport.clone();
        let display_busy = !options.pending.is_empty() || d.resize.waiting();
        let resize = d.resize.target.clone();
        let owner = cx.weak_entity();
        let rdp = tab["sessionType"] == "rdp";
        let resolution = options.resolution.clone();
        let scale = options.rdp_scale;
        let resizable =
            !options.read_only && session["rdpResizeOnReconnect"] != true && resolution != "keep";
        let generation = d.surface.as_ref().map(Surface::generation);
        let actual = mode == "actual";
        let (offset, (width, height)) = d.monitor.region(d.size);
        let bounds = d.bounds.clone();
        let tiles = d
            .images
            .iter()
            .map(|(&(x, y), t)| (x, y, t.width, t.height, t.data.clone()))
            .collect::<Vec<_>>();
        let draw = d.stats.draw.clone();
        let paint = canvas(
            |_, _, _| (),
            move |area, _, w, _| {
                let start = std::time::Instant::now();
                let target = display(area, (width, height), &mode, dpr);
                bounds.set(target);
                let at = |x: u16, y: u16| {
                    point(
                        target.origin.x
                            + target.size.width * ((x as f32 - offset as f32) / width as f32),
                        target.origin.y + target.size.height * (y as f32 / height as f32),
                    )
                };
                w.with_content_mask(Some(ContentMask { bounds: target }), |w| {
                    for (x, y, tw, th, data) in tiles {
                        let origin = at(x, y);
                        let end = at(x + tw, y + th);
                        let rect = Bounds::new(origin, size(end.x - origin.x, end.y - origin.y));
                        if rect.intersects(&target) {
                            let _ = w.paint_image(rect, rect, Default::default(), data, 0, false);
                        }
                    }
                });
                draw.set(Some(start.elapsed()));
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
                        if viewport_size.replace(area.size) != area.size {
                            let owner = owner.clone();
                            w.on_next_frame(move |_, cx| {
                                let _ = owner.update(cx, |_, cx| cx.notify());
                            });
                        }
                        if display_busy {
                            return;
                        }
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
        let drop_id = id.to_owned();
        let viewport = viewport.when(
            rdp && !options.read_only && session["rdpStandardSecurity"] != true,
            |v| {
                v.on_drop(cx.listener(move |ws, paths: &ExternalPaths, w, cx| {
                    ws.drop_desktop_files(&drop_id, generation, paths, w, cx);
                }))
            },
        );
        let feedback = |id: &'static str| {
            use crate::ui::{text, unit};
            div()
                .id(id)
                .test_support()
                .absolute()
                .top(unit(8.))
                .py(unit(4.))
                .px(unit(8.))
                .border_1()
                .border_color(p.menu_border)
                .rounded(unit(4.))
                .bg(p.context_menu)
                .text_color(p.text)
                .text_size(text(12.))
        };
        let viewport = viewport
            .when_some(d.toast.as_ref(), |v, (message, _)| {
                v.child(
                    feedback("desktop-toast")
                        .left(crate::ui::unit(8.))
                        .child(message.clone()),
                )
            })
            .when_some(d.resize.message(self.zh), |v, message| {
                v.child(
                    feedback("desktop-resize-feedback")
                        .right(crate::ui::unit(8.))
                        .child(message),
                )
            });
        panel = panel.child(self.desktop_input(viewport, cx));
        if d.entry.open && !self.sessions.desktop_settings[id].read_only {
            panel = panel.child(self.desktop_text_panel(&d.entry, cx));
        }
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
    let factor = display_factor(area.size, (width, height), mode, dpr);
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

fn display_factor(view: Size<Pixels>, (width, height): (u16, u16), mode: &str, dpr: f32) -> f32 {
    if mode == "actual" {
        1. / dpr
    } else {
        1f32.min(f32::from(view.width) / width as f32)
            .min(f32::from(view.height) / height as f32)
    }
}

fn display_scale(view: Size<Pixels>, remote: (u16, u16), mode: &str, dpr: f32) -> String {
    if mode == "stretch" {
        let x = (f32::from(view.width) / remote.0 as f32 * 100.).round();
        let y = (f32::from(view.height) / remote.1 as f32 * 100.).round();
        format!("{x}% × {y}%")
    } else {
        let percent = (display_factor(view, remote, mode, dpr) * dpr * 100.).round();
        format!("{percent}%")
    }
}

#[cfg(test)]
mod attach_tests {
    use super::{Arc, Duration, wait_for_surface};
    #[gpui_kit::test]
    fn delayed_surface_retries_until_ready_and_stops_on_teardown(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use std::sync::atomic::{AtomicUsize, Ordering};
        for cancel in [false, true] {
            let count = Arc::new(AtomicUsize::new(0));
            let attempts = count.clone();
            let executor = cx.executor();
            let task = cx.foreground_executor.spawn(async move {
                wait_for_surface(&executor, async || {
                    (attempts.fetch_add(1, Ordering::SeqCst) == 1).then_some(())
                })
                .await;
            });
            cx.run_until_parked();
            assert_eq!(count.load(Ordering::SeqCst), 1);
            let _keep_alive = (!cancel).then_some(task);
            cx.executor().advance_clock(Duration::from_millis(249));
            cx.run_until_parked();
            assert_eq!(count.load(Ordering::SeqCst), 1);
            cx.executor().advance_clock(Duration::from_millis(1));
            cx.run_until_parked();
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
            assert_eq!(count.load(Ordering::SeqCst), if cancel { 1 } else { 2 });
        }
    }
}
