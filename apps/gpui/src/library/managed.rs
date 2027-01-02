use super::{field, placeholder};
use crate::ui::{PanelButton as _, unit};
use crate::{Page, Workspace, chrome::HoverButton, icon, tr};
use gpui_kit::{
    Context, Div, Entity, FontWeight, Role, Window,
    component::{
        Disableable, button::ButtonVariants, input::InputState, scroll::ScrollableElement,
    },
    div,
    prelude::*,
};
use serde_json::Value;

fn proxy_groups(zh: bool) -> [(&'static str, &'static str, &'static str); 5] {
    [
        (
            "",
            tr(zh, "全部配置", "All Configurations"),
            "manager-app-shield",
        ),
        (
            "socks5",
            tr(zh, "SOCKS5 代理", "SOCKS5 Proxies"),
            "manager-app-terminal",
        ),
        (
            "http-connect",
            tr(zh, "HTTP CONNECT 代理", "HTTP CONNECT Proxies"),
            "manager-app-server",
        ),
        (
            "ssh",
            tr(zh, "SSH 隧道", "SSH Tunnels"),
            "manager-app-connections",
        ),
        (
            "http-tunnel",
            tr(zh, "HTTP 隧道", "HTTP Tunnels"),
            "manager-app-cloud",
        ),
    ]
}
pub(super) fn group(item: &Value, page: Page) -> &str {
    if page == Page::Keys {
        return field(item, "folderId");
    }
    match (item["host"].is_string(), field(item, "type")) {
        (true, "socks5") => "socks5",
        (true, _) => "http-connect",
        (false, "ssh") => "ssh",
        _ => "http-tunnel",
    }
}

impl Workspace {
    pub(crate) fn active_key_folder(&self) -> &str {
        self.library
            .groups
            .iter()
            .find(|(id, _)| id == &self.library.active)
            .map_or(tr(self.zh, "全部密钥", "All keys"), |(_, name)| {
                name.as_str()
            })
    }

    pub(crate) fn library_footer(&self) -> Option<String> {
        let zh = self.zh;
        let lib = &self.library;
        let n = lib.items.len();
        Some(match self.page {
            Page::Records => {
                if zh {
                    format!("共 {} 条记录", lib.total)
                } else {
                    format!("{} records", lib.total)
                }
            }
            Page::Keys => {
                format!(
                    "{n} {}  |  {} {}",
                    tr(zh, "个密钥", "keys"),
                    lib.groups.len(),
                    tr(zh, "个分组", "folders")
                )
            }
            Page::Proxies => {
                let proxies = lib
                    .items
                    .iter()
                    .filter(|item| item["host"].is_string())
                    .count();
                let label = if lib.routes {
                    tr(zh, "SSH 选路与故障切换", "SSH routing and failover")
                } else {
                    proxy_groups(zh)
                        .into_iter()
                        .find(|(id, _, _)| *id == lib.active)?
                        .1
                };
                format!(
                    "{n} {}  |  {proxies} {}  |  {} {}  |  {label}",
                    tr(zh, "全部配置", "profiles"),
                    tr(zh, "代理类型", "proxies"),
                    n - proxies,
                    tr(zh, "隧道类型", "tunnels")
                )
            }
            _ => return None,
        })
    }

    pub(crate) fn add_library_item(
        &mut self,
        secondary: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked {
            return;
        }
        match self.page {
            Page::Keys if secondary => self.edit_key_folder(None, w, cx),
            Page::Keys => self.key_dialog(None, w, cx),
            Page::Proxies => self.edit_route(secondary, &Value::Null, w, cx),
            _ => {}
        }
    }

    pub(super) fn library_groups(
        &self,
        width: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let page = self.page;
        let p = self.palette;
        let lib = &self.library;
        let item = |(id, label, glyph): (&str, &str, &'static str)| {
            let selected = id == lib.active;
            let count = if id.is_empty() {
                lib.items.len()
            } else {
                lib.items
                    .iter()
                    .filter(|item| group(item, page) == id)
                    .count()
            };
            let id = id.to_owned();
            let link = div()
                .id(format!("library-group-{id}"))
                .role(Role::Button)
                .aria_selected(selected)
                .aria_label(format!("{label} ({count})"))
                .tab_index(0)
                .flex()
                .items_center()
                .cursor_pointer()
                .h(unit(40.))
                .px(unit(12.))
                .mb(unit(4.))
                .rounded(unit(8.))
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(18.2))
                .when(selected, |link| link.font_weight(FontWeight::MEDIUM))
                .focus_visible(|s| s.border_1().border_color(p.focus_ring))
                .child(
                    div()
                        .flex()
                        .flex_shrink_0()
                        .w(unit(22.))
                        .justify_center()
                        .child(icon(glyph, 14., p.text)),
                )
                .child(div().flex_1().min_w_0().truncate().child(label.to_owned()))
                .child(
                    div()
                        .ml(unit(7.))
                        .text_size(crate::ui::text(11.))
                        .text_color(p.faint)
                        .child(count.to_string()),
                )
                .when(page == Page::Keys, |link| {
                    self.key_sidebar_drop(link, &id, cx)
                })
                .on_click(cx.listener(move |ws, _, _, cx| {
                    ws.library.active = id.clone();
                    ws.library.scroll.set_offset(Default::default());
                    cx.notify();
                }));
            HoverButton::new(link, move |d, t| d.bg(p.hover.opacity(t))).sidebar(selected)
        };
        let mut side = self.manager_side(width);
        if page == Page::Keys {
            side = side
                .child(item((
                    "",
                    tr(self.zh, "全部密钥", "All keys"),
                    "manager-app-key",
                )))
                .children(
                    lib.groups
                        .iter()
                        .map(|(id, name)| item((id, name, "manager-app-folder"))),
                );
        } else {
            side = side.children(proxy_groups(self.zh).into_iter().map(item))
        }
        side.overflow_y_scrollbar()
    }

    fn proxy_tabs(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let options = [
            tr(zh, "代理与隧道", "Proxies & Tunnels"),
            tr(zh, "SSH 选路与故障切换", "SSH routing and failover"),
        ];
        div()
            .flex()
            .items_center()
            .p(unit(3.))
            .gap(unit(4.))
            .bg(p.bg)
            .border_1()
            .border_color(p.border)
            .rounded(unit(4.))
            .children(options.into_iter().enumerate().map(|(i, label)| {
                let routes = i == 1;
                let selected = routes == self.library.routes;
                let button = div()
                    .id(("library-scope", i))
                    .role(Role::Button)
                    .aria_label(label)
                    .aria_selected(selected)
                    .tab_index(0)
                    .h(unit(28.))
                    .min_w_0()
                    .px(unit(12.))
                    .rounded(unit(2.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .text_size(crate::ui::text(12.))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(if selected { p.text } else { p.muted })
                    .hover(|s| s.text_color(p.text))
                    .focus_visible(|s| s.border_1().border_color(p.focus_ring))
                    .child(div().truncate().child(label))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if routes && !ws.library.routes {
                            ws.load_policy(None, cx);
                        }
                        ws.library.routes = routes;
                        ws.library.drawer = false;
                        cx.notify();
                    }));
                HoverButton::new(button, move |d, t| d.bg(p.sidebar.opacity(t)))
                    .selected_only(selected)
            }))
    }

    pub(super) fn library_title(
        &self,
        width: f32,
        search: &Entity<InputState>,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette;
        let page = self.page;
        let zh = self.zh;
        let symbol = match page {
            Page::Proxies => "app-shield",
            Page::Keys => "material-key",
            Page::Records => "material-description",
            Page::Background => "app-history",
            _ => "app-transfer",
        };
        let refresh = tr(zh, "刷新", "Refresh");
        let wrap = page == Page::Proxies && width < if zh { 840. } else { 1040. };
        div()
            .flex()
            .items_center()
            .flex_shrink_0()
            .pt(unit(8.))
            .pb(unit(16.))
            .gap(unit(12.))
            .when(
                (page == Page::Keys && width >= 740.) || page == Page::Background,
                |d| d.pr(unit(12.)),
            )
            .when(wrap, |d| d.flex_wrap())
            .child(
                div()
                    .flex()
                    .items_center()
                    .min_w_0()
                    .when(wrap, |d| d.w_full())
                    .when(!wrap, |d| d.flex_1())
                    .gap(unit(12.))
                    .text_size(crate::ui::text(
                        if width < 740. && page != Page::Background {
                            20.
                        } else {
                            24.
                        },
                    ))
                    .font_weight(FontWeight::NORMAL)
                    .line_height(crate::ui::text(30.))
                    .child(icon(
                        symbol,
                        if matches!(page, Page::Records | Page::Background) {
                            20.
                        } else {
                            26.
                        },
                        p.highlight,
                    ))
                    .when(page == Page::Background, |d| {
                        d.child(crate::ui::typography::TrackedLabel(
                            page.title(zh).into(),
                            -0.015,
                            Some(unit((width - 360.).max(0.))),
                        ))
                    })
                    .when(page != Page::Background, |d| {
                        d.child(div().truncate().child(page.title(zh)))
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(unit(16.))
                    .gap_y(unit(8.))
                    .items_center()
                    .justify_end()
                    .min_w_0()
                    .when(wrap, |d| d.w_full())
                    .when(page == Page::Proxies, |d| d.child(self.proxy_tabs(cx)))
                    .when(page != Page::Records && !self.library.routes, |d| {
                        d.child(self.manager_search(search, width, placeholder(page, zh), w, cx))
                    })
                    .when(
                        !matches!(page, Page::Keys | Page::Proxies | Page::Background),
                        |d| {
                            d.child(
                                p.icon_button("library-refresh")
                                    .ghost()
                                    .size(unit(36.))
                                    .map(crate::ui::button_tip(refresh))
                                    .child(icon("manager-app-refresh", 16., p.faint.opacity(0.62)))
                                    .disabled(self.library.loading)
                                    .on_click(cx.listener(|ws, _, _, cx| ws.load_library(cx))),
                            )
                        },
                    ),
            )
    }

    pub(super) fn library_empty(&self, filtered: bool) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let keys = self.page == Page::Keys;
        let records = self.page == Page::Records;
        let background = self.page == Page::Background;
        let initial =
            !background && self.library.loading && !(records && self.library.records_loaded);
        let detailed = (background || ((keys || records) && !filtered)) && !initial;
        let label = if initial {
            tr(zh, "正在加载…", "Loading…")
        } else if background && filtered {
            tr(zh, "没有匹配的后台会话", "No matching background sessions")
        } else if filtered {
            tr(zh, "没有匹配的结果", "No matching results")
        } else {
            match self.page {
                Page::Keys => tr(zh, "尚未导入私钥", "No private keys imported"),
                Page::Records => tr(zh, "还没有调用记录", "No call records yet"),
                Page::Proxies => tr(zh, "暂无代理或隧道配置", "No proxy or tunnel profiles"),
                Page::Background => tr(zh, "暂无后台会话", "No background sessions"),
                _ => tr(zh, "暂无传输任务", "No transfers"),
            }
        };
        let hint = if background {
            tr(
                zh,
                "通过 CLI 或 MCP 打开的后台连接会显示在这里。",
                "Connections opened through CLI or MCP appear here.",
            )
        } else if keys {
            tr(
                zh,
                "新建密钥后即可在 SSH 连接中复用。",
                "Add a key to reuse it in SSH connections.",
            )
        } else {
            tr(
                zh,
                "外部客户端通过 MCP 或 CLI 调用 FileTerm 时，操作记录会显示在这里。",
                "Operations from external clients using FileTerm through MCP or CLI appear here.",
            )
        };
        div()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_center()
            .text_size(crate::ui::text(12.))
            .text_color(p.faint)
            .gap(unit(8.))
            .h(unit(if !detailed {
                96.
            } else if keys {
                260.
            } else {
                180.
            }))
            .when(detailed, |d| {
                d.child(if background {
                    icon("app-history", 24., p.highlight)
                } else if keys {
                    icon("material-key_off", 34., p.faint)
                } else {
                    icon("material-description", 24., p.highlight)
                })
            })
            .when(keys && detailed, |d| d.pt(unit(32.)))
            .child(
                div()
                    .when(detailed, |d| {
                        d.font_weight(if background {
                            FontWeight::MEDIUM
                        } else {
                            FontWeight::BOLD
                        })
                        .text_size(crate::ui::text(13.))
                        .text_color(p.text)
                    })
                    .child(label),
            )
            .when(background, |d| {
                d.p(unit(24.)).child(div().max_w(unit(420.)).child(hint))
            })
            .when(detailed && !background, |d| d.child(hint))
    }

    pub(super) fn library_routes(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let zh = self.zh;
        let p = self.palette;
        let profiles = self
            .store
            .profiles
            .iter()
            .filter(|v| matches!(field(v, "type"), "ssh" | "sftp"));
        let mut body = div()
            .size_full()
            .p(unit(16.))
            .child(self.policy_editor(cx))
            .child(div().mb(unit(12.)).text_color(p.muted).child(tr(
                zh,
                "选择 SSH 或 SFTP 连接以打开连接设置。",
                "Select an SSH or SFTP connection to open its settings.",
            )));
        if profiles.clone().next().is_none() {
            body = body.child(tr(zh, "暂无 SSH 连接", "No SSH connections"))
        }
        body.children(profiles.map(|profile| {
            let id = field(profile, "id").to_owned();
            let mode = match field(
                &self.library.policy.snapshot["policy"]["servers"][&id],
                "mode",
            ) {
                "fixed" => tr(zh, "固定线路", "Fixed route"),
                "auto" => tr(zh, "自动择优", "Automatic"),
                "preferred" => tr(zh, "首选线路", "Preferred route"),
                _ => tr(zh, "继承", "Inherited"),
            };
            p.action_button(format!("ssh-route-{id}"))
                .ghost()
                .rounded(unit(6.))
                .h(unit(32.))
                .justify_start()
                .text_color(p.text)
                .w_full()
                .compact_label(format!("{} · {mode}", field(profile, "name")))
                .on_click(
                    cx.listener(move |ws, _, w, cx| {
                        ws.edit_profile(Some(id.clone()), false, w, cx)
                    }),
                )
        }))
        .overflow_y_scrollbar()
    }
}
