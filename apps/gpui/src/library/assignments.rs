use super::field;
use crate::ui::PanelButton as _;
use crate::{
    Page, Workspace, icon, tr,
    ui::{selection::SelectionControl, text, unit},
};
use fileterm_lib::{
    commands,
    services::profile_ops::{ProxyAssignment, ProxySource, SshProxyAssignmentInput},
};
use gpui_kit::{
    component::{
        Disableable, WindowExt,
        button::{Button, ButtonVariants},
        input::{InputEvent, InputState},
        scroll::ScrollableElement,
    },
    prelude::*,
    *,
};
use serde_json::Value;
use std::collections::{HashMap, HashSet};

struct Row {
    id: String,
    name: String,
    group: String,
    host: String,
    source: ProxySource,
    route: String,
    assigned: bool,
    conflict: Option<&'static str>,
}

enum Outcome {
    Saved(bool),
    Refreshed(commands::ProxyAssignmentLibrary),
}

pub(super) fn notice(zh: bool, refreshed: bool) -> &'static str {
    if refreshed {
        tr(
            zh,
            "代理变更在新建或手动重连 SSH 会话时生效。",
            "Proxy changes apply when you open or manually reconnect an SSH session.",
        )
    } else {
        tr(
            zh,
            "代理分配已保存。工作区刷新失败，请重新加载 FileTerm。",
            "Proxy assignments were saved. The workspace could not refresh. Reload FileTerm.",
        )
    }
}

fn proxy_names(items: &[Value]) -> HashMap<String, String> {
    items
        .iter()
        .filter(|p| p["host"].is_string())
        .map(|p| (field(p, "id").to_owned(), field(p, "name").to_owned()))
        .collect()
}

struct Assignments {
    owner: WeakEntity<Workspace>,
    proxy: String,
    names: HashMap<String, String>,
    rows: Vec<Row>,
    edits: HashMap<String, bool>,
    search: Entity<InputState>,
    heading: FocusHandle,
    back: FocusHandle,
    review: bool,
    busy: bool,
    error: Option<String>,
    zh: bool,
    masked: bool,
}

fn pending_edits(rows: &[Row], edits: &HashMap<String, bool>) -> HashMap<String, bool> {
    if edits.is_empty() {
        return HashMap::new();
    }
    rows.iter()
        .filter(|row| row.conflict.is_none())
        .filter_map(|row| {
            let checked = *edits.get(&row.id)?;
            (checked != row.assigned).then(|| (row.id.clone(), checked))
        })
        .collect()
}

fn rows(
    profiles: &[Value],
    proxy: &str,
    names: &HashMap<String, String>,
    zh: bool,
    masked: bool,
) -> Vec<Row> {
    let later: HashSet<_> = profiles
        .iter()
        .filter(|p| matches!(p["type"].as_str(), Some("ssh" | "sftp")))
        .flat_map(|p| {
            p["jumpProfileIds"]
                .as_array()
                .into_iter()
                .flatten()
                .skip(1)
                .filter_map(Value::as_str)
        })
        .collect();
    profiles
        .iter()
        .filter(|p| p["type"] == "ssh" && p["authType"] != "sshConfig")
        .filter_map(|p| {
            let id = p["id"].as_str()?;
            let source = ProxySource::from_profile(p);
            let assigned = matches!(&source,ProxySource::Saved{proxy_id} if proxy_id==proxy);
            let route = match &source {
                ProxySource::Direct => tr(zh, "直连", "Direct").to_owned(),
                ProxySource::Saved { proxy_id } => names.get(proxy_id).unwrap_or(proxy_id).clone(),
                ProxySource::Custom { host, port, .. } => {
                    let addr = if masked {
                        "••••".into()
                    } else {
                        format!(
                            "{}:{}",
                            host.as_deref().unwrap_or_default(),
                            port.unwrap_or_default()
                        )
                    };
                    format!(
                        "{} · {addr}",
                        tr(zh, "自定义代理 (单次配置)", "Custom Proxy (One-off)")
                    )
                }
            };
            let own = match p.get("jumpProfileIds") {
                Some(v) => v.as_array().is_none_or(|v| !v.is_empty()),
                None => !p["jumpProfileId"].is_null(),
            };
            let conflict = if !assigned && !p["sshNetworkInterface"].is_null() {
                Some(tr(
                    zh,
                    "指定出站网卡与代理冲突。",
                    "An outbound interface conflicts with a proxy.",
                ))
            } else if own || (!assigned && later.contains(id)) {
                Some(tr(
                    zh,
                    "与 SSH 跳板路线冲突",
                    "Conflicts with an SSH jump route",
                ))
            } else {
                None
            };
            Some(Row {
                id: id.into(),
                name: field(p, "name").into(),
                group: field(p, "group").into(),
                host: if masked {
                    "••••"
                } else {
                    field(p, "host")
                }
                .into(),
                source,
                route,
                assigned,
                conflict,
            })
        })
        .collect()
}

