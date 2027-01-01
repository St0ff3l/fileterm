mod links;
#[cfg(target_os = "macos")]
mod macos;
pub(crate) use links::Links;
mod menubar;
mod tools;
use crate::motion;
use crate::ui::unit;
use crate::{Page, Workspace, icon, tabs::Tab, tr};
use gpui_kit::{
    base::{animation::Lerp, transition},
    component::{Disableable, Sizable, TitleBar},
    prelude::*,
    *,
};
pub(crate) use tools::back_to_home;

/// A selected navigation item retains its highlight when the pointer leaves.
/// Other buttons use the shorter hover transition from foundations.css.
#[derive(IntoElement)]
pub(crate) struct HoverButton {
    button: Stateful<Div>,
    selected: Option<bool>,
    selected_only: bool,
    fast: bool,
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
            selected_only: false,
            fast: false,
            style: Box::new(style),
        }
    }

    pub(crate) fn selected_only(mut self, active: bool) -> Self {
        self.selected_only = true;
        self.selected = Some(active);
        self
    }

    /// Interactive options using --transition-fast, including keyboard selection.
    pub(crate) fn fast_transition(mut self, selected: bool) -> Self {
        self.fast = true;
        self.selected = Some(selected);
        self
    }

    pub(crate) fn sidebar(mut self, selected: bool) -> Self {
        self.selected = Some(selected);
        self
    }
}

impl RenderOnce for HoverButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let id = Element::id(&self.button).expect("interactive button id");
        let (hovered, amount) = window.with_element_namespace(id, |window| {
            let hovered = window.use_keyed_state("pointer-in", cx, |_, _| false);
            let target =
                if self.selected == Some(true) || (!self.selected_only && *hovered.read(cx)) {
                    1.
                } else {
                    0.
                };
            let policy = if self.fast {
                base::Transition::new(std::time::Duration::from_millis(100)).ease(motion::ease_out)
            } else if self.selected.is_some() && !self.selected_only {
                motion::movement()
            } else {
                motion::hover()
            };
            (hovered, transition("highlight", target, policy, window, cx))
        });
        (self.style)(self.button, amount)
            .when(!self.selected_only, |d| {
                d.on_hover(move |inside, _, cx| {
                    hovered.update(cx, |state, cx| {
                        *state = *inside;
                        cx.notify();
                    });
                })
            })
            .test_support()
    }
}

impl Page {
    fn item(self, zh: bool) -> (&'static str, &'static str) {
        match self {
            Self::Topology => ("material-edit_note", tr(zh, "拓扑画板", "Topology board")),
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
            Self::VersionControl(_) => ("app-svn", tr(zh, "版本控制", "Version control")),
            Self::Transfers => ("app-transfer", tr(zh, "文件传输", "File transfer")),
            Self::Settings => ("material-settings", tr(zh, "设置", "Settings")),
        }
    }

    pub fn title(self, zh: bool) -> &'static str {
        self.item(zh).1
    }
}

