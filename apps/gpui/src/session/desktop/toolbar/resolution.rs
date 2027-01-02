use super::*;
use crate::ui::PanelButton as _;
use gpui_kit::component::{Sizable, input::InputState, scroll::ScrollableElement};

const PRESETS: [&str; 7] = [
    "2560x1440",
    "1920x1080",
    "1600x900",
    "1440x900",
    "1366x768",
    "1280x800",
    "1280x720",
];

fn custom(width: &str, height: &str) -> Option<Action> {
    let width = width.trim().parse::<u16>().ok()?;
    let height = height.trim().parse::<u16>().ok()?;
    ((320..=8192).contains(&width) && (200..=4320).contains(&height))
        .then_some(Action::Custom(width & !1, height))
}

impl Workspace {
    pub(super) fn resolution_menu(
        &self,
        id: &str,
        busy: bool,
        rdp: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let settings = self.sessions.desktop_settings.get(id);
        let legacy = rdp && self.sessions.snapshot["sessions"][id]["rdpResizeOnReconnect"] == true;
        let mode = settings.map(|o| o.view_mode.as_str()).unwrap_or("fit");
        let resolution = settings.map(|o| o.resolution.clone()).unwrap_or_default();
        let follow = !legacy && resolution == "follow";
        let mode_busy = busy || settings.is_some_and(|o| o.pending.contains(&Key::Mode));
        let retina_busy = busy || settings.is_some_and(|o| o.pending.contains(&Key::Retina));
        let blocked = busy
            || self
                .sessions
                .desktop
                .as_ref()
                .is_some_and(|d| d.resize.waiting())
            || settings.is_none_or(|o| o.read_only);
        let disabled = blocked || settings.is_some_and(|o| o.pending.contains(&Key::Resolution));
        let layout_busy = blocked || settings.is_some_and(|o| o.pending.contains(&Key::Layout));
        let (width, height) = self
            .sessions
            .desktop
            .as_ref()
            .map(|d| d.size)
            .unwrap_or_default();
        let retina = settings.is_some_and(|o| o.retina);
        let layout = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .and_then(|t| {
                self.store
                    .profiles
                    .iter()
                    .find(|profile| profile["id"] == t["profileId"])
            })
            .and_then(|profile| profile["rdpMonitorLayout"].as_str())
            .unwrap_or("single")
            .to_owned();
        let modes = [
            ("fit", tr(zh, "适应窗口", "Fit to window")),
            ("actual", tr(zh, "1:1 原始尺寸", "1:1 Actual size")),
            ("stretch", tr(zh, "拉伸填充", "Stretch to fill")),
        ];
        let selected = modes.iter().position(|(key, _)| *key == mode).unwrap_or(0);
        let adapt = if legacy {
            tr(
                zh,
                "按窗口分辨率重连",
                "Match window resolution and reconnect",
            )
        } else {
            tr(zh, "动态自适应", "Dynamic resize")
        };
        let (glyph, title) = match (follow, mode) {
            (true, _) => ("app-display-adapt", tr(zh, "动态自适应", "Dynamic resize")),
            (_, "actual") => ("app-actual-size", tr(zh, "原大小", "100%")),
            (_, "stretch") => ("app-stretch-fill", tr(zh, "拉伸铺满", "Stretch")),
            _ => ("app-fit-window", modes[0].1),
        };
        let view = cx.weak_entity();
        let tab = id.to_string();
        gpui_kit::base::Popover::new("desktop-display-popover")
            .anchor(Anchor::TopLeft)
            .offset(unit(6.))
            .trigger_with(move |open, _, _| {
                let button = toolbar_button(p, "desktop-display", glyph, title, open);
                PopoverTrigger {
                    key: "desktop-resolution-focus",
                    button,
                    open,
                    disabled: busy,
                }
                .into_any_element()
            })
            .content(move |_, w, cx| {
                let mut field = |name: &str, value: u16| {
                    w.use_keyed_state(
                        SharedString::from(format!("desktop-{tab}-{name}-{width}-{height}")),
                        cx,
                        |w, cx| InputState::new(w, cx).default_value(value.to_string()),
                    )
                };
                let x = field("width", if width == 0 { 1920 } else { width });
                let y = field("height", if height == 0 { 1080 } else { height });
                let field_bg =
                    p.bg.blend(p.context_menu.opacity(0.35))
                        .blend(p.accent.opacity(0.045));
                let button = |key: &'static str, label: String, action: Action, active: bool| {
                    let view = view.clone();
                    let tab = tab.clone();
                    let preset = matches!(action,Action::Resolution(value) if value!="follow");
                    let glyph = match key {
                        "follow" => "app-display-adapt",
                        "fit" => "app-fit-window",
                        "actual" => "app-actual-size",
                        "stretch" => "app-stretch-fill",
                        "dual" => "app-dual-monitors",
                        "match-local" => "app-match-monitors",
                        _ => "app-monitor",
                    };
                    p.action_button(key)
                        .ghost()
                        .rounded(unit(4.))
                        .gap(unit(7.))
                        .px(unit(6.))
                        .accessibility_label(label.clone())
                        .aria_selected(active)
                        .when(preset, |b| {
                            b.h(unit(23.))
                                .border_1()
                                .border_color(p.border)
                                .bg(field_bg)
                                .child(
                                    div()
                                        .font(crate::ui::mono(cx))
                                        .font_weight(FontWeight::NORMAL)
                                        .text_size(crate::ui::text(11.))
                                        .child(label.clone()),
                                )
                        })
                        .when(!preset, |b| {
                            b.h(unit(24.))
                                .child(icon(glyph, 14., p.muted))
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w_0()
                                        .truncate()
                                        .text_size(crate::ui::text(11.))
                                        .font_weight(FontWeight::NORMAL)
                                        .child(label),
                                )
                                .when(active, |b| b.child(icon("app-check", 12., p.highlight)))
                        })
                        .when(active, |b| {
                            b.bg(p.highlight.opacity(0.14))
                                .when(preset, |b| b.border_color(p.highlight.opacity(0.4)))
                        })
                        .disabled(if matches!(action, Action::Mode(_)) {
                            mode_busy
                        } else if matches!(action, Action::Layout(_)) {
                            layout_busy
                        } else {
                            disabled
                        })
                        .on_click(move |_, w, cx| {
                            let _ =
                                view.update(cx, |ws, cx| ws.desktop_action(&tab, action, w, cx));
                        })
                };
                let divider = || div().flex_none().my(unit(2.)).h(unit(1.)).bg(p.border);
                let mut panel = div()
                    .flex()
                    .flex_col()
                    .w(unit(262.))
                    .max_h((w.viewport_size().height - unit(120.)).max(unit(110.)))
                    .gap(unit(4.))
                    .p(unit(8.))
                    .rounded(unit(8.))
                    .bg(p.context_menu)
                    .border_1()
                    .border_color(p.menu_border)
                    .text_color(p.text)
                    .text_size(crate::ui::text(11.))
                    .child(button(
                        "follow",
                        adapt.into(),
                        Action::Resolution("follow"),
                        follow,
                    ));
                for (i, (key, label)) in modes.into_iter().enumerate() {
                    panel = panel.child(button(
                        key,
                        label.into(),
                        Action::Mode(key),
                        !follow && selected == i,
                    ));
                }
                let current = format!("{width}x{height}");
                panel = panel.child(divider()).child(
                    div()
                        .flex()
                        .justify_between()
                        .text_color(p.muted)
                        .child(if legacy {
                            tr(
                                zh,
                                "分辨率预设（重连应用）",
                                "Resolution presets (reconnect)",
                            )
                        } else {
                            tr(zh, "分辨率预设", "Resolution presets")
                        })
                        .child(if width == 0 {
                            "—".into()
                        } else {
                            format!("{width}×{height}")
                        }),
                );
                for pair in PRESETS.chunks(2) {
                    panel =
                        panel.child(div().flex().gap(unit(4.)).children(pair.iter().map(|&key| {
                            button(
                                key,
                                key.replace('x', "×"),
                                Action::Resolution(key),
                                resolution == key || (!follow && current == key),
                            )
                            .w(unit(120.))
                        })));
                }
                let input = |state: &Entity<InputState>, name: &'static str| {
                    div().flex_1().min_w_0().child(
                        Styled::h(crate::ui::form_input(state, p, w, cx), unit(24.))
                            .px(unit(6.))
                            .font(crate::ui::mono(cx))
                            .text_size(crate::ui::text(11.))
                            .text_center()
                            .aria_label(name)
                            .disabled(disabled),
                    )
                };
                let row = div()
                    .flex()
                    .items_center()
                    .gap(unit(4.))
                    .child(input(&x, "Width"))
                    .child("×")
                    .child(input(&y, "Height"));
                let fields = [x.clone(), y.clone()];
                let toggle_view = view.clone();
                let toggle_tab = tab.clone();
                let retina_label = tr(zh, "Retina 高清缩放", "Retina HiDPI scaling");
                let view = view.clone();
                let tab = tab.clone();
                let submit = move |w: &mut Window, cx: &mut App| {
                    if let Some(action) = custom(&x.read(cx).value(), &y.read(cx).value()) {
                        let _ = view.update(cx, |ws, cx| ws.desktop_action(&tab, action, w, cx));
                    }
                };
                let enter = submit.clone();
                panel = panel
                    .child(
                        row.capture_key_down(move |e, w, cx| {
                            if !disabled
                                && e.keystroke.key == "enter"
                                && fields.iter().any(|input| {
                                    let state = input.read(cx);
                                    state.focus_handle(cx).is_focused(w) && !state.is_composing()
                                })
                            {
                                cx.stop_propagation();
                                enter(w, cx);
                            }
                        })
                        .child(
                            p.action_button("desktop-custom-apply")
                                .small()
                                .h(unit(24.))
                                .disabled(disabled)
                                .compact_label(if legacy {
                                    tr(zh, "重连", "Reconnect")
                                } else {
                                    tr(zh, "应用", "Apply")
                                })
                                .on_click(move |_, w, cx| submit(w, cx)),
                        ),
                    )
                    .child(divider())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .min_h(unit(22.))
                            .child(retina_label)
                            .child(
                                crate::ui::toggle::Toggle {
                                    id: "desktop-retina".into(),
                                    label: retina_label.into(),
                                    checked: retina,
                                    disabled: retina_busy,
                                    p,
                                }
                                .on_change(move |_, w, cx| {
                                    let _ = toggle_view.update(cx, |ws, cx| {
                                        ws.desktop_action(&toggle_tab, Action::Retina, w, cx)
                                    });
                                }),
                            ),
                    );
                if rdp {
                    panel = panel
                        .child(divider())
                        .child(div().text_color(p.muted).child(tr(
                            zh,
                            "多显示器布局",
                            "Multi-monitor layout",
                        )));
                    for (key, label) in [
                        ("single", tr(zh, "单显示器", "Single monitor")),
                        ("dual", tr(zh, "双屏并排", "Dual side-by-side")),
                        (
                            "match-local",
                            tr(zh, "匹配本机显示器", "Match local displays"),
                        ),
                    ] {
                        panel = panel.child(button(
                            key,
                            label.into(),
                            Action::Layout(key),
                            layout == key,
                        ));
                    }
                }
                div()
                    .id("desktop-resolution-panel")
                    .test_support()
                    .child(panel.overflow_y_scrollbar())
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, custom};
    #[test]
    fn custom_resolution_bounds_and_even_width() {
        assert!(matches!(
            custom("321", "200"),
            Some(Action::Custom(320, 200))
        ));
        assert!(matches!(
            custom("8192", "4320"),
            Some(Action::Custom(8192, 4320))
        ));
        for (x, y) in [
            ("319", "200"),
            ("8193", "200"),
            ("320", "199"),
            ("320", "4321"),
            ("", "200"),
            ("320", "abc"),
        ] {
            assert!(custom(x, y).is_none());
        }
    }
}
