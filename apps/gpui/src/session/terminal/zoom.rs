use crate::{Store, Workspace};
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::{Context, PinchEvent, TouchPhase};
use std::collections::BTreeMap;

const KEY: &str = "ui.terminal-font-sizes.v1";
const DEFAULT: u8 = 12;

pub(in crate::session) struct FontSizes {
    sizes: BTreeMap<String, u8>,
    writing: bool,
    readable: bool,
}

impl FontSizes {
    pub(in crate::session) fn load(store: &Store) -> Self {
        let raw = app_get_ui_state_item(store.app.clone(), KEY.into());
        let readable = raw.is_ok();
        let sizes = raw
            .ok()
            .flatten()
            .and_then(|s| {
                serde_json::from_str::<serde_json::Map<String, serde_json::Value>>(&s).ok()
            })
            .unwrap_or_default()
            .into_iter()
            .filter(|(id, _)| !id.is_empty())
            .filter_map(|(id, value)| Some((id, value.as_f64()?.round().clamp(8., 28.) as u8)))
            .collect();
        Self {
            sizes,
            writing: false,
            readable,
        }
    }

    pub(super) fn get(&self, profile: &str) -> u8 {
        self.sizes.get(profile).copied().unwrap_or(DEFAULT)
    }
}

impl crate::Sessions {
    pub(super) fn zoom_profile(&self, id: &str) -> Option<&str> {
        self.snapshot["sessions"][id]["profileId"]
            .as_str()
            .or_else(|| {
                let root = self.active.as_deref()?;
                if !self.visible_pane(id) {
                    return None;
                }
                self.session_tabs().find(|t| t["id"] == root)?["profileId"].as_str()
            })
            .filter(|p| !p.is_empty())
    }
}

impl Workspace {
    pub(crate) fn terminal_zoom(&mut self, step: i32, cx: &mut Context<Self>) {
        if let Some(id) = self.sessions.pane_id().map(str::to_owned) {
            self.zoom_pane(&id, step, cx);
        }
    }

    pub(super) fn terminal_pinch(&mut self, id: &str, event: &PinchEvent, cx: &mut Context<Self>) {
        // Native gestures require the active leaf. Ctrl+wheel follows the pointer.
        let active = self.terminal_allowed() && self.sessions.pane_id() == Some(id);
        let Some(term) = self.sessions.screens.get_mut(id) else {
            return;
        };
        if !active
            || event.phase != TouchPhase::Moved
            || self.store.preferences["terminalZoomLocked"] == true
        {
            term.pinch_delta = 0.;
            return;
        }
        if !event.delta.is_finite() || event.delta <= -1. {
            return;
        }
        // GPUI reports a relative scale change. Each factor of 1.08 is one font step.
        term.pinch_delta += event.delta.ln_1p() / 0.08_f32.ln_1p();
        let steps = term.pinch_delta.trunc() as i32;
        if steps != 0 {
            term.pinch_delta = term.pinch_delta.fract();
            self.zoom_pane(id, steps, cx);
        }
    }

