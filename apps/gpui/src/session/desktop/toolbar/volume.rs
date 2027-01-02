use super::*;
use crate::Palette;
use crate::ui::PanelButton as _;
use gpui_kit::base::{
    Popover, Slider, SliderThumb, SliderTrack,
    slider::{SliderEvent, SliderState},
};

pub(in crate::session::desktop) struct VolumeControl {
    slider: Entity<SliderState>,
    focus: FocusHandle,
    id: String,
    _subscription: Subscription,
}

fn level(o: &Options) -> u8 {
    if o.muted { 0 } else { o.volume }
}

impl VolumeControl {
    pub(in crate::session::desktop) fn new(
        id: String,
        o: &Options,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Self {
        let slider = cx.new(|_| {
            SliderState::new()
                .min(0.)
                .max(100.)
                .step(1.)
                .default_value(f32::from(level(o)))
        });
        let tab = id.clone();
        let subscription = cx.subscribe_in(&slider, w, move |ws, _, e: &SliderEvent, w, cx| {
            if let SliderEvent::Change(value) = e {
                ws.desktop_action(&tab, Action::Volume(value.end().round() as u8), w, cx);
            }
        });
        Self {
            slider,
            focus: cx.focus_handle().tab_stop(true),
            id,
            _subscription: subscription,
        }
    }

    pub(in crate::session::desktop) fn sync(&self, o: &Options, w: &mut Window, cx: &mut App) {
        let value = f32::from(level(o));
        if self.slider.read(cx).value().end() != value {
            self.slider
                .update(cx, |state, cx| state.set_value(value, w, cx));
        }
    }

    pub(super) fn menu(
        &self,
        o: &Options,
        zh: bool,
        p: Palette,
        cx: &Context<Workspace>,
    ) -> impl IntoElement + use<> {
        let volume = level(o);
        let glyph = if volume == 0 {
            "app-volume-off"
        } else {
            "app-volume-up"
        };
        let label = tr(zh, "RDP 音频", "RDP Audio");
        let muted = o.muted;
        let slider = self.slider.clone();
        let focus = self.focus.clone();
        let id = self.id.clone();
        let mute = p
            .action_button("desktop-mute")
            .map(|b| if muted { b.primary() } else { b.secondary() })
            .rounded(unit(6.))
            .h(unit(24.))
            .px(unit(8.))
            .child(icon(
                if muted {
                    "app-volume-up"
                } else {
                    "app-volume-off"
                },
                13.,
                if muted { p.on_accent } else { p.text },
            ))
            .toolbar_label(if muted {
                tr(zh, "取消静音", "Unmute")
            } else {
                tr(zh, "静音", "Mute")
            })
            .on_click(cx.listener(move |ws, _, w, cx| ws.desktop_action(&id, Action::Mute, w, cx)));
        Popover::new("desktop-audio-menu")
            .anchor(Anchor::TopRight)
            .offset(unit(6.))
            .trigger_with(move |open, _, _| {
                let button = p
                    .icon_button("desktop-audio")
                    .ghost()
                    .rounded(unit(6.))
                    .when(open, |b| b.bg(p.accent_muted))
                    .size(unit(24.))
                    .p_0()
                    .map(crate::ui::button_tip(label))
                    .child(icon(glyph, 14., if open { p.highlight } else { p.muted }));
                PopoverTrigger {
                    key: "desktop-volume-focus",
                    button,
                    open,
                    disabled: false,
                }
                .into_any_element()
            })
            .content(move |_, _, cx| {
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(6.))
                    .w(unit(214.))
                    .p(unit(8.))
                    .rounded(unit(8.))
                    .bg(p.context_menu)
                    .border_1()
                    .border_color(p.menu_border)
                    .text_size(crate::ui::text(11.))
                    .line_height(unit(16.5))
                    .text_color(p.text)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(unit(6.))
                            .child(icon(glyph, 15., p.text))
                            .child(
                                div()
                                    .flex_1()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(label),
                            )
                            .child(
                                div()
                                    .font(crate::ui::mono(cx))
                                    .text_color(p.muted)
                                    .child(format!("{volume}%")),
                            ),
                    )
                    .child(volume_slider(&slider, &focus, label, p))
                    .child(div().flex().justify_end().child(mute))
            })
    }
}

