use crate::{Page, Workspace, icon, tabs::Tab, tr};
use gpui_kit::{
    base::{Transition, animation::cubic_bezier, transition},
    component::{
        Sizable, TitleBar,
        button::{Button, ButtonVariants},
        menu::{DropdownMenu, PopupMenuItem},
    },
    prelude::*,
    *,
};
use std::time::Duration;

/// A selected navigation item retains its highlight when the pointer leaves.
/// Other buttons use the shorter hover transition from foundations.css.
#[derive(IntoElement)]
pub(crate) struct HoverButton {
    button: Stateful<Div>,
    selected: Option<bool>,
    style: Box<dyn FnOnce(Stateful<Div>, f32) -> Stateful<Div>>,
}

impl HoverButton {
    pub(crate) fn new(
        button: Stateful<Div>,
        style: impl FnOnce(Stateful<Div>, f32) -> Stateful<Div> + 'static,
    ) -> Self {
        Self {
            button,
            selected: None,
            style: Box::new(style),
        }
    }

    fn sidebar(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }
}

impl RenderOnce for HoverButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = Element::id(&self.button).expect("interactive button id");
        let (hovered, amount) = window.with_element_namespace(id, |window| {
            let hovered = window.use_keyed_state("pointer-in", cx, |_, _| false);
            let target = if self.selected == Some(true) || *hovered.read(cx) {
                1.
            } else {
                0.
            };
            let policy = if self.selected.is_some() {
                Transition::new(Duration::from_millis(180)).ease(cubic_bezier(0.42, 0., 0.58, 1.))
            } else {
                Transition::new(Duration::from_millis(120)).ease(cubic_bezier(0., 0., 0.58, 1.))
            };
            (hovered, transition("highlight", target, policy, window, cx))
        });
        (self.style)(self.button, amount)
            .on_hover(move |inside, _, cx| {
                hovered.update(cx, |state, cx| {
                    *state = *inside;
                    cx.notify();
                });
            })
            .test_support()
    }
}

impl Page {
    fn item(self, zh: bool) -> (&'static str, &'static str) {
        match self {
            Self::Overview => ("material-dashboard", tr(zh, "概览", "Overview")),
            Self::Connections => (
                "material-settings_ethernet",
                tr(zh, "连接管理器", "Connection Manager"),
            ),
            Self::Proxies => ("app-shield", tr(zh, "代理与隧道", "Proxies & Tunnels")),
            Self::Commands => ("material-terminal", tr(zh, "命令管理器", "Command Manager")),
            Self::Keys => ("material-key", tr(zh, "密钥管理器", "Key Manager")),
            Self::Background => ("app-history", tr(zh, "后台会话", "Background Sessions")),
            Self::Records => ("material-description", tr(zh, "调用记录", "Call records")),
            Self::Transfers => ("app-transfer", tr(zh, "文件传输", "File transfer")),
            Self::Settings => ("material-settings", tr(zh, "设置", "Settings")),
        }
    }

    pub fn title(self, zh: bool) -> &'static str {
        self.item(zh).1
    }
}

