use super::{actions::Action, field, rows::Row};
use crate::ui::unit;
use crate::{Page, Workspace, chrome::HoverButton, icon, tr};
use gpui_kit::component::{Sizable, spinner::Spinner};
use gpui_kit::{AnyElement, Context, Div, Role, TestSupportExt, div, prelude::*};

pub(super) fn tunnel_error(p: crate::Palette) -> Div {
    div()
        .ml(unit(21.))
        .py(unit(5.))
        .px(unit(9.))
        .border_1()
        .rounded(unit(6.))
        .border_color(p.danger.opacity(0.24))
        .bg(p.panel.blend(p.danger.opacity(0.08)))
        .text_color(p.danger)
        .text_size(crate::ui::text(11.))
        .line_height(crate::ui::text(15.95))
        .whitespace_normal()
}

pub(super) fn line(keys: bool) -> Div {
    div()
        .flex()
        .w_full()
        .items_center()
        .flex_shrink_0()
        .pl(unit(if keys { 16. } else { 14. }))
        .pr(unit(if keys { 16. } else { 22. }))
        .gap(unit(if keys { 12. } else { 10. }))
}

pub(super) fn cell(keys: bool, i: usize) -> Div {
    let d = div().truncate().min_w_0();
    let column = if keys {
        [-1.35, -1.35, -1., -1., 48., 72.][i]
    } else {
        [-1.25, -1.25, 76., 72., -0.62, -0.85, 100.][i]
    };
    if column < 0. {
        d.flex_basis(unit(0.)).flex_grow(-column)
    } else {
        d.w(unit(column)).flex_shrink_0()
    }
}

fn fingerprint(value: &str) -> String {
    if value.len() > 34 && value.is_ascii() {
        format!("{}…{}", &value[..18], &value[value.len() - 12..])
    } else {
        value.to_owned()
    }
}

impl Workspace {
    pub(super) fn tunnel_feedback(
        &self,
        button: gpui_kit::Stateful<Div>,
        idx: usize,
        failure: Option<&str>,
    ) -> gpui_kit::Stateful<Div> {
        let p = self.palette;
        let zh = self.zh;
        if let Some(error) = failure {
            let message = crate::editor::localize_connection_error(error, zh);
            div()
                .id(("tunnel-status-row", idx))
                .flex()
                .flex_col()
                .w_full()
                .flex_none()
                .pt(unit(4.))
                .pb(unit(10.))
                .gap(unit(2.))
                .border_b_1()
                .border_color(p.border)
                .child(button)
                .child(
                    tunnel_error(p)
                        .id(("tunnel-status-error", idx))
                        .test_support()
                        .role(Role::Status)
                        .ml(unit(35.))
                        .mr(unit(22.))
                        .flex()
                        .gap(unit(6.))
                        .child(
                            div()
                                .mt(unit(2.))
                                .flex_none()
                                .child(icon("app-info", 13., p.danger)),
                        )
                        .child(div().min_w_0().child(message.clone()))
                        .tooltip(move |w, cx| crate::ui::compact_tip(message.clone(), w, cx)),
                )
        } else {
            button
        }
    }

