mod capture;
mod clipboard;
mod clipboard_menu;
mod display;
mod queue;
pub(super) use queue::Key;
mod resolution;
pub(super) mod volume;
use super::*;
use crate::ui::unit;
use gpui_kit::component::{
    Disableable,
    button::{Button, ButtonVariants},
    menu::DropdownMenu,
};

fn toolbar_button(
    p: crate::Palette,
    id: &'static str,
    glyph: &'static str,
    label: &'static str,
    selected: bool,
) -> Button {
    let color = if selected { p.highlight } else { p.muted };
    p.action_button(id)
        .rounded(unit(6.))
        .ghost()
        .h(unit(24.))
        .px(unit(8.))
        .gap(unit(5.))
        .accessibility_label(label)
        .text_color(color)
        .when(selected, |b| b.bg(p.highlight.opacity(0.14)))
        .child(icon(glyph, 14., color))
        .child(crate::ui::button::Size::Small.label(label))
}

#[derive(Clone, Copy)]
enum Action {
    Fullscreen,
    Combo(&'static [&'static str]),
    Capture,
    ReadOnly,
    Mode(&'static str),
    Rate(u32),
    Scale(u32),
    Graphics(&'static str),
    Layout(&'static str),
    Volume(u8),
    Mute,
    Resolution(&'static str),
    Custom(u16, u16),
    Retina,
    Type,
    Send,
    Receive,
    SyncClipboard,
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
    fn apply_desktop_action(
        &mut self,
        id: &str,
        action: Action,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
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
                Action::Fullscreen => {
                    d.release();
                    let fullscreen = &mut self.sessions.desktop_fullscreen;
                    if fullscreen.expanded || d.size.0 > 0 {
                        fullscreen.set(!fullscreen.expanded, w);
                    }
                }
                Action::ReadOnly => {
                    d.release();
                    d.entry.open = false;
                    o.read_only = !o.read_only;
                    o.capture = false;
                }
                Action::Mode(_)
                | Action::Map
                | Action::Rate(_)
                | Action::Scale(_)
                | Action::Layout(_)
                | Action::Graphics(_)
                | Action::Resolution(_)
                | Action::Custom(_, _)
                | Action::Retina => unreachable!(),
                _ if o.read_only && !matches!(action, Action::Receive | Action::SyncClipboard) => {
                    return Ok(());
                }
                Action::Capture => {
                    d.release();
                    o.capture = !o.capture;
                    d.shortcut_hint = o.capture.then(|| {
                        cx.spawn(async move |view, cx| {
                            cx.background_executor()
                                .timer(Duration::from_millis(4500))
                                .await;
                            let _ = view.update(cx, |ws, cx| ws.dismiss_shortcut_hint(cx));
                        })
                    });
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
                Action::SyncClipboard => {
                    o.sync_clipboard = !o.sync_clipboard;
                }
                Action::Type | Action::Send | Action::Receive => {
                    clipboard::apply(d, action, self.zh, cx)?;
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
        let connected = self.sessions.snapshot["sessions"][id]["connected"] == true;
        let settings = self.sessions.desktop_settings.get(id);
        let connecting = tab["status"] == "connecting"
            || settings.is_some_and(|o| o.connection_busy || o.connection_pending);
        let ready = connected && !connecting && d.is_some_and(|d| d.id == id && d.size.0 > 0);
        let read_only = settings.is_some_and(|o| o.read_only);
        let capture = settings.is_some_and(|o| o.capture);

        let tool = |key: &'static str, glyph: &'static str, label: &'static str| {
            p.icon_button(key)
                .ghost()
                .size(unit(24.))
                .p_0()
                .map(crate::ui::button_tip(label))
                .child(icon(glyph, 14., p.muted))
        };
        let generation = d.and_then(|d| d.surface.as_ref()).map(Surface::generation);
        let menu = |button: Button, items: Vec<(&'static str, Action, bool)>| {
            let view = cx.weak_entity();
            let id = id.to_owned();
            button.dropdown_menu(move |mut m, _, _| {
                for &(label, action, disabled) in &items {
                    let view = view.clone();
                    let id = id.clone();
                    m = m.item(
                        crate::ui::menu_action(label, false)
                            .disabled(disabled)
                            .on_click(move |_, w, cx| {
                                let _ = view.update(cx, |ws, cx| {
                                    if ws.sessions.snapshot["sessions"][&id]["connected"] != true
                                        || !ws.sessions.desktop.as_ref().is_some_and(|d| {
                                            d.id == id
                                                && d.size.0 > 0
                                                && d.surface.as_ref().is_some_and(|s| {
                                                    !s.closed()
                                                        && Some(s.generation()) == generation
                                                })
                                        })
                                    {
                                        return;
                                    }
                                    ws.desktop_action(&id, action, w, cx)
                                });
                            }),
                    );
                }
                m
            })
        };
        let expanded = self.sessions.desktop_expanded();
        let fullscreen_id = id.to_owned();
        let capture_title = if capture {
            tr(zh, "快捷键：远端", "Shortcuts: Remote")
        } else {
            tr(zh, "快捷键：本地", "Shortcuts: Local")
        };
        let capture_id = id.to_owned();
        let owner = cx.weak_entity();
        let selects = self.display_selects(id, is_rdp, standard, profile, connected && !ready, cx);
        let settings_id = id.to_owned();
        let busy = d.is_none() || settings.is_none() || profile.is_none();
        let switches = [
            (
                "desktop-readonly",
                "app-eye",
                tr(zh, "只读模式", "Read-only mode"),
                read_only,
                settings.is_none(),
                Action::ReadOnly,
            ),
            (
                "desktop-settings-retina",
                "app-monitor",
                tr(zh, "Retina 高清缩放", "Retina HiDPI scaling"),
                settings.is_some_and(|o| o.retina),
                busy || settings.is_some_and(|o| o.pending.contains(&Key::Retina)),
                Action::Retina,
            ),
            (
                "desktop-map",
                "app-keyboard",
                tr(zh, "Cmd 映射为 Ctrl", "Map Cmd to Ctrl"),
                settings.is_some_and(|o| o.map_cmd),
                busy || settings.is_some_and(|o| o.pending.contains(&Key::Map)),
                Action::Map,
            ),
        ];
        let disconnect = id.to_owned();
        let reconnect = id.to_owned();
        let title = if self.store.preferences["maskConnectionAddresses"] == true {
            if is_rdp { "RDP" } else { "VNC" }
        } else {
            tab["title"].as_str().unwrap_or_default()
        }
        .to_owned();
        div()
            .flex()
            .flex_none()
            .flex_wrap()
            .items_center()
            .min_h(unit(34.))
            .py(unit(4.))
            .px(unit(10.))
            .gap(unit(4.))
            .bg(p.sidebar)
            .border_b_1()
            .border_color(p.border)
            .child(icon(
                if is_rdp { "app-rdp" } else { "app-vnc" },
                14.,
                p.muted,
            ))
            .child(
                div()
                    .max_w(unit(150.))
                    .truncate()
                    .text_size(crate::ui::text(12.))
                    .child(if is_rdp { "RDP" } else { "VNC" })
                    .id("desktop-protocol")
                    .tooltip(move |w, cx| crate::ui::compact_tip(title.clone(), w, cx)),
            )
            .when(is_rdp && !standard, |el| {
                el.child(
                    div()
                        .id("desktop-tls")
                        .test_support()
                        .child(icon(
                            "app-lock",
                            12.,
                            if connected { p.success } else { p.muted },
                        ))
                        .tooltip(move |w, cx| {
                            crate::ui::compact_tip(tr(zh, "TLS 加密连接", "TLS encrypted"), w, cx)
                        }),
                )
            })
            .when_some(d.filter(|_| ready), |el, d| {
                let (width, height) = d.size;
                let mut label = format!("{width}×{height}");
                let mut hint = label.clone();
                if let Some(scale) = settings.and_then(|o| d.scale_label(o, w)) {
                    label.push_str(&format!(" · {scale}"));
                    hint = if zh {
                        format!("远端 {width} × {height} · 窗口缩放 {scale}")
                    } else {
                        format!("Remote {width} × {height} · Window zoom {scale}")
                    };
                }
                el.child(
                    div()
                        .id("desktop-resolution-status")
                        .test_support()
                        .font(crate::ui::mono(cx))
                        .whitespace_nowrap()
                        .text_size(crate::ui::text(11.))
                        .text_color(p.muted)
                        .tooltip(move |w, cx| crate::ui::compact_tip(hint.clone(), w, cx))
                        .child(label),
                )
            })
            .child(
                div()
                    .mx(unit(4.))
                    .w(unit(1.))
                    .h(unit(15.))
                    .bg(p.border_default),
            )
            .child(
                div()
                    .relative()
                    .child(
                        toolbar_button(
                            p,
                            "desktop-capture",
                            "app-keyboard",
                            capture_title,
                            capture,
                        )
                        .disabled(!ready || read_only)
                        .aria_selected(capture)
                        .when(capture, |b| b.child(icon("app-lock", 12., p.muted)))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            ws.desktop_action(&capture_id, Action::Capture, w, cx)
                        })),
                    )
                    .when(
                        capture && d.is_some_and(|d| d.shortcut_hint.is_some()),
                        |el| el.child(deferred(self.shortcut_hint(capture_title, cx))),
                    ),
            )
            .child(menu(
                toolbar_button(
                    p,
                    "desktop-keys",
                    "app-command",
                    tr(zh, "发送按键", "Send keys"),
                    false,
                )
                .disabled(!ready || read_only),
                COMBOS
                    .into_iter()
                    .map(|(label, keys)| (label, Action::Combo(keys), false))
                    .chain([(
                        tr(zh, "将剪贴板按键输入", "Type clipboard as keystrokes"),
                        Action::Type,
                        settings.is_some_and(|o| o.pending.contains(&Key::Type)),
                    )])
                    .collect(),
            ))
            .child(self.resolution_menu(id, busy, is_rdp, cx))
            .when(
                is_rdp && profile.is_some_and(|p| p["rdpMonitorLayout"] == "dual"),
                |el| {
                    let selected = d.map(|d| d.monitor).unwrap_or_default();
                    let tab_id = id.to_owned();
                    el.child(
                        crate::ui::segmented::Segments {
                            key: "desktop-monitors",
                            selected: selected as usize,
                            neutral: true,
                            titles: [tr(zh, "全部", "All"), "1", "2"],
                            font: 11.,
                            palette: p,
                            disabled: [false; 3],
                        }
                        .layout_control(
                            tr(zh, "显示器视图", "Monitor view"),
                            [
                                "desktop-monitor-all",
                                "desktop-monitor-1",
                                "desktop-monitor-2",
                            ],
                            (
                                Some(90.),
                                18.,
                                2.,
                                2.,
                                crate::ui::segmented::SegmentShape::Control,
                            ),
                            None,
                            cx,
                            move |ws, index, cx| {
                                if !ws.store.locked
                                    && ws.sessions.active.as_ref() == Some(&tab_id)
                                    && let Some(d) =
                                        ws.sessions.desktop.as_mut().filter(|d| d.id == tab_id)
                                {
                                    d.release();
                                    d.monitor =
                                        [Monitor::All, Monitor::First, Monitor::Second][index];
                                    cx.notify();
                                }
                            },
                        ),
                    )
                },
            )
            .when_some(d, |el, desktop| {
                let field = desktop.entry.field.clone();
                el.child(
                    toolbar_button(
                        p,
                        "desktop-type-text",
                        "app-square-pen",
                        tr(zh, "输入文本", "Type text"),
                        desktop.entry.open,
                    )
                    .track_focus(&desktop.entry.trigger)
                    .aria_expanded(desktop.entry.open)
                    .disabled(!ready || read_only)
                    .on_click(
                        cx.listener(move |ws, _, w, cx| {
                            ws.desktop_text_action(&field, false, w, cx)
                        }),
                    ),
                )
            })
            .child(div().flex_1())
            .child(self.desktop_stats(id, is_rdp, standard, ready, w, cx))
            .when(is_rdp && !standard && profile.is_some(), |d| {
                d.child(self.desktop_shares(tab, cx))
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
                d.child(self.desktop_clipboard_menu(id, is_rdp, ready, cx))
            })
            .child(
                gpui_kit::base::Popover::new("desktop-settings-popover")
                    .anchor(Anchor::TopRight)
                    .offset(unit(6.))
                    .trigger_with(move |open, _, _| {
                        let button = p
                            .icon_button("desktop-settings")
                            .ghost()
                            .rounded(unit(6.))
                            .when(open, |b| b.bg(p.accent_muted))
                            .size(unit(24.))
                            .p_0()
                            .map(crate::ui::button_tip(tr(zh, "设置", "Settings")))
                            .child(icon(
                                "app-sliders",
                                14.,
                                if open { p.highlight } else { p.muted },
                            ));
                        PopoverTrigger {
                            key: "desktop-toolbar-focus",
                            button,
                            open,
                            disabled: false,
                        }
                        .into_any_element()
                    })
                    .content(move |_, _, _| {
                        div()
                            .flex()
                            .flex_col()
                            .min_w(unit(212.))
                            .gap(unit(6.))
                            .p(unit(8.))
                            .rounded(unit(8.))
                            .bg(p.context_menu)
                            .border_1()
                            .border_color(p.menu_border)
                            .children(switches.into_iter().flat_map(
                                |(id, glyph, label, checked, disabled, action)| {
                                    let view = owner.clone();
                                    let tab = settings_id.clone();
                                    [
                                        div()
                                            .flex()
                                            .items_center()
                                            .justify_between()
                                            .gap(unit(10.))
                                            .min_h(unit(22.))
                                            .text_size(crate::ui::text(11.))
                                            .text_color(p.text)
                                            .child(
                                                div()
                                                    .flex()
                                                    .items_center()
                                                    .gap(unit(6.))
                                                    .child(icon(glyph, 14., p.muted))
                                                    .child(label),
                                            )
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
                                            ),
                                        div().flex_none().h(unit(1.)).bg(p.border),
                                    ]
                                },
                            ))
                            .child(selects)
                    }),
            )
            .child(self.screenshot_menu(id, ready, cx))
            .child(
                div()
                    .flex_none()
                    .w(unit(1.))
                    .h(unit(15.))
                    .mx(unit(4.))
                    .bg(p.border_strong),
            )
            .child(
                tool(
                    "desktop-fullscreen",
                    if expanded {
                        "app-minimize"
                    } else {
                        "app-actual-size"
                    },
                    if expanded {
                        tr(zh, "退出全屏", "Exit fullscreen")
                    } else {
                        tr(zh, "全屏", "Fullscreen")
                    },
                )
                .disabled(
                    (!ready && !expanded)
                        || settings.is_some_and(|o| o.pending.contains(&Key::Fullscreen)),
                )
                .on_click(cx.listener(move |ws, _, w, cx| {
                    ws.desktop_action(&fullscreen_id, Action::Fullscreen, w, cx)
                })),
            )
            .child(
                tool(
                    "desktop-reconnect",
                    "app-rotate-ccw",
                    tr(zh, "重连", "Reconnect"),
                )
                .disabled(connecting)
                .on_click(cx.listener(move |ws, _, w, cx| {
                    ws.desktop_connection_task(
                        &reconnect,
                        commands::app_reconnect_tab(ws.store.app.clone(), reconnect.clone()),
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
                    .disabled(connecting)
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        ws.desktop_connection_task(
                            &disconnect,
                            commands::app_disconnect_tab(ws.store.app.clone(), disconnect.clone()),
                            w,
                            cx,
                        )
                    })),
                )
            })
    }
}