impl Workspace {
    fn finish_assignment_save(&mut self, refreshed: bool, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        let refreshed = self.store.reload().is_ok() && refreshed;
        if self.page == Page::Proxies {
            self.library.assignment_notice = Some(refreshed);
            self.load_library(cx);
        } else if !refreshed {
            self.show_error(notice(self.zh, false).into(), cx);
        }
        cx.notify();
    }

    pub(super) fn assignment_link(
        &self,
        index: usize,
        id: &str,
        name: &str,
        count: String,
        cx: &Context<Self>,
    ) -> Button {
        let id = id.to_owned();
        let label = tr(self.zh, "管理关联连接", "Manage linked connections");
        self.palette
            .action_button(("proxy-assign", index))
            .ghost()
            .label(count)
            .gap(unit(6.))
            .pl(unit(0.))
            .pr(unit(8.))
            .child(icon("app-connections", 13., self.palette.muted))
            .map(crate::ui::button_tip(label))
            .accessibility_label(format!("{label} · {name}"))
            .on_click(cx.listener(move |ws, _, w, cx| {
                cx.stop_propagation();
                ws.open_assignments(&id, w, cx)
            }))
    }

    pub(super) fn open_assignments(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() || self.page != Page::Proxies {
            return;
        }
        let names = proxy_names(&self.library.items);
        if !names.contains_key(id) {
            return;
        }
        let zh = self.zh;
        self.library.assignment_notice = None;
        cx.notify();
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let owner = cx.weak_entity();
        let form = cx.new(|cx: &mut Context<Assignments>| {
            let search = cx.new(|cx| {
                InputState::new(w, cx).placeholder(tr(
                    zh,
                    "搜索连接、分组或出口",
                    "Search connections, groups, or routes",
                ))
            });
            cx.subscribe(&search, |_, _, _: &InputEvent, cx| cx.notify())
                .detach();
            Assignments {
                owner,
                proxy: id.into(),
                rows: rows(&self.store.profiles, id, &names, zh, masked),
                names,
                search,
                edits: HashMap::new(),
                heading: cx.focus_handle(),
                back: cx.focus_handle(),
                review: false,
                busy: false,
                error: None,
                zh,
                masked,
            }
        });
        let heading = form.read(cx).heading.clone();
        w.open_dialog(cx, move |d, w, cx| {
            let cancel = form.clone();
            let state = form.read(cx);
            let title = if state.review {
                tr(zh, "确认代理变更", "Review proxy changes").to_owned()
            } else {
                let label = tr(zh, "管理关联连接", "Manage linked connections");
                state
                    .names
                    .get(&state.proxy)
                    .map_or_else(|| label.to_owned(), |name| format!("{label} · {name}"))
            };
            let p = *cx.global::<crate::Palette>();
            crate::ui::confirm::panel_dialog(d, p, w, 560.)
                .title(
                    crate::ui::confirm::heading(p, title, (!state.review).then_some("app-shield"))
                        .id("assignment-heading")
                        .role(Role::Heading)
                        .aria_level(2)
                        .track_focus(&state.heading),
                )
                .child(form.clone())
                .on_cancel(move |_, w, cx| cancel.update(cx, |f, cx| f.cancel(w, cx)))
        });
        heading.focus(w, cx);
    }
}

impl Assignments {
    fn cancel(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.busy {
            return false;
        }
        if self.review {
            self.review = false;
            self.heading.focus(w, cx);
            cx.notify();
            return false;
        }
        true
    }
    fn edit(&mut self, id: &str, checked: bool, cx: &mut Context<Self>) {
        if self.busy || self.review {
            return;
        }
        let Some(row) = self
            .rows
            .iter()
            .find(|r| r.id == id && r.conflict.is_none())
        else {
            return;
        };
        if row.assigned == checked {
            self.edits.remove(id);
        } else {
            self.edits.insert(id.to_owned(), checked);
        }
        cx.notify();
    }