    pub(super) fn managed_header(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let keys = self.page == Page::Keys;
        let sort = self.library.sort;
        let name = ("name", tr(zh, "名称", "Name"));
        let kind = ("type", tr(zh, "类型", "Type"));
        let imported = ("imported", tr(zh, "导入时间", "Imported"));
        let references = (
            "references",
            if keys {
                tr(zh, "引用", "References")
            } else {
                tr(zh, "关联连接", "Connections")
            },
        );
        let sort_button = if keys {
            self.sort_menu(self.page, sort, [name, kind, imported, references], cx)
                .into_any_element()
        } else {
            self.sort_menu(
                self.page,
                sort,
                [
                    name,
                    kind,
                    ("updated", tr(zh, "更新时间", "Updated")),
                    references,
                ],
                cx,
            )
            .into_any_element()
        };
        let mut head = line(keys)
            .h(unit(34.))
            .text_color(p.faint)
            .bg(p.sidebar)
            .text_size(crate::ui::text(if keys { 12. } else { 11. }))
            .border_b_1()
            .border_color(p.border)
            .child(cell(keys, 0).flex().child(sort_button));
        if keys {
            head = head
                .child(cell(keys, 1).child(
                    sort.heading(("type", tr(zh, "算法 / 指纹", "Algorithm / fingerprint"))),
                ))
                .child(cell(keys, 2).child(tr(zh, "备注", "Note")))
                .child(cell(keys, 3).child(sort.heading(imported)))
        } else {
            head = head
                .child(cell(keys, 1).child(tr(zh, "主机", "Host")))
                .child(cell(keys, 2).child(tr(zh, "端口 / 状态", "Port / Status")))
                .child(cell(keys, 3).child(tr(zh, "认证", "Auth")))
                .child(cell(keys, 4).child(sort.heading(kind)))
        }
        let refs = if keys { 4 } else { 5 };
        head.child(cell(keys, refs).child(sort.heading(references)))
            .child(
                cell(keys, refs + 1)
                    .text_right()
                    .child(tr(zh, "操作", "Actions")),
            )
    }