impl Workspace {
    pub fn menubar(&self, w: &Window, cx: &Context<Self>) -> TitleBar {
        let p = self.palette;
        let zh = self.zh;
        let view = cx.weak_entity();
        let menu = |label: &'static str| {
            Button::new(label)
                .ghost()
                .small()
                .h(px(28.))
                .rounded_none()
                .font_weight(FontWeight::NORMAL)
                .px(px(7.))
                .child(div().text_size(px(12.)).line_height(px(14.)).child(label))
        };
        let file = menu(tr(zh, "文件", "File")).dropdown_menu(move |menu, _, _| {
            let edit = view.clone();
            let mut menu = menu.item(
                PopupMenuItem::new(tr(zh, "新建连接", "New Connection")).on_click(
                    move |_, window, cx| {
                        let _ =
                            edit.update(cx, |this, cx| this.edit_profile(None, false, window, cx));
                    },
                ),
            );
            for page in [Page::Connections, Page::Commands] {
                let view = view.clone();
                menu = menu.item(
                    PopupMenuItem::new(page.title(zh)).on_click(move |_, _, cx| {
                        let _ = view.update(cx, |this, cx| this.navigate(page, cx));
                    }),
                );
            }
            menu.separator().item(
                PopupMenuItem::new(tr(zh, "退出", "Quit"))
                    .on_click(|_, window, _| window.remove_window()),
            )
        });
        let view = cx.weak_entity();
        let options = menu(tr(zh, "视图", "View")).dropdown_menu(move |menu, _, _| {
            let reload = view.clone();
            let sidebar = view.clone();
            let focus = view.clone();
            menu.item(
                PopupMenuItem::new(tr(zh, "重新加载", "Reload")).on_click(move |_, _, cx| {
                    let _ = reload.update(cx, |this, cx| {
                        if let Err(error) = this.store.reload() {
                            this.show_error(error, cx);
                        }
                        cx.notify();
                    });
                }),
            )
            .separator()
            .item(
                PopupMenuItem::new(tr(zh, "切换侧边栏", "Toggle Sidebar")).on_click(
                    move |_, _, cx| {
                        let _ = sidebar.update(cx, |this, cx| {
                            this.collapsed = !this.collapsed;
                            cx.notify();
                        });
                    },
                ),
            )
            .item(
                PopupMenuItem::new(tr(zh, "专注模式", "Focus Mode")).on_click(move |_, _, cx| {
                    let _ = focus.update(cx, |this, cx| {
                        this.focus_mode = !this.focus_mode;
                        cx.notify();
                    });
                }),
            )
        });
        let window = menu(tr(zh, "窗口", "Window")).dropdown_menu(move |menu, w, _| {
            let maximize = if w.is_maximized() {
                tr(zh, "还原", "Restore")
            } else {
                tr(zh, "最大化", "Maximize")
            };
            menu.item(
                PopupMenuItem::new(tr(zh, "最小化", "Minimize"))
                    .on_click(|_, w, _| w.minimize_window()),
            )
            .item(PopupMenuItem::new(maximize).on_click(|_, w, _| w.zoom_window()))
            .separator()
            .item(
                PopupMenuItem::new(tr(zh, "关闭窗口", "Close Window"))
                    .on_click(|_, w, _| w.remove_window()),
            )
        });
        let control = |id: &'static str, name: &'static str, label: &'static str, area| {
            div()
                .id(id)
                .role(Role::Button)
                .aria_label(label)
                .window_control_area(area)
                .flex()
                .items_center()
                .justify_center()
                .w(px(40.))
                .h(px(28.))
                .cursor_pointer()
                .hover(move |s| {
                    s.bg(if id == "win-close" {
                        p.danger
                    } else {
                        p.active
                    })
                })
                .child(icon(name, 10., p.text))
        };
        let maximized = w.is_maximized();
        TitleBar::new()
            .window_controls(false)
            .h(px(28.))
            .bg(p.sidebar)
            .pl(px(7.))
            .text_size(px(12.))
            .border_b_1()
            .border_color(p.border_default)
            .child(div().flex().items_center().when(!self.store.locked, |d| {
                d.child(file).child(options).child(window)
            }))
            .child(
                div()
                    .flex_1()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .child(
                        control(
                            "win-min",
                            "app-window-minimize",
                            tr(zh, "最小化", "Minimize"),
                            WindowControlArea::Min,
                        )
                        .on_click(|_, w, _| w.minimize_window()),
                    )
                    .child(
                        control(
                            "win-max",
                            if maximized {
                                "app-window-restore"
                            } else {
                                "app-window-maximize"
                            },
                            if maximized {
                                tr(zh, "还原", "Restore")
                            } else {
                                tr(zh, "最大化", "Maximize")
                            },
                            WindowControlArea::Max,
                        )
                        .on_click(|_, w, _| w.zoom_window()),
                    )
                    .child(
                        control(
                            "win-close",
                            "app-close",
                            tr(zh, "关闭", "Close"),
                            WindowControlArea::Close,
                        )
                        .on_click(|_, w, _| w.remove_window()),
                    ),
            )
    }

    pub fn sidebar(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let collapsed = self.collapsed;
        let soften = !p.dark
            && self.store.preferences["theme"] != "codex-light"
            && self.store.preferences["theme"] != "codex-dark";
        let item = |name: &'static str, label: &'static str, page: Option<Page>| {
            let active = page == Some(self.page);
            let button = div()
                .id(SharedString::from(format!("sidebar-{name}")))
                .role(Role::Button)
                .aria_label(label)
                .aria_selected(active)
                .focusable()
                .tab_stop(true)
                .flex()
                .items_center()
                .flex_shrink_0()
                .w_full()
                .h(px(if collapsed { 44. } else { 40. }))
                .gap(px(12.))
                .text_size(px(13.5))
                .line_height(px(18.9))
                .font_weight(FontWeight::MEDIUM)
                .cursor_pointer()
                .when(collapsed, |d| d.justify_center())
                .when(!collapsed, |d| d.rounded(px(8.)).px(px(14.)))
                .when(active && collapsed, |d| {
                    d.border_l_2().border_color(p.text).rounded_r(px(7.))
                })
                .focus_visible(move |s| {
                    s.text_color(p.text).shadow(vec![
                        BoxShadow::new(px(0.), px(0.), p.focus_ring).spread_radius(px(2.)),
                    ])
                })
                .tooltip(move |w, cx| {
                    gpui_kit::component::tooltip::Tooltip::new(label).build(w, cx)
                })
                .on_click(cx.listener(move |this, _, _, cx| match page {
                    Some(page) => this.navigate(page, cx),
                    None => cx.open_url("https://github.com/St0ff3l/fileterm"),
                }));
            HoverButton::new(button, move |d, amount| {
                let color = if soften {
                    p.text.blend(p.sidebar.opacity(0.12 * (1. - amount)))
                } else {
                    p.text
                };
                d.bg(p.selected.opacity(amount))
                    .text_color(color)
                    .child(icon(name, if collapsed { 19. } else { 18. }, color))
                    .when(!collapsed, |d| d.child(div().truncate().child(label)))
            })
            .sidebar(active)
        };
        let pages = [
            Page::Overview,
            Page::Connections,
            Page::Proxies,
            Page::Commands,
            Page::Keys,
            Page::Background,
            Page::Records,
            Page::Transfers,
            Page::Settings,
        ];
        div()
            .relative()
            .flex()
            .flex_col()
            .h_full()
            .flex_none()
            .w(px(if collapsed { 44. } else { self.sidebar_width }))
            .pt(px(24.))
            .pb(px(16.))
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .when(!collapsed, |d| d.px(px(16.)))
            .child(
                div()
                    .id("nav")
                    .role(Role::Navigation)
                    .flex()
                    .flex_col()
                    .gap(px(if collapsed { 8. } else { 5. }))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(pages.map(|page| {
                        let (name, label) = page.item(self.zh);
                        item(name, label, Some(page))
                    })),
            )
            .child(
                div()
                    .border_t_1()
                    .border_color(p.border)
                    .pt(px(if collapsed { 8. } else { 16. }))
                    // Include the original gap before the update hint.
                    .pb(px(if collapsed { 14. } else { 12. }))
                    .child(item("material-star", "GitHub", None)),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .bottom_0()
                    .right(px(-3.))
                    .w(px(6.))
                    .cursor_col_resize()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|this, _, _, _| this.resizing = true),
                    ),
            )
    }

    pub fn tabs(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let compact = self.store.preferences["compactTabBar"] == true;
        let height = if compact { 36. } else { 48. };
        let tool = |name: &'static str, label: &'static str| {
            Button::new(name)
                .ghost()
                .small()
                .size(px(if name == "app-plus" { 28. } else { 30. }))
                .p_0()
                .flex_shrink_0()
                .rounded(px(if name == "app-plus" { 6. } else { 4. }))
                .when(name == "app-plus", |d| d.ml(px(6.)))
                .when(name == "close_fullscreen", |d| d.bg(p.hover))
                .accessibility_label(label)
                .tooltip(label)
                .child(icon(
                    name,
                    15.,
                    if name == "app-plus" { p.faint } else { p.muted },
                ))
        };
        let selected_index = self.sessions.selected();
        let in_session = self.sessions.active.is_some();
        let tab = |index: usize, entry: &Tab| {
            let selected = selected_index == index;
            let label = match entry {
                Tab::Home(_) => tr(zh, "新建标签", "New Tab"),
                Tab::Session(id) => self
                    .sessions
                    .tabs
                    .iter()
                    .find(|tab| tab["id"] == *id)
                    .and_then(|tab| tab["title"].as_str())
                    .unwrap_or_default(),
            }
            .to_owned();
            div()
                .id(("tab", index))
                .role(Role::Tab)
                .aria_selected(selected)
                .aria_label(label.clone())
                .focusable()
                .tab_stop(true)
                .flex()
                .items_center()
                .justify_center()
                .min_w(px(132.))
                .max_w(px(190.))
                .h_full()
                .flex_shrink_0()
                .gap_2()
                .px(px(13.))
                .cursor_pointer()
                .when(selected, |d| d.bg(p.panel))
                .when(!selected, |d| {
                    d.bg(p.text.opacity(0.025))
                        .text_color(p.muted)
                        .hover(move |s| s.bg(p.hover))
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    this.switch_tab(index, window, cx);
                }))
                .child(
                    div()
                        .text_color(p.text)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(px(12.))
                        .child((index + 1).to_string()),
                )
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(px(12.))
                        .font_weight(FontWeight::BOLD)
                        .child(label),
                )
                .when_some(
                    match entry {
                        Tab::Session(id) => self.sessions.tabs.iter().find(|t| t["id"] == *id),
                        _ => None,
                    },
                    |d, tab| {
                        let color = match tab["status"].as_str() {
                            Some("connected") => p.success,
                            Some("connecting") => p.warning,
                            Some("error") => p.danger,
                            _ => p.faint,
                        };
                        d.child(
                            div()
                                .size(px(5.))
                                .flex_none()
                                .rounded_full()
                                .bg(color)
                                .shadow(vec![
                                    BoxShadow::new(px(0.), px(0.), color.opacity(0.6))
                                        .blur_radius(px(6.)),
                                ]),
                        )
                    },
                )
                .child(
                    Button::new(("close", index))
                        .ghost()
                        .small()
                        .size(px(18.))
                        .p_0()
                        .flex_shrink_0()
                        .rounded(px(4.))
                        .accessibility_label(tr(zh, "关闭标签页", "Close Tab"))
                        .child(icon("app-close", 10., p.faint))
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.close_tab(index, window, cx);
                        })),
                )
                .test_support()
        };
        let row = div()
            .flex()
            .items_center()
            .size_full()
            .bg(p.sidebar)
            .child(
                div()
                    .h_full()
                    .w(px(if in_session {
                        self.session_sidebar_width().max(44.)
                    } else if self.collapsed {
                        220.
                    } else {
                        self.sidebar_width
                    }))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .justify_center()
                    .bg(p.sidebar)
                    .border_r_1()
                    .border_color(p.border)
                    .when(
                        !cfg!(target_os = "macos")
                            && (!in_session || self.session_sidebar_width() >= 120.),
                        |d| {
                            d.child(
                                div()
                                    .font_family("Outfit")
                                    .ml(px(2.))
                                    .text_size(px(14.))
                                    .line_height(px(14.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("FileTerm"),
                            )
                            .when(!in_session, |d| {
                                d.child(
                                    div()
                                        .text_color(p.text.opacity(0.68))
                                        .text_size(px(11.))
                                        .font_weight(FontWeight::MEDIUM)
                                        .font_family(if cfg!(target_os = "windows") {
                                            "Consolas"
                                        } else {
                                            "JetBrains Mono"
                                        })
                                        .child(format!("v{}", self.store.version())),
                                )
                            })
                        },
                    ),
            )
            .child(
                div()
                    .id("tabs")
                    .role(Role::TabList)
                    .flex()
                    .items_center()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .overflow_x_scroll()
                    .track_scroll(&self.sessions.tab_scroll)
                    .children(
                        self.sessions
                            .order
                            .iter()
                            .enumerate()
                            .map(|(i, t)| tab(i, t)),
                    )
                    .child(
                        tool("app-plus", tr(zh, "新建标签", "New Tab"))
                            .on_click(cx.listener(|this, _, _, cx| this.new_home(cx))),
                    )
                    .child(
                        div()
                            .h_full()
                            .flex_1()
                            .window_control_area(WindowControlArea::Drag),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(2.))
                    .pl(px(4.))
                    .pr(px(12.))
                    .when(in_session && self.session_sidebar_width() > 0., |d| {
                        d.child(
                            tool("app-server", tr(zh, "主机工具", "Host tools"))
                                .aria_selected(self.sessions.host_tools_open)
                                .when(self.sessions.host_tools_open, |b| b.bg(p.hover))
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.sessions.host_tools_open = !ws.sessions.host_tools_open;
                                    ws.sessions.copilot_open = false;
                                    cx.notify();
                                })),
                        )
                    })
                    .child(
                        tool(
                            if self.focus_mode {
                                "close_fullscreen"
                            } else {
                                "open_in_full"
                            },
                            tr(zh, "专注模式", "Focus mode"),
                        )
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.focus_mode = !this.focus_mode;
                            cx.notify();
                        })),
                    )
                    .when(in_session, |d| {
                        d.child(
                            tool("material-auto_awesome", tr(zh, "AI 助手", "AI Copilot"))
                                .aria_selected(self.sessions.copilot_open)
                                .when(self.sessions.copilot_open, |b| b.bg(p.hover))
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.sessions.copilot_open = !ws.sessions.copilot_open;
                                    ws.sessions.host_tools_open = false;
                                    cx.notify();
                                })),
                        )
                    })
                    .when(self.store.has_lock_password, |d| {
                        d.child(
                            tool("material-lock", tr(zh, "立即锁定", "Lock now"))
                                .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx))),
                        )
                    })
                    .child(
                        tool("material-settings", Page::Settings.title(zh)).on_click(
                            cx.listener(|this, _, _, cx| this.navigate(Page::Settings, cx)),
                        ),
                    ),
            );
        if cfg!(target_os = "macos") {
            TitleBar::new().h(px(height)).child(row).into_any_element()
        } else {
            div()
                .h(px(height))
                .flex_none()
                .child(row)
                .into_any_element()
        }
    }

    pub fn footer(&self) -> Div {
        let p = self.palette;
        let mut label = String::from("© 2026 FileTerm Team. MIT Licensed.");
        if self.page == Page::Commands {
            label.push_str(&format!("  |  {}", self.commands.footer(self.zh)));
        }
        if self.page == Page::Connections {
            label.push_str(&format!(
                "  |  {} {}  |  {} {}  |  {}",
                self.store.profiles.len(),
                tr(
                    self.zh,
                    "个连接",
                    if self.store.profiles.len() == 1 {
                        "connection"
                    } else {
                        "connections"
                    }
                ),
                self.store.folders.len(),
                tr(
                    self.zh,
                    "个分组",
                    if self.store.folders.len() == 1 {
                        "folder"
                    } else {
                        "folders"
                    }
                ),
                self.manager.folder_name(&self.store.folders, self.zh)
            ));
        }
        div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .h(px(24.))
            .border_t_1()
            .border_color(p.border)
            .px_3()
            .font_family(if cfg!(target_os = "windows") {
                "Consolas"
            } else {
                "JetBrains Mono"
            })
            .text_size(px(11.))
            .text_color(p.faint)
            .child(div().truncate().child(label))
    }
}
