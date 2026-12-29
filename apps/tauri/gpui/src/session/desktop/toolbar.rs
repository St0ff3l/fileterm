mod display;
pub(super) mod volume;
use super::*;
use crate::ui::unit;
use gpui_kit::component::{
    Disableable,
    button::{Button, ButtonVariants},
    menu::{DropdownMenu, PopupMenuItem},
};

#[derive(Clone, Copy)]
enum Action {
    Combo(&'static [&'static str]),
    Capture,
    ReadOnly,
    Mode(&'static str),
    Rate(u32),
    Scale(u32),
    Graphics(&'static str),
    Volume(u8),
    Mute,
    Resolution(&'static str),
    Retina,
    Screenshot(bool),
    Type,
    Send,
    Receive,
    Map,
}

const COMBOS: [(&str, &[&str]); 10] = [
    ("Ctrl+Alt+Del", &["control", "alt", "delete"]),
    ("Win", &["platform"]),
    ("Win+R", &["platform", "r"]),
    ("Win+E", &["platform", "e"]),
    ("Win+D", &["platform", "d"]),
    ("Win+L", &["platform", "l"]),
    ("Alt+Tab", &["alt", "tab"]),
    ("Alt+F4", &["alt", "f4"]),
    ("Ctrl+Shift+Esc", &["control", "shift", "escape"]),
    ("PrintScreen", &["printscreen"]),
];

impl Workspace {
    fn desktop_action(&mut self, id: &str, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.locked || self.sessions.active.as_deref() != Some(id) {
            return;
        }
        if let Action::Screenshot(save) = action {
            self.desktop_screenshot(save, cx);
            return;
        }
        if matches!(
            action,
            Action::Mode(_)
                | Action::Map
                | Action::Rate(_)
                | Action::Scale(_)
                | Action::Graphics(_)
                | Action::Resolution(_)
                | Action::Retina
        ) {
            self.save_display(id, action, w, cx);
            return;
        }
        let Some(d) = self.sessions.desktop.as_mut().filter(|d| d.id == id) else {
            return;
        };
        let Some(o) = self.sessions.desktop_settings.get_mut(id) else {
            return;
        };
        let result = (|| -> Result<(), &'static str> {
            match action {
                Action::Volume(_) | Action::Mute => {
                    if let Action::Volume(v) = action {
                        o.volume = v;
                        if v > 0 {
                            o.muted = false;
                        }
                    } else {
                        o.muted = !o.muted;
                    }
                    d.audio.gain(o);
                    if let Some(control) = &d.volume_control {
                        control.sync(o, w, cx);
                    }
                }
                Action::ReadOnly => {
                    d.release();
                    o.read_only = !o.read_only;
                    o.capture = false;
                }
                Action::Screenshot(_) => unreachable!(),
                Action::Mode(_)
                | Action::Map
                | Action::Rate(_)
                | Action::Scale(_)
                | Action::Graphics(_)
                | Action::Resolution(_)
                | Action::Retina => unreachable!(),
                _ if o.read_only => return Ok(()),
                Action::Capture => {
                    d.release();
                    o.capture = !o.capture;
                }
                Action::Combo(names) => {
                    d.release();
                    for name in names {
                        d.press(name, None, true);
                    }
                    for name in names.iter().rev() {
                        d.press(name, None, false);
                    }
                }
                Action::Type | Action::Send => {
                    let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) else {
                        return Ok(());
                    };
                    if matches!(action, Action::Send) {
                        d.send(DesktopInput::Clipboard { text })?;
                    } else {
                        let mut chunk = String::new();
                        for c in text.chars() {
                            if chunk.len() + c.len_utf8() > 256 {
                                d.send(DesktopInput::Text {
                                    text: std::mem::take(&mut chunk),
                                })?;
                            }
                            chunk.push(c);
                        }
                        if !chunk.is_empty() {
                            d.send(DesktopInput::Text { text: chunk })?;
                        }
                    }
                }
                Action::Receive => {
                    if let Some(text) = d
                        .surface
                        .as_ref()
                        .ok_or("Remote desktop disconnected")?
                        .clipboard_text()?
                    {
                        cx.write_to_clipboard(ClipboardItem::new_string(text));
                    }
                }
            }
            Ok(())
        })();
        if let Err(err) = result {
            self.show_error(err.into(), cx);
        }
        if !matches!(action, Action::Mute | Action::Volume(_) | Action::ReadOnly) {
            self.sessions.focus.focus(w, cx);
        }
        cx.notify();
    }

    pub(super) fn desktop_toolbar(
        &self,
        id: &str,
        tab: &Value,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let d = self.sessions.desktop.as_ref();
        let is_rdp = tab["sessionType"] == "rdp";
        let profile = self
            .store
            .profiles
            .iter()
            .find(|v| v["id"] == tab["profileId"]);
        let standard = is_rdp
            && self.sessions.snapshot["sessions"][id]["rdpStandardSecurity"]
                .as_bool()
                .unwrap_or_else(|| profile.is_some_and(|v| v["rdpStandardSecurity"] == true));
        let ready = d.is_some_and(|d| d.size.0 > 0);
        let settings = self.sessions.desktop_settings.get(id);
        let read_only = settings.is_some_and(|o| o.read_only);
        let capture = settings.is_some_and(|o| o.capture);
        let mode = settings.map(|o| o.view_mode.as_str()).unwrap_or("fit");
        let tool = |key: &'static str, glyph: &'static str, label: &'static str| {
            p.icon_button(key)
                .ghost()
                .size(unit(24.))
                .p_0()
                .accessibility_label(label)
                .tooltip(label)
                .child(icon(glyph, 14., p.muted))
        };
        let menu = |button: Button, items: Vec<(&'static str, Action, bool)>| {
            let view = cx.weak_entity();
            let id = id.to_owned();
            button.dropdown_menu(move |mut m, _, _| {
                for &(label, action, checked) in &items {
                    let view = view.clone();
                    let id = id.clone();
                    m = m.item(PopupMenuItem::new(label).checked(checked).on_click(
                        move |_, w, cx| {
                            let _ = view.update(cx, |ws, cx| ws.desktop_action(&id, action, w, cx));
                        },
                    ));
                }
                m
            })
        };
        let capture_title = if capture {
            tr(zh, "快捷键：远端", "Shortcuts remote")
        } else {
            tr(zh, "快捷键：本地", "Shortcuts local")
        };
        let capture_id = id.to_owned();
        let owner = cx.weak_entity();
        let selects = self.display_selects(id, is_rdp, profile, ready, cx);
        let settings_id = id.to_owned();
        let busy = d.is_none() || settings.is_none_or(|o| o.display_busy) || profile.is_none();
        let switches = [
            (
                "desktop-readonly",
                tr(zh, "只读模式", "Read-only mode"),
                read_only,
                !ready,
                Action::ReadOnly,
            ),
            (
                "desktop-retina",
                tr(zh, "Retina 高清缩放", "Retina HiDPI scaling"),
                settings.is_some_and(|o| o.retina),
                busy,
                Action::Retina,
            ),
            (
                "desktop-map",
                tr(zh, "Cmd 映射为 Ctrl", "Map Cmd to Ctrl"),
                settings.is_some_and(|o| o.map_cmd),
                busy,
                Action::Map,
            ),
        ];
        let disconnect = id.to_owned();
        let reconnect = id.to_owned();
        let display = [
            ("fit", tr(zh, "适应窗口", "Fit")),
            ("actual", tr(zh, "原大小", "Actual size")),
            ("stretch", tr(zh, "拉伸铺满", "Stretch")),
        ];
        let display_name = display
            .iter()
            .find(|(key, _)| *key == mode)
            .map(|x| x.1)
            .unwrap_or(display[0].1);
        let text = |id: &'static str, glyph: &'static str, title: &'static str| {
            p.action_button(id)
                .ghost()
                .h(unit(24.))
                .px(unit(6.))
                .text_size(crate::ui::text(12.))
                .child(icon(glyph, 14., p.muted))
                .label(title)
        };
        let connected = self.sessions.snapshot["sessions"][id]["connected"] == true;
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .min_h(unit(34.))
            .py(unit(4.))
            .px(unit(10.))
            .gap(unit(4.))
            .bg(p.panel)
            .border_b_1()
            .border_color(p.border)
            .child(icon("app-monitor", 14., p.muted))
            .child(
                div()
                    .max_w(unit(150.))
                    .truncate()
                    .text_size(crate::ui::text(12.))
                    .child(tab["title"].as_str().unwrap_or_default().to_owned()),
            )
            .when_some(d.filter(|_| ready), |el, d| {
                el.child(
                    div()
                        .text_size(crate::ui::text(11.))
                        .text_color(p.muted)
                        .child(format!("{} × {}", d.size.0, d.size.1)),
                )
            })
            .child(
                text("desktop-capture", "app-keyboard", capture_title)
                    .disabled(!ready || read_only)
                    .aria_selected(capture)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        ws.desktop_action(&capture_id, Action::Capture, w, cx)
                    })),
            )
            .child(menu(
                text(
                    "desktop-keys",
                    "app-command",
                    tr(zh, "发送按键", "Send keys"),
                )
                .disabled(!ready || read_only),
                COMBOS
                    .into_iter()
                    .map(|(label, keys)| (label, Action::Combo(keys), false))
                    .collect(),
            ))
            .child(menu(
                text("desktop-display", "app-monitor", display_name).disabled(!ready),
                display
                    .into_iter()
                    .map(|(k, title)| (title, Action::Mode(k), mode == k))
                    .chain(
                        [
                            ("keep", tr(zh, "保持远端分辨率", "Keep remote resolution")),
                            ("follow", tr(zh, "跟随窗口", "Follow window")),
                            ("2560x1440", "2560 × 1440"),
                            ("1920x1080", "1920 × 1080"),
                            ("1600x900", "1600 × 900"),
                            ("1440x900", "1440 × 900"),
                            ("1366x768", "1366 × 768"),
                            ("1280x800", "1280 × 800"),
                            ("1280x720", "1280 × 720"),
                        ]
                        .into_iter()
                        .map(|(k, title)| {
                            (
                                title,
                                Action::Resolution(k),
                                settings.is_some_and(|o| o.resolution == k),
                            )
                        }),
                    )
                    .chain([(
                        tr(zh, "高清屏缩放", "Retina scaling"),
                        Action::Retina,
                        settings.is_some_and(|o| o.retina),
                    )])
                    .collect(),
            ))
            .child(div().flex_1())
            .when(is_rdp && !standard && profile.is_some(), |d| {
                d.child(self.desktop_shares(tab, read_only, cx))
            })
            .when(is_rdp && !standard, |d| {
                if let (Some(control), Some(o)) = (
                    self.sessions
                        .desktop
                        .as_ref()
                        .and_then(|d| d.volume_control.as_ref()),
                    settings,
                ) {
                    d.child(control.menu(o, zh, p, cx))
                } else {
                    d
                }
            })
            .when(!standard, |d| {
                d.child(menu(
                    tool(
                        "desktop-clipboard",
                        "app-clipboard",
                        tr(zh, "剪贴板", "Clipboard"),
                    )
                    .disabled(!ready || read_only),
                    vec![
                        (
                            tr(zh, "键入剪贴板文本", "Type clipboard text"),
                            Action::Type,
                            false,
                        ),
                        (tr(zh, "发送剪贴板", "Send clipboard"), Action::Send, false),
                        (
                            tr(zh, "接收剪贴板", "Receive clipboard"),
                            Action::Receive,
                            false,
                        ),
                    ],
                ))
            })
            .child(
                gpui_kit::base::Popover::new("desktop-settings-popover")
                    .anchor(Anchor::TopRight)
                    .offset(unit(4.))
                    .trigger_with(move |_, _, _| {
                        p.icon_button("desktop-settings")
                            .ghost()
                            .size(unit(24.))
                            .p_0()
                            .accessibility_label(tr(zh, "设置", "Settings"))
                            .tooltip(tr(zh, "设置", "Settings"))
                            .child(icon("app-sliders", 14., p.muted))
                            .into_any_element()
                    })
                    .content(move |_, _, _| {
                        div()
                            .flex()
                            .flex_col()
                            .min_w(unit(212.))
                            .gap(unit(8.))
                            .p(unit(10.))
                            .rounded(unit(8.))
                            .bg(p.context_menu)
                            .border_1()
                            .border_color(p.menu_border)
                            .children(switches.into_iter().map(
                                |(id, label, checked, disabled, action)| {
                                    let view = owner.clone();
                                    let tab = settings_id.clone();
                                    div()
                                        .flex()
                                        .items_center()
                                        .justify_between()
                                        .gap(unit(10.))
                                        .min_h(unit(22.))
                                        .text_size(crate::ui::text(12.))
                                        .text_color(p.text)
                                        .child(label)
                                        .child(
                                            crate::ui::toggle::Toggle {
                                                id: id.into(),
                                                label: label.into(),
                                                checked,
                                                disabled,
                                                p,
                                            }
                                            .on_change(move |_, w, cx| {
                                                let _ = view.update(cx, |ws, cx| {
                                                    ws.desktop_action(&tab, action, w, cx)
                                                });
                                            }),
                                        )
                                },
                            ))
                            .child(selects)
                    }),
            )
            .child(menu(
                tool(
                    "desktop-screenshot",
                    "app-camera",
                    tr(zh, "截图", "Screenshot"),
                )
                .disabled(!ready),
                vec![
                    (
                        tr(zh, "复制截图", "Copy screenshot"),
                        Action::Screenshot(false),
                        false,
                    ),
                    (
                        tr(zh, "保存截图", "Save screenshot"),
                        Action::Screenshot(true),
                        false,
                    ),
                ],
            ))
            .child(
                tool(
                    "desktop-fullscreen",
                    if w.is_fullscreen() {
                        "app-minimize"
                    } else {
                        "app-actual-size"
                    },
                    tr(zh, "全屏", "Fullscreen"),
                )
                .on_click(|_, w, _| w.toggle_fullscreen()),
            )
            .child(
                tool(
                    "desktop-reconnect",
                    "app-rotate-ccw",
                    tr(zh, "重新连接", "Reconnect"),
                )
                .on_click(cx.listener(move |ws, _, w, cx| {
                    ws.snapshot_task(
                        commands::app_reconnect_tab(ws.store.app.clone(), reconnect.clone()),
                        false,
                        w,
                        cx,
                    )
                })),
            )
            .when(connected, |d| {
                d.child(
                    tool(
                        "desktop-disconnect",
                        "power",
                        tr(zh, "断开连接", "Disconnect"),
                    )
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        ws.snapshot_task(
                            commands::app_disconnect_tab(ws.store.app.clone(), disconnect.clone()),
                            false,
                            w,
                            cx,
                        )
                    })),
                )
            })
    }
}