    pub(super) fn zoom_pane(&mut self, id: &str, step: i32, cx: &mut Context<Self>) {
        if !self.terminal_allowed()
            || !self.sessions.screens.contains_key(id)
            || self.store.preferences["terminalZoomLocked"] == true
        {
            return;
        }
        let Some(profile) = self.sessions.zoom_profile(id).map(str::to_owned) else {
            return;
        };
        let fonts = &mut self.sessions.font_sizes;
        let current = fonts.get(&profile);
        let next = if step == 0 {
            DEFAULT
        } else {
            (current as i32 + step).clamp(8, 28) as u8
        };
        if next == current {
            return;
        }
        fonts.sizes.insert(profile, next);
        cx.notify();
        if fonts.writing || !fonts.readable {
            return;
        }
        fonts.writing = true;
        let app = self.store.app.clone();
        let mut sizes = fonts.sizes.clone();
        // Only one write in flight. Scroll events during it share the next snapshot.
        cx.spawn(async move |view, cx| {
            loop {
                let handle = app.clone();
                let written = cx
                    .background_executor()
                    .spawn(async move {
                        let data =
                            serde_json::to_string(&sizes).expect("numeric terminal font sizes");
                        if let Err(e) = app_set_ui_state_item(handle, KEY.into(), data) {
                            eprintln!("FileTerm terminal zoom: {e}");
                        }
                        sizes
                    })
                    .await;
                let Ok(Some(next)) = view.update(cx, |ws, _| {
                    let fonts = &mut ws.sessions.font_sizes;
                    if fonts.sizes == written {
                        fonts.writing = false;
                        None
                    } else {
                        Some(fonts.sizes.clone())
                    }
                }) else {
                    break;
                };
                sizes = next;
            }
        })
        .detach();
    }
}