    fn selected(&self, r: &Row) -> bool {
        if r.conflict.is_some() {
            r.assigned
        } else {
            self.edits.get(&r.id).copied().unwrap_or(r.assigned)
        }
    }
    fn run(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if ws.store.locked {
            return;
        }
        let app = ws.store.app.clone();
        let input = self.review.then(|| SshProxyAssignmentInput {
            proxy_id: self.proxy.clone(),
            changes: self
                .rows
                .iter()
                .filter(|r| self.selected(r) != r.assigned)
                .map(|r| ProxyAssignment {
                    profile_id: r.id.clone(),
                    assigned: !r.assigned,
                    expected: r.source.clone(),
                })
                .collect(),
        });
        if input
            .as_ref()
            .is_some_and(|input| input.changes.is_empty() || !self.names.contains_key(&self.proxy))
        {
            return;
        }
        let job = ws.store.runtime.spawn(async move {
            if let Some(input) = input {
                commands::app_assign_ssh_proxy(app, input)
                    .await
                    .map(Outcome::Saved)
            } else {
                commands::app_get_proxy_assignment_library(app)
                    .await
                    .map(Outcome::Refreshed)
            }
        });
        let dialog = w.active_dialog(cx);
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |form, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            if let Ok(Outcome::Saved(refreshed)) = &result {
                owner.update(cx, |ws, cx| ws.finish_assignment_save(*refreshed, cx));
            }
            let _ = form.update_in(cx, |f, w, cx| {
                f.busy = false;
                match result {
                    Ok(Outcome::Saved(_)) => {
                        if let Some(id) = dialog {
                            w.close_dialog_by_id(id, cx);
                        }
                    }
                    Ok(Outcome::Refreshed(data)) => {
                        f.names = data.names;
                        if !f.names.contains_key(&f.proxy) {
                            f.rows.clear();
                            f.edits.clear();
                            f.error = Some(
                                tr(
                                    f.zh,
                                    "此代理已删除，请返回代理列表。",
                                    "This proxy was deleted. Return to the proxy list.",
                                )
                                .into(),
                            );
                        } else {
                            f.rows = rows(&data.profiles, &f.proxy, &f.names, f.zh, f.masked);
                            f.edits = pending_edits(&f.rows, &f.edits);
                        }
                    }
                    Err(e) => {
                        if f.review && w.active_dialog(cx) == dialog {
                            f.heading.focus(w, cx);
                        }
                        f.review = false;
                        f.error = Some(e);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
}

impl Render for Assignments {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<crate::Palette>();
        let zh = self.zh;
        let review = self.review;
        let busy = self.busy;
        let query = self.search.read(cx).value().trim().to_lowercase();
        let mut list = div()
            .flex()
            .flex_col()
            .w_full()
            .text_size(text(12.))
            .line_height(text(15.6));
        let mut count = 0;
        let mut changed = false;
        let mut custom = false;
        let mut visible = false;
        for (idx, r) in self.rows.iter().enumerate() {
            let checked = self.selected(r);
            count += usize::from(checked);
            if checked != r.assigned {
                changed = true;
                custom |= matches!(r.source, ProxySource::Custom { .. });
            }
            if review {
                if checked == r.assigned {
                    continue;
                }
            } else if ![&r.name, &r.group, &r.host, &r.route]
                .iter()
                .any(|s| s.to_lowercase().contains(&query))
            {
                continue;
            }
            let summary = div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(2.))
                .child(
                    div()
                        .truncate()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(r.name.clone()),
                )
                .child(
                    div()
                        .truncate()
                        .text_color(p.muted)
                        .text_size(text(11.))
                        .child(if review || r.group.is_empty() {
                            r.host.clone()
                        } else if r.host.is_empty() {
                            r.group.clone()
                        } else {
                            format!("{} · {}", r.group, r.host)
                        }),
                );
            if review {
                let next = if checked {
                    self.names[&self.proxy].as_str()
                } else {
                    tr(zh, "直连", "Direct")
                };
                list = list.child(
                    div()
                        .flex()
                        .items_center()
                        .px(unit(12.))
                        .py(unit(8.))
                        .gap(unit(10.))
                        .when(visible, |d| d.border_t_1().border_color(p.border))
                        .child(summary)
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .justify_end()
                                .gap(unit(6.))
                                .flex_1()
                                .min_w_0()
                                .text_color(p.muted)
                                .child(r.route.clone())
                                .child("→")
                                .child(
                                    div()
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(p.text)
                                        .child(next.to_owned()),
                                ),
                        ),
                );
            } else {
                let id = r.id.clone();
                let disabled = busy || r.conflict.is_some();
                let change = cx.listener(move |f, checked: &bool, _, cx| f.edit(&id, *checked, cx));
                list = list.child(
                    SelectionControl::new(("assignment", idx))
                        .checked(checked)
                        .label(r.name.clone())
                        .disabled(disabled)
                        .into_checkbox(w, cx, change)
                        .min_h(unit(44.))
                        .items_center()
                        .flex_none()
                        .px(unit(12.))
                        .py(unit(6.))
                        .gap(unit(10.))
                        .when(visible, |d| d.border_t_1().border_color(p.border))
                        .when(checked, |d| d.bg(p.active))
                        .when(!disabled && !checked, |d| d.hover(|s| s.bg(p.hover)))
                        .child(summary)
                        .child(
                            div()
                                .id(("assignment-route", idx))
                                .test_support()
                                .flex()
                                .flex_col()
                                .gap(unit(2.))
                                .w(relative(0.35))
                                .min_w_0()
                                .text_right()
                                .text_color(p.muted)
                                .text_size(text(11.))
                                .child(div().truncate().child(r.route.clone()))
                                .when_some(r.conflict, |d, c| {
                                    d.child(div().truncate().text_color(p.warning_text).child(c))
                                }),
                        ),
                );
            }
            visible = true;
        }
        if !visible && self.names.contains_key(&self.proxy) {
            list = list.child(
                div()
                    .text_center()
                    .text_color(p.muted)
                    .py(unit(18.))
                    .px(unit(12.))
                    .child(tr(zh, "没有匹配的连接", "No matching connections")),
            );
        }
        let review_title = tr(zh, "确认代理变更", "Review proxy changes");
        div()
            .flex()
            .flex_col()
            .gap(unit(10.))
            .text_size(text(13.))
            .when(!review, |d| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(8.))
                        .child(
                            div().flex_1().min_w_0().child(
                                crate::ui::compact_input(&self.search, p, w, cx, 28.)
                                    .cleanable(true)
                                    .prefix(icon("manager-app-search", 14., p.faint))
                                    .accessibility_id("assignment-search")
                                    .disabled(busy),
                            ),
                        )
                        .child(
                            p.action_button("assignment-refresh")
                                .ghost()
                                .disabled(busy)
                                .accessibility_label(tr(zh, "刷新", "Refresh"))
                                .map(crate::ui::button_tip(tr(zh, "刷新", "Refresh")))
                                .child(icon("app-refresh", 15., p.muted))
                                .on_click(cx.listener(|f, _, w, cx| f.run(w, cx))),
                        ),
                )
            })
            .when_some(self.error.clone(), |d, e| {
                d.child(div().text_color(p.danger).child(e))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .border_1()
                    .border_color(p.border)
                    .rounded(unit(6.))
                    .overflow_hidden()
                    .when(!review, |d| {
                        d.child(
                            div()
                                .flex()
                                .px(unit(12.))
                                .py(unit(6.))
                                .gap(unit(10.))
                                .border_b_1()
                                .border_color(p.border)
                                .bg(p.panel)
                                .text_color(p.muted)
                                .text_size(text(11.))
                                .line_height(text(14.3))
                                .child(div().w(unit(14.)).flex_none())
                                .child(div().flex_1().child(tr(zh, "连接", "Connection")))
                                .child(div().w(relative(0.35)).text_right().child(tr(
                                    zh,
                                    "当前出口",
                                    "Current route",
                                ))),
                        )
                    })
                    .child(
                        div()
                            .max_h((w.viewport_size().height * 0.44).min(unit(320.)))
                            .child(list)
                            .overflow_y_scrollbar()
                            .id(if review {
                                "assignment-review-list"
                            } else {
                                "assignment-list"
                            }),
                    ),
            )
            .when(review && custom, |d| {
                d.child(div().text_color(p.muted).text_size(text(12.)).child(tr(
                    zh,
                    "被替换的自定义代理及其连接级密码将被清除。",
                    "Replacing a custom proxy clears its connection-specific credentials.",
                )))
            })
            .when(review, |d| {
                d.child(
                    div()
                        .text_size(text(12.))
                        .text_color(p.muted)
                        .child(notice(zh, true)),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_end()
                    .gap(unit(10.))
                    .when(!review, |d| {
                        d.child(
                            div()
                                .flex_1()
                                .text_color(p.muted)
                                .text_size(text(12.))
                                .child(if zh {
                                    format!("已选 {count} 个连接")
                                } else {
                                    format!("{count} selected")
                                }),
                        )
                    })
                    .child(
                        p.action_button("assignment-cancel")
                            .track_focus(&self.back)
                            .disabled(busy)
                            .panel_label(if review {
                                tr(zh, "返回选择", "Back to selection")
                            } else {
                                tr(zh, "取消", "Cancel")
                            })
                            .on_click(cx.listener(|f, _, w, cx| {
                                if f.cancel(w, cx) {
                                    w.close_dialog(cx);
                                }
                            })),
                    )
                    .child(
                        p.action_button("assignment-next")
                            .when(changed, |b| {
                                b.when_else(review && custom, |b| b.danger(), |b| b.primary())
                            })
                            .panel_label(if review {
                                tr(zh, "保存", "Save")
                            } else {
                                review_title
                            })
                            .disabled(busy || !changed)
                            .on_click(cx.listener(move |f, _, w, cx| {
                                if f.review == review && !f.busy {
                                    if review {
                                        f.run(w, cx)
                                    } else {
                                        f.review = true;
                                        f.back.focus(w, cx);
                                        cx.notify();
                                    }
                                }
                            })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{HashMap, Page, ProxyAssignment, SshProxyAssignmentInput, commands, rows};
    use gpui_kit::{component::WindowExt, px, size, test::TestWindowExt};
    use serde_json::json;

    #[test]
    fn eligibility_and_masking() {
        let profiles = json!([
            {"id":"a","type":"ssh","host":"private","proxy":{"type":"http","host":"secret","port":80}},
            {"id":"b","type":"ssh"},
            {"id":"c","type":"ssh","proxyProfileId":"p"},
            {"id":"d","type":"sftp","jumpProfileIds":["a","b","c"]},
            {"id":"e","type":"ssh","sshNetworkInterface":{"name":"eth"}},
            {"id":"f","type":"ssh","authType":"sshConfig"},
            {"id":"g","type":"ssh","jumpProfileId":"a"}
        ]);
        let r = rows(
            profiles.as_array().unwrap(),
            "p",
            &HashMap::new(),
            false,
            true,
        );
        assert_eq!(r.len(), 5);
        assert!(!r[0].host.contains("private") && !r[0].route.contains("secret"));
        assert!(r[0].conflict.is_none() && r[1].conflict.is_some());
        assert!(r[2].assigned && r[2].conflict.is_none());
        assert!(r[3].conflict.is_some() && r[4].conflict.is_some());
    }

    #[test]
    fn refresh_keeps_only_pending_eligible_changes() {
        let profiles = json!([
            {"id":"keep","type":"ssh"},
            {"id":"resolved","type":"ssh"},
            {"id":"blocked","type":"ssh","jumpProfileIds":["jump"]}
        ]);
        let current = rows(
            profiles.as_array().unwrap(),
            "proxy",
            &HashMap::new(),
            false,
            false,
        );
        let edits = HashMap::from([
            ("keep".into(), true),
            ("resolved".into(), false),
            ("blocked".into(), true),
            ("removed".into(), true),
        ]);
        assert_eq!(
            super::pending_edits(&current, &edits),
            HashMap::from([("keep".into(), true)])
        );
    }

    #[test]
    fn refresh_waits_for_library_writer_and_returns_public_profiles() {
        let (store, root) = crate::visual::fixture();
        store.runtime.block_on(async {
            let app = &store.app;
            let public = commands::app_get_connection_library(app.clone())
                .await
                .unwrap();
            let lock = app
                .state::<fileterm_lib::services::workspace::WorkspaceState>()
                .library_mutation
                .clone();
            let guard = lock.lock().await;
            let mut read = std::pin::pin!(commands::app_get_proxy_assignment_library(app.clone()));
            assert!(
                read.as_mut()
                    .poll(&mut std::task::Context::from_waker(std::task::Waker::noop()))
                    .is_pending()
            );
            drop(guard);
            let library = read.await.unwrap();
            assert!(!library.profiles.is_empty());
            assert_eq!(public["profiles"].as_array().unwrap(), &library.profiles);
        });
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn assign_reject_stale_and_detach_in_local_library() {
        let (mut store, root) = crate::visual::fixture();
        let save = commands::app_save_proxy_profile(
            store.app.clone(),
            serde_json::from_value(json!({
                "name":"Test","type":"socks5","host":"localhost","port":1080
            }))
            .unwrap(),
        );
        let proxy = store.runtime.block_on(save).unwrap();
        let id = proxy["id"].as_str().unwrap();
        let assign = |profiles: &[serde_json::Value]| {
            let row = rows(profiles, id, &HashMap::new(), false, false)
                .pop()
                .unwrap();
            commands::app_assign_ssh_proxy(
                store.app.clone(),
                SshProxyAssignmentInput {
                    proxy_id: id.into(),
                    changes: vec![ProxyAssignment {
                        profile_id: row.id,
                        assigned: !row.assigned,
                        expected: row.source,
                    }],
                },
            )
        };
        assert!(store.runtime.block_on(assign(&store.profiles)).unwrap());
        assert!(store.runtime.block_on(assign(&store.profiles)).is_err());
        store.runtime.block_on(commands::app_save_proxy_profile(store.app.clone(),
            serde_json::from_value(json!({"id":id,"name":"Renamed","type":"socks5","host":"localhost","port":1080})).unwrap()
        )).unwrap();
        let latest = store
            .runtime
            .block_on(commands::app_get_proxy_assignment_library(
                store.app.clone(),
            ))
            .unwrap();
        let updated = &latest.profiles;
        let current = rows(updated, id, &latest.names, false, false);
        assert!(current[0].assigned);
        assert_eq!(current[0].route, "Renamed");
        assert!(store.runtime.block_on(assign(updated)).unwrap());
        store.reload().unwrap();
        assert!(!rows(&store.profiles, id, &HashMap::new(), false, false)[0].assigned);
        store
            .runtime
            .block_on(commands::app_delete_proxy_profile(
                store.app.clone(),
                id.to_owned(),
            ))
            .unwrap();
        let latest = store
            .runtime
            .block_on(commands::app_get_proxy_assignment_library(
                store.app.clone(),
            ))
            .unwrap();
        assert!(!latest.names.contains_key(id));
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn saved_assignment_reports_refresh_failure_in_the_current_context(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        cx.executor().allow_parking();
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.set_library_fixture(Page::Proxies);
                ws.finish_assignment_save(false, cx);
            });
        });
        crate::visual::run_until(&view, cx, std::time::Duration::from_secs(10), |_, cx| {
            !view.read(cx).library.loading
        });
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.find("assignment-notice");
            view.update(cx, |ws, cx| {
                assert_eq!(ws.library.assignment_notice, Some(false));
                assert!(ws.error.is_none());
                ws.navigate(Page::Overview, cx);
                ws.finish_assignment_save(true, cx);
                assert!(ws.error.is_none());
                ws.finish_assignment_save(false, cx);
                assert_eq!(
                    ws.error.take().as_deref(),
                    Some(super::notice(ws.zh, false))
                );
                ws.store.locked = true;
                ws.finish_assignment_save(false, cx);
                assert!(ws.error.is_none());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn count_opens_selection_review_and_back(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1522.), px(797.)));
        cx.update(|w,cx|{
            view.update(cx,|ws,cx|{
                ws.set_library_fixture(Page::Proxies);
                ws.library.items=vec![json!({"id":"proxy","type":"socks5","name":"Test","host":"localhost","port":1080})];
                cx.notify();
            });
            w.render_frame(cx);
            w.click(("proxy-assign",0usize),cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.find("assignment-next").disabled(), Some(true));
            w.click(("assignment-route", 0usize), cx);
            w.render_frame(cx);
            assert_ne!(w.find("assignment-next").disabled(), Some(true));
            w.click(("assignment", 0usize), cx);
            w.render_frame(cx);
            assert_eq!(w.find("assignment-next").disabled(), Some(true));
            w.click(("assignment", 0usize), cx);
            w.render_frame(cx);
            w.click("assignment-next", cx);
            w.render_frame(cx);
            assert!(w.try_find("assignment-refresh").is_none());
            w.press("enter", cx);
            w.render_frame(cx);
            assert!(w.try_find("assignment-refresh").is_some());
            w.click("assignment-next", cx);
            w.render_frame(cx);
            w.press("escape", cx);
            w.render_frame(cx);
            assert!(w.try_find("assignment-refresh").is_some());
            w.press("escape", cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
        std::fs::remove_dir_all(root).unwrap();
    }
}
