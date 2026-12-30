use super::*;
use gpui_kit::component::{
    Sizable,
    input::{Input, InputState},
};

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
        let disabled = busy
            || self
                .sessions
                .desktop
                .as_ref()
                .is_some_and(|d| d.resize.waiting())
            || settings.is_none_or(|o| o.read_only);
        let (width, height) = self
            .sessions
            .desktop
            .as_ref()
            .map(|d| d.size)
            .unwrap_or_default();
        let modes = [
            ("fit", tr(zh, "适应窗口", "Fit")),
            ("actual", tr(zh, "原大小", "Actual size")),
            ("stretch", tr(zh, "拉伸铺满", "Stretch")),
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
        let title = if follow { adapt } else { modes[selected].1 };
        let view = cx.weak_entity();
        let tab = id.to_string();
        gpui_kit::base::Popover::new("desktop-display-popover")
            .anchor(Anchor::TopRight)
            .offset(unit(4.))
            .trigger_with(move |_, _, _| {
                p.action_button("desktop-display")
                    .ghost()
                    .h(unit(24.))
                    .px(unit(6.))
                    .text_size(crate::ui::text(12.))
                    .child(icon("app-monitor", 14., p.muted))
                    .label(title)
                    .disabled(width == 0)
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
                let x = field("width", width);
                let y = field("height", height);
                let button = |key: &'static str, label: String, action: Action, active: bool| {
                    let view = view.clone();
                    let tab = tab.clone();
                    p.action_button(key)
                        .ghost()
                        .h(unit(26.))
                        .text_size(crate::ui::text(12.))
                        .label(label)
                        .when(active, |b| b.bg(p.accent.opacity(0.16)))
                        .disabled(if matches!(action, Action::Mode(_)) {
                            busy
                        } else {
                            disabled
                        })
                        .on_click(move |_, w, cx| {
                            let _ =
                                view.update(cx, |ws, cx| ws.desktop_action(&tab, action, w, cx));
                        })
                };
                let mut panel = div()
                    .id("desktop-resolution-panel")
                    .test_support()
                    .flex()
                    .flex_col()
                    .w(unit(268.))
                    .gap(unit(4.))
                    .p(unit(10.))
                    .rounded(unit(8.))
                    .bg(p.context_menu)
                    .border_1()
                    .border_color(p.menu_border)
                    .text_color(p.text)
                    .text_size(crate::ui::text(12.))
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
                panel = panel.child(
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
                        .child(format!("{width}×{height}")),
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
                            .w(unit(121.))
                        })));
                }
                let input = |state: &Entity<InputState>, name: &'static str| {
                    div().flex_1().min_w_0().child(
                        Input::new(state)
                            .small()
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
                let submit = move |w: &mut Window, cx: &mut App| {
                    if let Some(action) = custom(&x.read(cx).value(), &y.read(cx).value()) {
                        let _ = view.update(cx, |ws, cx| ws.desktop_action(&tab, action, w, cx));
                    }
                };
                let enter = submit.clone();
                panel.child(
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
                            .disabled(disabled)
                            .label(if legacy {
                                tr(zh, "重连", "Reconnect")
                            } else {
                                tr(zh, "应用", "Apply")
                            })
                            .on_click(move |_, w, cx| submit(w, cx)),
                    ),
                )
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