#[cfg(test)]
pub(super) mod tests {
    pub(in crate::session::desktop) fn ready_desktop(
        view: &gpui_kit::Entity<crate::Workspace>,
        cx: &mut gpui_kit::VisualTestContext,
    ) {
        cx.update(|w, cx| {
            crate::visual::connected_workspace(view, w, cx);
            view.update(cx, |ws, cx| {
                ws.sessions
                    .tabs
                    .iter_mut()
                    .find(|t| t["id"] == "terminal-demo")
                    .unwrap()["sessionType"] = "vnc".into();
                ws.sync_desktop(w, cx);
                ws.sessions.desktop.as_mut().unwrap().size = (800, 600);
                cx.notify();
            });
        });
    }

    #[gpui_kit::test]
    fn shortcut_hint_dismissal_does_not_release_capture(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        use std::time::Duration;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        ready_desktop(&view, cx);
        for manual in [true, false] {
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.click("desktop-capture", cx);
                w.render_frame(cx);
                assert!(w.try_find("desktop-shortcut-hint").is_some());
                if manual {
                    w.click("desktop-shortcut-dismiss", cx);
                }
            });
            cx.run_until_parked();
            cx.executor().advance_clock(Duration::from_millis(4499));
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(w.try_find("desktop-shortcut-hint").is_some(), !manual);
            });
            cx.executor().advance_clock(Duration::from_millis(1));
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.try_find("desktop-shortcut-hint").is_none());
                assert!(view.read(cx).desktop_captures(w));
                w.click("desktop-capture", cx);
                w.render_frame(cx);
                assert!(!view.read(cx).desktop_captures(w));
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn resize_feedback_times_out_and_clears_on_new_frame(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        use std::time::Duration;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        ready_desktop(&view, cx);
        let start = |cx: &mut gpui_kit::VisualTestContext| {
            cx.update(|_, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions
                        .desktop
                        .as_mut()
                        .unwrap()
                        .resize
                        .show_feedback(true, cx)
                })
            });
            cx.run_until_parked();
        };
        start(cx);
        for (seconds, expected) in [
            (9, Some("等待远端调整分辨率…")),
            (1, Some("远端分辨率未变化")),
            (4, None),
        ] {
            cx.executor().advance_clock(Duration::from_secs(seconds));
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(
                    view.read(cx)
                        .sessions
                        .desktop
                        .as_ref()
                        .unwrap()
                        .resize
                        .message(true),
                    expected
                );
                assert_eq!(
                    w.try_find("desktop-resize-feedback").is_some(),
                    expected.is_some()
                );
            });
        }
        start(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, _| {
                ws.sessions
                    .desktop
                    .as_mut()
                    .unwrap()
                    .resize
                    .clear_feedback()
            })
        });
        cx.executor().advance_clock(Duration::from_secs(11));
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx)
                    .sessions
                    .desktop
                    .as_ref()
                    .unwrap()
                    .resize
                    .message(true),
                None
            )
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn desktop_resolution_menu_opens_with_custom_size(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        ready_desktop(&view, cx);
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("desktop-display", cx);
            w.render_frame(cx);
            assert!(w.try_find("desktop-resolution-panel").is_some());
            assert!(w.try_find("desktop-custom-apply").is_some());
            assert!(w.try_find("desktop-retina").is_some());
            assert!(w.try_find("match-local").is_none());
            w.press("escape", cx);
            w.render_frame(cx);
            assert!(w.try_find("desktop-resolution-panel").is_none());
            assert_eq!(w.find("desktop-display").focused(), Some(true));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn tls_indicator_tracks_protocol_and_standard_security(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        ready_desktop(&view, cx);
        cx.update(|w, cx| {
            for (protocol, standard, visible) in [
                ("vnc", false, false),
                ("rdp", false, true),
                ("rdp", true, false),
            ] {
                view.update(cx, |ws, cx| {
                    ws.sessions.tabs[0]["sessionType"] = protocol.into();
                    ws.sessions.snapshot["sessions"]["terminal-demo"]["rdpStandardSecurity"] =
                        standard.into();
                    cx.notify();
                });
                w.render_frame(cx);
                assert_eq!(w.try_find("desktop-tls").is_some(), visible);
            }
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn desktop_monitor_selection_tracks_layout(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        ready_desktop(&view, cx);
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("desktop-monitor-all").is_none());
            view.update(cx, |ws, cx| {
                ws.sessions.tabs[0]["sessionType"] = "rdp".into();
                ws.store.profiles[0]["rdpMonitorLayout"] = "dual".into();
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(
                w.find("desktop-monitor-all").bounds().size.height,
                gpui_kit::px(18.)
            );
            assert_eq!(w.find("desktop-monitor-all").selected(), Some(true));
            for (id, offset) in [("desktop-monitor-1", 0), ("desktop-monitor-2", 400)] {
                w.click(id, cx);
                w.render_frame(cx);
                assert_eq!(w.find(id).selected(), Some(true));
                let d = view.read(cx).sessions.desktop.as_ref().unwrap();
                assert_eq!(d.monitor.region(d.size), (offset, (400, 600)));
            }
            for (key, id) in [
                ("right", "desktop-monitor-all"),
                ("left", "desktop-monitor-2"),
            ] {
                w.press(key, cx);
                w.render_frame(cx);
                assert_eq!(w.find(id).selected(), Some(true));
                assert_eq!(w.find(id).focused(), Some(true));
            }
            view.update(cx, |ws, cx| {
                ws.store.profiles[0]["rdpMonitorLayout"] = "single".into();
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find("desktop-monitor-all").is_none());
            let d = view.read(cx).sessions.desktop.as_ref().unwrap();
            assert_eq!(d.monitor.region(d.size), (0, (800, 600)));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn desktop_text_entry_keeps_unsent_unicode(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{Focusable, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        ready_desktop(&view, cx);
        let field = cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("desktop-type-text", cx);
            view.read(cx)
                .sessions
                .desktop
                .as_ref()
                .unwrap()
                .entry
                .field
                .clone()
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(field.read(cx).focus_handle(cx).is_focused(w));
            field.update(cx, |input, cx| input.set_value("中".repeat(86), w, cx));
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("desktop-text-limit").is_some());
            w.press("enter", cx);
            assert!(view.read(cx).error.is_none());
        });
        cx.simulate_keystrokes("escape");
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("desktop-text-panel").is_none());
            assert!(
                view.read(cx)
                    .sessions
                    .desktop
                    .as_ref()
                    .unwrap()
                    .entry
                    .trigger
                    .is_focused(w)
            );
            w.click("desktop-type-text", cx);
            assert_eq!(field.read(cx).value().len(), 258);
            field.update(cx, |input, cx| {
                input.set_value(format!("{}a", "中".repeat(85)), w, cx)
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("desktop-text-limit").is_none());
            w.click("desktop-text-send", cx);
            assert_eq!(
                view.read(cx).error.as_deref(),
                Some("Remote desktop disconnected")
            );
            assert_eq!(field.read(cx).value().len(), 256);
            assert!(view.read(cx).sessions.desktop.as_ref().unwrap().entry.open);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn desktop_fullscreen_restores_window_and_tabs(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        ready_desktop(&view, cx);
        for inherited in [true, false] {
            cx.update(|w, cx| {
                if inherited {
                    w.toggle_fullscreen();
                }
                w.render_frame(cx);
                assert!(w.try_find(("tab", 1usize)).is_some());
                assert!(w.try_find("transfer-queue").is_some());
                w.click("desktop-fullscreen", cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.is_fullscreen());
                assert!(w.try_find(("tab", 1usize)).is_none());
                assert!(w.try_find("transfer-queue").is_none());
                assert!(w.try_find("desktop-fullscreen").is_some());
            });
            cx.simulate_keystrokes("shift-escape");
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(w.is_fullscreen(), inherited);
                assert!(w.try_find(("tab", 1usize)).is_some());
                assert!(w.try_find("transfer-queue").is_some());
                assert!(!view.read(cx).sessions.desktop_expanded());
                if inherited {
                    w.toggle_fullscreen();
                }
            });
        }
        for disconnect in [false, true] {
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions.active = Some("terminal-demo".into());
                    ws.sync_desktop(w, cx);
                    ws.sessions.desktop.as_mut().unwrap().size = (800, 600);
                    ws.sessions
                        .desktop_settings
                        .get_mut("terminal-demo")
                        .unwrap()
                        .capture = true;
                    cx.notify();
                });
                w.render_frame(cx);
                w.click("desktop-fullscreen", cx);
            });
            cx.run_until_parked();
            cx.update(|w, cx| {
                assert!(w.is_fullscreen());
                view.update(cx, |ws, cx| {
                    if disconnect {
                        ws.sessions.snapshot["sessions"]["terminal-demo"]["connected"] =
                            false.into();
                    } else {
                        ws.sessions.active = None;
                    }
                    cx.notify();
                });
                w.render_frame(cx);
                assert!(!w.is_fullscreen());
                assert!(!view.read(cx).sessions.desktop_settings["terminal-demo"].capture);
                assert!(!view.read(cx).sessions.desktop_expanded());
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