#[gpui_kit::test]
fn zoom_is_shared_serialized_and_locked(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            use gpui_kit::{ScrollDelta, ScrollEvent, point, px};
            for id in ["a", "b", "c"] {
                ws.sessions.screens.insert(id.to_owned(), super::parser(50));
            }
            app_set_ui_state_item(
                ws.store.app.clone(),
                KEY.into(),
                r#"{"p":12.5,"q":99,"bad":"8","":17}"#.into(),
            )
            .unwrap();
            ws.sessions.font_sizes = FontSizes::load(&ws.store);
            assert_eq!(ws.sessions.font_sizes.get("p"), 13);
            assert_eq!(ws.sessions.font_sizes.get("q"), 28);
            assert_eq!(ws.sessions.font_sizes.get("bad"), 12);
            assert_eq!(ws.sessions.font_sizes.get(""), 12);
            ws.sessions.active = Some("a".into());
            ws.sessions.snapshot = serde_json::json!({"tabs":[
                {"id":"a","profileId":"p"},
                {"id":"b","paneRootTabId":"a"}
            ],"sessions":{
                "a":{"profileId":"p"},
                "c":{"profileId":"q"}
            }});
            assert_eq!(ws.sessions.zoom_profile("b"), Some("p"));
            assert_eq!(ws.sessions.zoom_profile("unknown"), None);
            let mut wheel = ScrollEvent::default();
            wheel.modifiers.control = true;
            wheel.delta = ScrollDelta::Lines(point(0., 1.));
            ws.sessions.screens.get_mut("a").unwrap().wheel = 0.75;
            for _ in 0..2 {
                ws.terminal_wheel("a", &wheel, cx);
            }
            assert_eq!(ws.sessions.font_sizes.get("p"), 13);
            ws.terminal_wheel("a", &wheel, cx);
            assert_eq!(ws.sessions.font_sizes.get("p"), 14);
            assert_eq!(ws.sessions.screens["a"].wheel, 0.75);
            wheel.delta = ScrollDelta::Pixels(point(px(0.), px(-120.)));
            ws.terminal_wheel("a", &wheel, cx);
            assert_eq!(ws.sessions.font_sizes.get("p"), 13);
            ws.zoom_pane("a", 1, cx);
            ws.zoom_pane("b", 1, cx);
            ws.zoom_pane("c", 0, cx);
            ws.store.preferences["terminalZoomLocked"] = true.into();
            ws.zoom_pane("a", -1, cx);
            assert_eq!(ws.sessions.font_sizes.get("p"), 15);
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, _| {
            assert!(!ws.sessions.font_sizes.writing);
            let stored = FontSizes::load(&ws.store);
            assert_eq!(
                stored.sizes,
                BTreeMap::from([("p".into(), 15), ("q".into(), 12)])
            );
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn pinch_uses_relative_scale_and_resets_between_gestures(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::TouchPhase::*;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|_, cx| view.update(cx, |ws, cx| {
        ws.sessions.active = Some("a".into());
        ws.sessions.screens.insert("a".into(), super::parser(50));
        ws.sessions.snapshot = serde_json::json!({"tabs":[{"id":"a","profileId":"p"}],"sessions":{"a":{"profileId":"p"}}});
        let mut pinch = |ws: &mut Workspace, phase, delta| {
            ws.terminal_pinch("a", &PinchEvent {phase, delta, ..Default::default()},cx);
            ws.sessions.font_sizes.get("p")
        };
        for phase in [Started, Cancelled, Ended] {
            assert_eq!(pinch(ws, phase, 0.),12);
            assert_eq!(pinch(ws, Moved, 0.04),12);
        }
        for delta in [f32::NAN, f32::INFINITY, -1.] {
            assert_eq!(pinch(ws, Moved, delta),12);
        }
        assert_eq!(pinch(ws, Moved, 0.04),13);
        assert_eq!(pinch(ws, Moved, 0.18),15);
        assert_eq!(pinch(ws, Moved, -0.18),13);
        ws.store.preferences["terminalZoomLocked"] = true.into();
        assert_eq!(pinch(ws, Moved, 0.25),13);
        ws.store.preferences["terminalZoomLocked"] = false.into();
        assert_eq!(pinch(ws, Moved, 100.),28);
        assert_eq!(pinch(ws, Moved, -0.99),8);
        ws.terminal_zoom(0,cx);
        assert_eq!(ws.sessions.font_sizes.get("p"),12);
    }));
    cx.run_until_parked();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn pinch_only_zooms_inside_terminal_viewport(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let (position, profile) = cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        w.render_frame(cx);
        let profile = view
            .read(cx)
            .sessions
            .zoom_profile("terminal-demo")
            .unwrap()
            .to_owned();
        (w.find("terminal-viewport").bounds().center(), profile)
    });
    for (position, expected) in [(Default::default(), 12), (position, 13)] {
        cx.simulate_event(PinchEvent {
            position,
            phase: TouchPhase::Moved,
            delta: 0.08,
            ..Default::default()
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.font_sizes.get(&profile), expected));
    }
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn split_zoom_routes_native_gestures_and_wheel_separately(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{ScrollDelta, ScrollEvent, point};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            ws.sessions.active = Some("a".into());
            for id in ["a", "b"] {
                ws.sessions.screens.insert(id.into(), super::parser(50));
            }
            ws.sessions.snapshot = serde_json::json!({
                "tabs":[{"id":"a","profileId":"p"},{"id":"b","paneRootTabId":"a"}],
                "sessions":{"a":{"profileId":"p"},"b":{"profileId":"q"}},
                "activePaneTabIdByRoot":{"a":"b"}
            });
            let pinch = PinchEvent {
                phase: TouchPhase::Moved,
                delta: 0.08,
                ..Default::default()
            };
            ws.terminal_pinch("a", &pinch, cx);
            assert_eq!(ws.sessions.font_sizes.get("p"), DEFAULT);
            let mut wheel = ScrollEvent::default();
            wheel.modifiers.control = true;
            wheel.delta = ScrollDelta::Lines(point(0., 3.));
            ws.terminal_wheel("a", &wheel, cx);
            assert_eq!(ws.sessions.pane_id(), Some("b"));
            ws.terminal_zoom(-1, cx);
            assert_eq!(ws.sessions.font_sizes.get("p"), DEFAULT + 1);
            assert_eq!(ws.sessions.font_sizes.get("q"), DEFAULT - 1);
            assert!(ws.activate_pane("a", cx));
            ws.terminal_pinch("a", &pinch, cx);
            assert_eq!(ws.sessions.font_sizes.get("p"), DEFAULT + 2);
            assert_eq!(ws.sessions.font_sizes.get("q"), DEFAULT - 1);
        });
    });
    cx.run_until_parked();
    std::fs::remove_dir_all(root).unwrap();
}
