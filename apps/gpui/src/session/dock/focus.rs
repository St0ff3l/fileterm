use super::{Panel, Workspace};
use gpui_kit::{Context, Focusable, KeyDownEvent, Modifiers, ModifiersChangedEvent, Window};
use std::time::{Duration, Instant};

#[derive(Default)]
pub(super) struct ModifierTap {
    pressed: Option<Modifiers>,
    last: Option<(Modifiers, Instant)>,
}

impl ModifierTap {
    fn interrupt(&mut self) {
        self.last = None;
        if self.pressed.is_some() {
            self.pressed = Some(Modifiers::none());
        }
    }

    fn changed(&mut self, keys: Modifiers, now: Instant) -> bool {
        if keys.modified() {
            if self.pressed.is_some()
                || keys.shift
                || keys.alt
                || keys.function
                || keys.control == keys.platform
            {
                self.pressed = Some(Modifiers::none());
                self.last = None;
            } else {
                self.pressed = Some(keys);
            }
            return false;
        }
        let Some(key) = self.pressed.take().filter(Modifiers::modified) else {
            return false;
        };
        if self.last.take().is_some_and(|(previous, then)| {
            previous == key && now.duration_since(then) < Duration::from_millis(400)
        }) {
            return true;
        }
        self.last = Some((key, now));
        false
    }
}

impl Workspace {
    // Root shortcuts can consume the key before it reaches the terminal area.
    pub(crate) fn interrupt_dock_tap(&mut self) {
        if let Some(dock) = self.dock_mut() {
            dock.modifier.interrupt();
        }
    }

    pub(crate) fn reset_dock_taps(&mut self) {
        for dock in self.sessions.docks.values_mut() {
            dock.modifier = Default::default();
        }
    }

    pub(in crate::session) fn dock_modifiers(
        &mut self,
        e: &ModifiersChangedEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let allowed = self.can_navigate();
        let terminal = self.sessions.focus.is_focused(w);
        let Some(dock) = self.dock_mut() else { return };
        let input = dock.input.read(cx).focus_handle(cx).is_focused(w);
        let search = dock.filter.read(cx).focus_handle(cx).is_focused(w);
        if !allowed || !(terminal || input || search) {
            dock.modifier = Default::default();
            return;
        }
        if !dock
            .modifier
            .changed(e.modifiers, cx.background_executor().now())
        {
            return;
        }
        if input || search {
            self.sessions.focus.focus(w, cx);
        } else if dock.panel == Some(Panel::History) {
            dock.filter.update(cx, |s, cx| s.focus(w, cx));
        } else {
            dock.input.update(cx, |s, cx| s.focus(w, cx));
        }
    }

    pub(in crate::session) fn dock_key(
        &mut self,
        e: &KeyDownEvent,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.can_navigate() {
            return;
        }
        let Some(dock) = self.dock_mut() else { return };
        if dock.input.read(cx).is_composing() || dock.filter.read(cx).is_composing() {
            return;
        }
        let input = dock.input.read(cx).focus_handle(cx).is_focused(w);
        let key = e.keystroke.key.as_str();
        if dock.panel == Some(Panel::History) && key == "escape" {
            dock.panel = None;
            self.sessions.focus.focus(w, cx);
        } else if dock.panel == Some(Panel::History) && dock.history_key(key, w, cx) {
            if dock.panel.is_none() {
                self.sessions.focus.focus(w, cx);
            }
        } else if input && key == "escape" {
            if dock.panel.take().is_none() {
                dock.input.update(cx, |s, cx| s.set_value("", w, cx));
            }
        } else {
            return;
        }
        cx.notify();
        w.prevent_default();
        cx.stop_propagation();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::test::TestWindowExt;

    #[test]
    fn only_uninterrupted_matching_releases_toggle() {
        let mut taps = ModifierTap::default();
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        let cmd = Modifiers {
            platform: true,
            ..Default::default()
        };
        let now = Instant::now();
        let mut tap = |key, ms, interrupt| {
            let time = now + Duration::from_millis(ms);
            assert!(!taps.changed(key, time));
            if interrupt {
                taps.interrupt();
            }
            taps.changed(Modifiers::none(), time)
        };
        assert!(!tap(ctrl, 0, false));
        assert!(!tap(ctrl, 400, false));
        assert!(!tap(cmd, 420, false));
        assert!(!tap(cmd, 440, true));
        assert!(!tap(cmd, 460, false));
        assert!(!tap(Modifiers { shift: true, ..cmd }, 470, false));
        assert!(!tap(cmd, 500, false));
        assert!(tap(cmd, 899, false));
        assert!(!tap(cmd, 900, false));
    }

    #[gpui_kit::test]
    fn double_tap_cannot_cross_blur_or_the_timeout(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            w.activate_window();
            crate::visual::connected_workspace(&view, w, cx);
        });
        cx.run_until_parked();
        let tap = |cx: &mut gpui_kit::VisualTestContext| {
            cx.simulate_modifiers_change(Modifiers {
                control: true,
                ..Default::default()
            });
            cx.simulate_modifiers_change(Modifiers::none());
        };
        tap(cx);
        cx.deactivate_window();
        cx.update(|w, _| w.activate_window());
        cx.run_until_parked();
        tap(cx);
        cx.update(|w, cx| assert!(view.read(cx).sessions.focus.is_focused(w)));
        cx.executor().advance_clock(Duration::from_millis(400));
        tap(cx);
        cx.update(|w, cx| assert!(view.read(cx).sessions.focus.is_focused(w)));
        cx.executor().advance_clock(Duration::from_millis(399));
        tap(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert!(
                    ws.dock_mut()
                        .unwrap()
                        .input
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(w)
                )
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn toggles_terminal_input_and_history_search(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| crate::visual::connected_workspace(&view, w, cx));
        let toggle = |cx: &mut gpui_kit::VisualTestContext| {
            for _ in 0..2 {
                cx.simulate_modifiers_change(Modifiers {
                    control: true,
                    ..Default::default()
                });
                cx.simulate_modifiers_change(Modifiers::none());
            }
            cx.run_until_parked();
        };
        let ctrl = Modifiers {
            control: true,
            ..Default::default()
        };
        cx.simulate_modifiers_change(ctrl);
        cx.simulate_keystrokes("ctrl-c");
        cx.simulate_modifiers_change(Modifiers::none());
        cx.simulate_modifiers_change(ctrl);
        cx.simulate_modifiers_change(Modifiers::none());
        cx.update(|w, cx| assert!(view.read(cx).sessions.focus.is_focused(w)));
        cx.simulate_modifiers_change(ctrl);
        cx.simulate_modifiers_change(Modifiers::none());
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert!(
                    ws.dock_mut()
                        .unwrap()
                        .input
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(w)
                );
            })
        });
        toggle(cx);
        cx.update(|w, cx| {
            assert!(view.read(cx).sessions.focus.is_focused(w));
            w.click("dock-history", cx);
        });
        cx.run_until_parked();
        toggle(cx);
        cx.update(|w, cx| assert!(view.read(cx).sessions.focus.is_focused(w)));
        toggle(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert!(
                    ws.dock_mut()
                        .unwrap()
                        .filter
                        .read(cx)
                        .focus_handle(cx)
                        .is_focused(w)
                );
            })
        });
        cx.simulate_keystrokes("escape");
        cx.update(|w, cx| {
            view.update(cx, |ws, _| {
                assert!(ws.sessions.focus.is_focused(w));
                assert!(ws.dock_mut().unwrap().panel.is_none());
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