    pub(super) fn managed_row(&self, idx: usize, row: Row<'_>, cx: &Context<Self>) -> AnyElement {
        let p = self.palette;
        let zh = self.zh;
        let keys = self.page == Page::Keys;
        let data = row.data;
        let name = field(data, "name").to_owned();
        let failure = data["standaloneStatus"]["error"]
            .as_str()
            .filter(|v| !v.is_empty() && !keys && data["standalone"].is_object());
        let primary = div()
            .when(
                keys && self.library.active.is_empty() && data["folderId"].is_string(),
                |d| d.pl(unit(18.)),
            )
            .flex()
            .items_center()
            .gap(unit(7.))
            .line_height(crate::ui::text(17.5))
            .child(icon(
                if keys {
                    "manager-app-key"
                } else if data["host"].is_string() {
                    "manager-app-shield"
                } else if data["type"] == "http" {
                    "manager-app-cloud"
                } else {
                    "manager-app-connections"
                },
                14.,
                p.faint,
            ))
            .child(div().truncate().child(name.clone()));
        let mut line = line(keys)
            .group("library-row")
            .id(format!("library-row-{idx}"))
            .h(unit(36.))
            .text_size(crate::ui::text(13.))
            .text_color(p.text);
        if keys {
            let encrypted = if data["encrypted"] == true {
                tr(zh, "已加密", "Encrypted")
            } else {
                tr(zh, "未加密", "Unencrypted")
            };
            let note = field(data, "note");
            let time = data["importedAt"]
                .as_i64()
                .and_then(chrono::DateTime::from_timestamp_millis)
                .map(|ts| {
                    ts.with_timezone(&chrono::Local)
                        .format(if zh {
                            "%Y年%-m月%-d日 %H:%M"
                        } else {
                            "%b %-d, %Y %H:%M"
                        })
                        .to_string()
                })
                .unwrap_or_else(|| "—".into());
            let fp = field(data, "fingerprint").to_owned();
            let stack = |i| cell(true, i).flex().flex_col().gap(unit(3.));
            let sub = || {
                div()
                    .truncate()
                    .line_height(crate::ui::text(14.8))
                    .text_size(crate::ui::text(11.))
                    .text_color(p.faint)
            };
            line = line
                .child(
                    stack(0)
                        .id(format!("library-{idx}-cell-0"))
                        .child(primary)
                        .child(sub().pl(unit(21.)).child(encrypted))
                        .test_support(),
                )
                .child(
                    stack(1)
                        .child(
                            div()
                                .truncate()
                                .line_height(crate::ui::text(17.5))
                                .child(field(data, "algorithm").to_owned()),
                        )
                        .child(sub().font(crate::ui::mono(cx)).child(fingerprint(&fp)))
                        .id(format!("library-{idx}-fingerprint"))
                        .tooltip(move |w, cx| crate::ui::compact_tip(fp.clone(), w, cx))
                        .test_support(),
                )
                .child(
                    cell(true, 2)
                        .text_size(crate::ui::text(11.))
                        .text_color(p.faint)
                        .child(if note.is_empty() { "—" } else { note }.to_owned()),
                )
                .child(
                    cell(true, 3)
                        .text_size(crate::ui::text(11.))
                        .text_color(p.faint)
                        .child(time),
                );
        } else {
            let standalone = data["standalone"]["connectionId"].as_str();
            let endpoint = if let Some(id) = standalone {
                self.store
                    .profiles
                    .iter()
                    .find(|profile| profile["id"] == id)
                    .map(|profile| field(profile, "name"))
                    .unwrap_or(tr(
                        zh,
                        "关联的 SSH 连接已不存在",
                        "Associated SSH connection is missing",
                    ))
                    .to_owned()
            } else if !data["host"].is_string() && data["type"] == "ssh" {
                format!(
                    "{} · {} {}",
                    tr(zh, "SSH 隧道", "SSH Tunnels"),
                    data["forwards"].as_array().map_or(0, Vec::len),
                    tr(zh, "转发规则", "Forwarding Rules")
                )
            } else {
                row.cells[2].clone()
            };
            let port = if data["host"].is_string() {
                if self.store.preferences["maskConnectionAddresses"] == true {
                    "••••".into()
                } else {
                    data["port"]
                        .as_u64()
                        .map(|port| port.to_string())
                        .unwrap_or_default()
                }
            } else if data["type"] == "http" {
                format!("{}s", data["timeoutSeconds"].as_u64().unwrap_or(30))
            } else if standalone.is_none() {
                "--".into()
            } else {
                row.cells[2]
                    .split_once(" · ")
                    .map_or("--", |(_, s)| s)
                    .to_owned()
            };
            let configured = data["host"].is_string()
                && (!field(data, "username").is_empty() || data["hasPassword"] == true);
            let auth = if configured {
                tr(zh, "已配置", "Configured")
            } else {
                tr(zh, "未配置", "Not configured")
            };
            line = line
                .when(failure.is_none(), |d| d.border_b_1().border_color(p.border))
                .child(
                    cell(false, 0)
                        .id(format!("library-{idx}-cell-0"))
                        .child(primary)
                        .test_support(),
                )
                .child(cell(false, 1).text_color(p.faint).child(endpoint))
                .child(
                    cell(false, 2)
                        .text_color(if standalone.is_some() {
                            match field(&data["standaloneStatus"], "status") {
                                "starting" | "stopping" => p.info,
                                "error" => p.danger,
                                "running" => p.success,
                                _ => p.muted,
                            }
                        } else {
                            p.muted
                        })
                        .when(standalone.is_some(), |d| {
                            d.text_size(crate::ui::text(11.))
                                .font_weight(gpui_kit::FontWeight::MEDIUM)
                        })
                        .child(port),
                )
                .child(
                    cell(false, 3)
                        .id(("proxy-auth", idx))
                        .aria_label(auth)
                        .tooltip(move |w, cx| crate::ui::compact_tip(auth, w, cx))
                        .flex()
                        .items_center()
                        .gap(unit(5.))
                        .text_size(crate::ui::text(11.))
                        .text_color(if configured { p.success } else { p.muted })
                        .when(configured, |d| d.child(icon("app-lock", 12., p.success)))
                        .child(if configured { auth } else { "--" }),
                )
                .child(
                    cell(false, 4)
                        .text_size(crate::ui::text(11.))
                        .text_color(match field(data, "type") {
                            "http" if data["host"].is_string() => p.success,
                            "http" => p.warning,
                            _ => p.info,
                        })
                        .child(row.cells[1].clone()),
                );
        }
        let refs = if keys { 4 } else { 5 };
        let standalone = data["standalone"]["connectionId"].is_string();
        let mut actions = cell(keys, refs + 1)
            .flex()
            .items_center()
            .justify_end()
            .gap(unit(if keys || standalone { 4. } else { 6. }));
        let mut buttons = row.actions;
        if keys && !buttons.contains(&Action::DeleteKey) {
            buttons.push(Action::DeleteKey)
        }
        for action in buttons {
            if action == Action::TestProxy {
                actions = actions.child(self.proxy_test_button(idx, &row.id, cx));
                continue;
            }
            let (label, symbol) = action.info(zh);
            let id = row.id.clone();
            let disabled = (action == Action::DeleteKey && !self.can_delete_key(&id))
                || (matches!(action, Action::EditRoute | Action::DeleteTunnel)
                    && super::route_menu::active(data)
                    || self.library.tunnel_pending.contains_key(&id)
                    || (action == Action::StopTunnel
                        && data["standaloneStatus"]["status"] == "stopping"));
            let toggle = matches!(action, Action::StartTunnel | Action::StopTunnel);
            let tip = if toggle {
                if action == Action::StopTunnel {
                    tr(zh, "停止", "Stop")
                } else {
                    tr(zh, "启动", "Start")
                }
            } else if disabled && action == Action::DeleteKey {
                tr(
                    zh,
                    "该密钥仍被连接引用，无法删除",
                    "This key is still referenced by a connection and cannot be deleted",
                )
            } else {
                label
            };
            let glyph = match symbol {
                "app-trash" => "manager-app-trash",
                "app-edit" => "manager-app-edit",
                _ => symbol,
            };
            let color = if action.destructive() || action == Action::StopTunnel {
                p.danger
            } else {
                p.text
            };
            actions = actions.child(
                div()
                    .id(format!("library-{idx}-{action:?}"))
                    .role(Role::Button)
                    .aria_label(if toggle {
                        format!("{tip} · {name}")
                    } else {
                        format!("{label} {name}")
                    })
                    .flex()
                    .size(unit(28.))
                    .items_center()
                    .justify_center()
                    .rounded(unit(6.))
                    .border_1()
                    .border_color(p.border)
                    .when(keys && disabled, |d| {
                        d.cursor_not_allowed()
                            .a11y_synthetic_children(|b| b.parent_node().set_disabled())
                    })
                    .when(standalone && disabled, |d| {
                        d.opacity(0.35)
                            .cursor_not_allowed()
                            .a11y_synthetic_children(|b| b.parent_node().set_disabled())
                    })
                    .when(!standalone, |d| {
                        d.opacity(0.).group_hover("library-row", |s| {
                            s.opacity(if disabled { 0.35 } else { 0.62 })
                        })
                    })
                    .group("library-action")
                    .when(toggle && disabled, |d| {
                        d.child(
                            div()
                                .id(("standalone-spinner", idx))
                                .test_support()
                                .child(Spinner::new().with_size(unit(12.))),
                        )
                    })
                    .when(!(toggle && disabled), |d| {
                        d.child(icon(glyph, 14., p.faint).when(!disabled, |i| {
                            i.group_hover("library-action", |s| s.text_color(color))
                        }))
                    })
                    .tooltip(move |w, cx| crate::ui::compact_tip(tip, w, cx))
                    .when(!disabled, |d| {
                        d.tab_index(0)
                            .cursor_pointer()
                            .focus_visible(|s| s.opacity(1.).border_color(p.focus_ring))
                            .hover(|s| {
                                s.opacity(1.)
                                    .bg(if action == Action::StopTunnel {
                                        p.danger_surface
                                    } else {
                                        p.hover
                                    })
                                    .border_color(color)
                            })
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                cx.stop_propagation();
                                ws.library_action(action, &id, w, cx)
                            }))
                    })
                    .test_support(),
            );
        }
        let usage = if !keys && data["host"].is_string() {
            cell(keys, refs).child(self.assignment_link(
                idx,
                &row.id,
                &name,
                row.cells[3].clone(),
                cx,
            ))
        } else {
            cell(keys, refs).child(row.cells[3].clone())
        };
        let button = line.child(usage).child(actions);
        let button = self.tunnel_feedback(button, idx, failure);
        let button = button.when(!keys, |b| self.interactive_route(b, data, cx));
        let button = button.when(keys, |b| self.key_drag(b, &row.id, &name, false, cx));
        let button = button.when(!keys && self.library.sort.column == "custom", |b| {
            self.proxy_drag(b, data, cx)
        });
        HoverButton::new(button, move |d, t| d.bg(p.hover.opacity(t))).into_any_element()
    }
}