fn volume_slider(
    state: &Entity<SliderState>,
    focus: &FocusHandle,
    label: &'static str,
    p: Palette,
) -> impl IntoElement + use<> {
    let slider = state.clone();
    Slider::new(state)
        .track_focus(focus)
        .accessibility_label(label)
        .w_full()
        .px(unit(6.))
        .child(
            SliderTrack::new(state)
                .flex()
                .items_center()
                .w_full()
                .h(unit(12.))
                .child(
                    div()
                        .relative()
                        .w_full()
                        .h(unit(4.))
                        .rounded_full()
                        .bg(p.chip)
                        .child(VolumeThumb(slider, p)),
                ),
        )
}

#[derive(IntoElement)]
struct VolumeThumb(Entity<SliderState>, Palette);
impl RenderOnce for VolumeThumb {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self(state, p) = self;
        let left = relative(state.read(cx).value().end() / 100.);
        SliderThumb::new(&state)
            .absolute()
            .left(left)
            .ml(unit(-6.))
            .top(unit(-4.))
            .size(unit(12.))
            .rounded_full()
            .border(unit(2.))
            .border_color(p.on_accent)
            .bg(p.accent)
    }
}

#[cfg(test)]
mod tests {
    use super::{Options, Palette, SliderState, level, volume_slider};
    use gpui_kit::{Entity, FocusHandle, Window, prelude::*, test::TestWindowExt};

    struct Fixture(Entity<SliderState>, FocusHandle);
    impl Render for Fixture {
        fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
            volume_slider(&self.0, &self.1, "Volume", Palette::new("fileterm-dark"))
        }
    }

    #[gpui_kit::test]
    fn muted_slider_restores_level_and_escape_returns_to_audio(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| ws.desktop_fixture("rdp", w, cx));
            w.render_frame(cx);
            w.click("desktop-audio", cx);
            w.render_frame(cx);
            for expected in [0, 100, 0] {
                w.click("desktop-mute", cx);
                w.render_frame(cx);
                let ws = view.read(cx);
                assert_eq!(
                    level(&ws.sessions.desktop_settings["terminal-demo"]),
                    expected
                );
                let control = ws
                    .sessions
                    .desktop
                    .as_ref()
                    .unwrap()
                    .volume_control
                    .as_ref()
                    .unwrap();
                assert_eq!(control.slider.read(cx).value().end(), f32::from(expected));
            }
            let focus = view
                .read(cx)
                .sessions
                .desktop
                .as_ref()
                .unwrap()
                .volume_control
                .as_ref()
                .unwrap()
                .focus
                .clone();
            focus.focus(w, cx);
            w.press("right", cx);
        });
        // SliderEvent::Change reaches the workspace after the current app update.
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            let o = &view.read(cx).sessions.desktop_settings["terminal-demo"];
            assert!(!o.muted);
            assert_eq!(level(o), 1);
            w.press("escape", cx);
            w.render_frame(cx);
            assert_eq!(w.find("desktop-audio").focused(), Some(true));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn level_uses_one_percent_steps_without_opening_an_audio_device(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let mut o = Options {
            volume: 63,
            muted: true,
            ..Default::default()
        };
        assert_eq!(level(&o), 0);
        o.muted = false;
        cx.update(gpui_kit::init);
        let (view, cx) = cx.add_window_view(|_, cx| {
            Fixture(
                cx.new(|_| {
                    SliderState::new()
                        .min(0.)
                        .max(100.)
                        .step(1.)
                        .default_value(f32::from(level(&o)))
                }),
                cx.focus_handle(),
            )
        });
        cx.update(|w, cx| {
            w.render_frame(cx);
            view.read(cx).1.clone().focus(w, cx);
            w.press("right", cx);
            assert_eq!(view.read(cx).0.read(cx).value().end(), 64.);
            w.press("end", cx);
            assert_eq!(view.read(cx).0.read(cx).value().end(), 100.);
            w.press("home", cx);
            assert_eq!(view.read(cx).0.read(cx).value().end(), 0.);
        });
    }
}