impl Workspace {
    pub fn sidebar(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let server = self.server_mode();
        let collapsed = if server {
            self.host_width() == 44.
        } else {
            self.collapsed
        };
        let soften = !p.dark
            && self.store.preferences["theme"] != "codex-light"
            && self.store.preferences["theme"] != "codex-dark";
        let item = |name: &'static str, label: &'static str, page: Option<Page>| {
            let active = self.sessions.active.is_none()
                && (page == Some(self.page)
                    || matches!(
                        (page, self.page),
                        (Some(Page::VersionControl(_)), Page::VersionControl(_))
                    ));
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
                .min_h(unit(if server {
                    36.
                } else if collapsed {
                    44.
                } else {
                    40.
                }))
                .gap(unit(12.))
                .text_size(crate::ui::text(13.5))
                .line_height(crate::ui::text(18.9))
                .font_weight(if server && active {
                    FontWeight::SEMIBOLD
                } else {
                    FontWeight::MEDIUM
                })
                .cursor_pointer()
                .when(collapsed, |d| d.justify_center())
                .when(!collapsed, |d| {
                    d.rounded(unit(8.))
                        .px(unit(if server { 9. } else { 14. }))
                        .py(unit(if server { 6. } else { 8. }))
                })
                .when(active && collapsed, |d| {
                    d.border_l_2().border_color(p.text).rounded_r(unit(7.))
                })
                .focus_visible(move |s| {
                    s.text_color(p.text).shadow(vec![
                        BoxShadow::new(unit(0.), unit(0.), p.focus_ring).spread_radius(unit(2.)),
                    ])
                })
                .tooltip(move |w, cx| crate::ui::compact_tip(label, w, cx))
                .on_click(cx.listener(move |this, _, w, cx| match page {
                    Some(page) => this.open_sidebar_page(page, w, cx),
                    None => this.open_docs(cx),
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
                    .when(!collapsed, |d| {
                        d.child(
                            div()
                                .min_w_0()
                                .when(!server, |d| d.py(unit(2.)))
                                .truncate()
                                .child(label),
                        )
                    })
            })
            .sidebar(active)
        };
        let pages = [
            Page::Overview,
            Page::Topology,
            Page::Connections,
            Page::Proxies,
            Page::Commands,
            Page::Keys,
            Page::Background,
            Page::Records,
            Page::Transfers,
            Page::VersionControl(0),
            Page::Settings,
        ];
        div()
            .relative()
            .flex()
            .flex_col()
            .h_full()
            .flex_none()
            .w(unit(if server {
                self.host_width()
            } else if collapsed {
                44.
            } else {
                self.sidebar_width
            }))
            .pt(unit(if server { 2. } else { 24. }))
            .pb(unit(16.))
            .bg(p.sidebar)
            .border_r_1()
            .border_color(p.border)
            .when(!collapsed, |d| d.px(unit(if server { 10. } else { 16. })))
            .when(server, |d| d.child(self.host_header(collapsed, cx)))
            .map(|sidebar| {
                #[cfg(target_os = "macos")]
                if !server && !collapsed {
                    return sidebar.child(self.home_wordmark(cx));
                }
                sidebar
            })
            .child(
                div()
                    .id("nav")
                    .test_support()
                    .role(Role::Navigation)
                    .flex()
                    .flex_col()
                    .gap(unit(if server {
                        3.
                    } else if collapsed {
                        8.
                    } else {
                        5.
                    }))
                    .when(!server, |d| d.flex_1())
                    .when(server, |d| d.flex_shrink_1())
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(
                        pages
                            .into_iter()
                            .filter(|page| {
                                *page
                                    != if server {
                                        Page::Transfers
                                    } else {
                                        Page::Topology
                                    }
                            })
                            .map(|page| {
                                let (name, label) = if server && page == Page::Overview {
                                    (
                                        "material-dashboard",
                                        tr(self.zh, "服务器总览", "Server overview"),
                                    )
                                } else {
                                    page.item(self.zh)
                                };
                                item(name, label, Some(page))
                            }),
                    ),
            )
            .when(server, |d| {
                d.child(self.host_tree(collapsed, cx))
                    .children(self.update_hint(collapsed, cx))
                    .children(self.link_feedback(true))
            })
            .when(!server, |d| {
                d.child(
                    div()
                        .border_t_1()
                        .border_color(p.border)
                        .pt(unit(if collapsed { 8. } else { 16. }))
                        .flex()
                        .flex_col()
                        .flex_none()
                        .gap(unit(if collapsed { 8. } else { 4. }))
                        .pb(unit(if collapsed { 6. } else { 8. }))
                        .child(item("material-star", "GitHub", None))
                        .children(self.update_hint(collapsed, cx))
                        .children(self.link_feedback(true))
                        .children(self.link_feedback(false)),
                )
            })
            .when(!server || !collapsed, |d| {
                d.child(
                    div()
                        .id("navigation-resizer")
                        .role(Role::Splitter)
                        .aria_label(tr(self.zh, "调整侧栏宽度", "Resize sidebar"))
                        .test_support()
                        .focusable()
                        .tab_stop(true)
                        .on_key_down(cx.listener(|ws, e: &KeyDownEvent, _, cx| {
                            let width = match e.keystroke.key.as_str() {
                                "left" => (ws.sidebar_width - 10.).max(190.),
                                "right" => (ws.sidebar_width + 10.).min(360.),
                                "home" => 220.,
                                _ => return,
                            };
                            ws.set_navigation(width);
                            cx.stop_propagation();
                            cx.notify();
                        }))
                        .absolute()
                        .top_0()
                        .bottom_0()
                        .right(unit(-3.))
                        .w(unit(6.))
                        .cursor_col_resize()
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, e: &MouseDownEvent, _, cx| {
                                if e.click_count == 2 {
                                    this.set_navigation(220.);
                                    cx.notify()
                                } else {
                                    this.resizing = true
                                }
                            }),
                        ),
                )
            })
    }

    fn tab_bar_height(&self) -> f32 {
        if self.store.preferences["compactTabBar"] == true {
            36.
        } else {
            48.
        }
    }

    pub fn tabs(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let height = self.tab_bar_height();
        let tool_page = matches!(self.page, Page::Transfers | Page::VersionControl(_));
        let in_session = self.sessions.active.is_some();
        let ai_open = in_session && self.sessions.copilot_open;
        let order = self.sessions.tab_snapshot();
        let visible = self
            .sessions
            .visible_tabs(self.server_mode())
            .into_iter()
            .map(|index| {
                let handles = w.use_keyed_state(order.focus_key(index), cx, |_, cx| {
                    (
                        cx.focus_handle().tab_stop(true),
                        cx.focus_handle().tab_stop(true),
                    )
                });
                (index, handles.read(cx).clone())
            })
            .collect::<Vec<_>>();
        let tool = |name: &'static str, label: &'static str| {
            p.flat_button(name, cx)
                .small()
                .size(unit(30.))
                .p_0()
                .flex_shrink_0()
                .rounded(unit(4.))
                .when(name == "close_fullscreen", |d| d.bg(p.hover))
                .map(crate::ui::button_tip(label))
                .child(icon(
                    if name == "material-settings" {
                        "settings"
                    } else {
                        name
                    },
                    15.,
                    match name {
                        "close_fullscreen" => p.text,
                        "material-auto_awesome" if ai_open => p.highlight,
                        _ => p.muted,
                    },
                ))
        };
        let selected_index = self.sessions.selected();
        let desktop = self.sessions.is_desktop()
            || self.sessions.active.as_ref().is_some_and(|id| {
                self.sessions
                    .tabs
                    .iter()
                    .any(|tab| tab["id"] == *id && tab["sessionType"] == "svn")
            });
        let tab = |position: usize, item: (usize, (FocusHandle, FocusHandle))| {
            let (index, (focus, close_focus)) = item;
            let entry = &self.sessions.order[index];
            let keyboard = order.clone();
            let select = order.clone();
            let close = order.clone();
            let selected = selected_index == index;
            let mut version = matches!(entry, Tab::Home(Page::VersionControl(_)));
            let label = match entry {
                Tab::Home(Page::VersionControl(i)) => self.version_tab_title(*i),
                Tab::Home(Page::Transfers) => Page::Transfers.title(zh).to_owned(),
                Tab::Home(_) => tr(zh, "新建标签", "New Tab").to_owned(),
                Tab::Monitor(id, page) => {
                    let source = self
                        .sessions
                        .tabs
                        .iter()
                        .find(|tab| tab["id"] == *id)
                        .and_then(|tab| tab["title"].as_str())
                        .unwrap_or_default();
                    format!("{} · {source}", page.title(zh))
                }
                Tab::Session(id) => {
                    let tab = self.sessions.tabs.iter().find(|tab| tab["id"] == *id);
                    version = tab.is_some_and(|t| t["sessionType"] == "svn");
                    crate::tabs::session_title(tab, zh).to_owned()
                }
            };
            let label_copy = label.clone();
            let button = div()
                .id(("tab", index))
                .role(Role::Tab)
                .aria_selected(selected)
                .aria_label(label.clone())
                .track_focus(&focus)
                .flex()
                .items_center()
                .justify_center()
                .min_w(unit(132.))
                .max_w(unit(190.))
                .h_full()
                .flex_shrink_0()
                .gap(unit(8.))
                .px(unit(13.))
                .cursor_pointer()
                .when(!p.dark, |d| d.mb(unit(1.)).h(unit(height - 1.)))
                .when(selected, |d| d.bg(p.tab_active).text_color(p.text))
                .when(!selected, |d| {
                    d.bg(if p.dark {
                        p.text.opacity(0.025)
                    } else {
                        p.hover
                    })
                    .text_color(if p.dark { p.muted } else { p.faint })
                    .hover(move |s| {
                        if p.dark {
                            s.bg(p.hover)
                        } else {
                            s.bg(p.active).text_color(p.text)
                        }
                    })
                })
                .on_click(cx.listener(move |this, _, window, cx| {
                    if select.matches(&mut this.sessions) {
                        this.switch_tab(index, window, cx);
                    }
                }))
                .child(
                    div()
                        .text_color(p.text)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(crate::ui::text(12.))
                        .child((position + 1).to_string()),
                )
                .when(version, |d| {
                    d.child(crate::ui::inherited_icon("app-svn", 14.))
                })
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_size(crate::ui::text(12.))
                        .font_weight(FontWeight::BOLD)
                        .child(label),
                )
                .when_some(
                    match entry {
                        Tab::Session(id) => self.sessions.tabs.iter().find(|t| t["id"] == *id),
                        _ => None,
                    },
                    |d, tab| {
                        d.child(p.status_indicator(tab["status"].as_str().unwrap_or_default(), 1.))
                    },
                )
                .child(HoverButton::new(
                    div()
                        .id(("close", index))
                        .role(Role::Button)
                        .aria_label(format!("{} {}", tr(zh, "关闭", "Close"), label_copy))
                        .track_focus(&close_focus)
                        .focus_visible(move |s| {
                            s.shadow(vec![
                                BoxShadow::new(unit(0.), unit(0.), p.danger)
                                    .spread_radius(unit(2.)),
                            ])
                        })
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(unit(18.))
                        .flex_none()
                        .rounded(unit(4.))
                        .cursor_pointer()
                        .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                        .on_click(cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            if close.matches(&mut this.sessions) {
                                this.close_tab(index, window, cx);
                            }
                        })),
                    move |d, t| {
                        d.bg(p.danger_surface.opacity(t)).child(icon(
                            "tab-app-close",
                            12.,
                            p.faint.lerp(&p.danger, t),
                        ))
                    },
                ));
            // Tabs activate on key-down. The nested close button keeps native Space release.
            let button =
                button.capture_key_down(cx.listener(move |ws, event: &KeyDownEvent, w, cx| {
                    let key = event.keystroke.key.as_str();
                    let close = close_focus.is_focused(w) && key == "enter";
                    if event.keystroke.modifiers.modified()
                        || !(close || focus.is_focused(w) && matches!(key, "enter" | "space"))
                    {
                        return;
                    }
                    w.prevent_default();
                    cx.stop_propagation();
                    if !event.is_held && keyboard.matches(&mut ws.sessions) {
                        if close {
                            ws.close_tab(index, w, cx);
                        } else {
                            ws.switch_tab(index, w, cx);
                        }
                    }
                }));
            self.tab_events(button, index, order.clone(), label_copy, cx)
        };
        let row = div()
            .relative()
            .flex()
            .items_center()
            .size_full()
            .bg(p.sidebar)
            .child(
                div()
                    .h_full()
                    .window_control_area(WindowControlArea::Drag)
                    .w(unit(if self.server_mode() {
                        if self.host_width() == 44. {
                            220.
                        } else {
                            self.host_width()
                        }
                    } else if in_session {
                        if desktop
                            || self.sessions.is_local()
                            || self.session_sidebar_width() == 44.
                        {
                            220.
                        } else {
                            self.session_sidebar_width().max(44.)
                        }
                    } else if self.collapsed {
                        220.
                    } else {
                        self.sidebar_width
                    }))
                    .flex_none()
                    .flex()
                    .items_center()
                    .gap(unit(8.))
                    .justify_center()
                    .bg(p.sidebar)
                    .border_r_1()
                    .border_color(p.workspace_divider())
                    .when(tool_page && !in_session && !self.server_mode(), |d| {
                        d.child(tools::wordmark())
                    })
                    .when(
                        !cfg!(target_os = "macos")
                            && (!tool_page || in_session || self.server_mode())
                            && (self.server_mode()
                                || !in_session
                                || desktop
                                || self.sessions.is_local()
                                || self.session_sidebar_width() >= 120.),
                        |d| {
                            d.child(
                                div()
                                    .font_family("Outfit")
                                    .ml(unit(2.))
                                    .text_size(crate::ui::text(14.))
                                    .line_height(crate::ui::text(14.))
                                    .font_weight(FontWeight::BOLD)
                                    .child("FileTerm"),
                            )
                            .when(
                                !in_session || self.server_mode(),
                                |d| {
                                    d.child(
                                        div()
                                            .text_color(p.text.opacity(0.68))
                                            .text_size(crate::ui::text(11.))
                                            .font(crate::ui::mono(cx))
                                            .font_weight(FontWeight::MEDIUM)
                                            .when(cfg!(target_os = "linux"), |d| {
                                                d.line_height(crate::ui::text(12.1))
                                            })
                                            .min_w_0()
                                            .truncate()
                                            .child(format!("v{}", self.store.version())),
                                    )
                                },
                            )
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
                    .map(|tabs| crate::scroll::horizontal(tabs, &self.sessions.tab_scroll, cx))
                    .test_support()
                    .children(
                        visible
                            .into_iter()
                            .enumerate()
                            .map(|(pos, item)| tab(pos, item)),
                    )
                    .when(!self.server_mode() || in_session, |d| {
                        let label = tr(zh, "新标签页", "New Tab");
                        let plus = div()
                            .id("app-plus")
                            .role(Role::Button)
                            .aria_label(label)
                            .focusable()
                            .tab_stop(true)
                            .size(unit(28.))
                            .ml(unit(6.))
                            .rounded(unit(6.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .focus_visible(move |s| s.border_1().border_color(p.focus_ring))
                            .tooltip(move |w, cx| crate::ui::compact_tip(label, w, cx))
                            .on_click(cx.listener(|this, _, w, cx| this.add_tab(w, cx)));
                        d.child(HoverButton::new(plus, move |d, t| {
                            d.bg(p.hover.opacity(t)).child(icon(
                                "app-plus",
                                16.,
                                p.faint.lerp(&p.text, t),
                            ))
                        }))
                    })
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
                    .gap(unit(2.))
                    .pl(unit(4.))
                    .pr(unit(12.))
                    .when(in_session && !desktop, |d| {
                        d.child(
                            tool("app-server", tr(zh, "主机工具", "Host tools"))
                                .aria_expanded(self.sessions.host_tools_open)
                                .on_click(cx.listener(|ws, _, w, cx| {
                                    ws.toggle_host_tools(w, cx);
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
                            if self.focus_mode {
                                tr(zh, "缩小工作区", "Shrink workspace")
                            } else {
                                tr(zh, "放大工作区", "Expand workspace")
                            },
                        )
                        .toggled(self.focus_mode)
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.toggle_workspace_focus();
                            cx.notify();
                        })),
                    )
                    .when(in_session || tool_page, |d| {
                        d.child(
                            tool(
                                "material-auto_awesome",
                                if !in_session {
                                    tr(
                                        zh,
                                        "打开一个终端后可用",
                                        "Available after opening a terminal",
                                    )
                                } else if ai_open {
                                    tr(zh, "关闭 AI Copilot", "Close AI Copilot")
                                } else {
                                    tr(zh, "打开 AI Copilot", "Open AI Copilot")
                                },
                            )
                            .disabled(!in_session)
                            .toggled(ai_open)
                            .when(ai_open, |b| b.bg(p.accent_muted))
                            .on_click(cx.listener(|ws, _, _, cx| {
                                if ws.sessions.copilot_open {
                                    ws.sessions.clear_copilot();
                                } else {
                                    ws.sessions.copilot_open = true;
                                }
                                cx.notify();
                            })),
                        )
                    })
                    .when(self.store.has_lock_password, |d| {
                        d.child(
                            tool("material-lock", tr(zh, "立即锁屏", "Lock now"))
                                .on_click(cx.listener(|this, _, window, cx| this.lock(window, cx))),
                        )
                    })
                    .child(
                        tool("material-settings", Page::Settings.title(zh)).on_click(
                            cx.listener(|this, _, w, cx| this.open_settings_window(w, cx)),
                        ),
                    ),
            )
            .child(
                div()
                    .absolute()
                    .bottom_0()
                    .left_0()
                    .w_full()
                    .h(unit(1.))
                    .bg(p.workspace_divider()),
            );
        if cfg!(target_os = "macos") {
            // The sidebar column already reserves the space for the native controls.
            TitleBar::new()
                .px_0()
                .border_b_0()
                .bg(p.sidebar)
                .h(unit(height))
                .child(row)
                .into_any_element()
        } else {
            div()
                .h(unit(height))
                .flex_none()
                .child(row)
                .into_any_element()
        }
    }

    pub fn footer(&self, cx: &App) -> Div {
        let p = self.palette;
        let mut label = String::from("© 2026 FileTerm Team. MIT Licensed.");
        if let Some(suffix) = self.library_footer() {
            label.push_str(&format!("  |  {suffix}"));
        }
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
            .h(unit(24.))
            .border_t_1()
            .border_color(p.border)
            .px_3()
            .font(crate::ui::mono(cx))
            .text_size(crate::ui::text(11.))
            .text_color(p.faint)
            .child(div().min_w_0().truncate().child(label))
            .when(self.page == Page::Keys, |d| {
                d.child(
                    div()
                        .ml_auto()
                        .min_w_0()
                        .truncate()
                        .child(self.active_key_folder().to_owned()),
                )
            })
    }
}
