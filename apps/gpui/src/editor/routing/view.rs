use super::super::{
    Choice,
    fields::{Form, row},
    interfaces::NetworkInterfaces,
    network::{ROUTE_SLOTS, candidates, jumps},
};
use super::{
    Action, RouteService,
    rules::{self, Source},
};
use crate::ui::PanelButton as _;
use crate::{
    tr,
    ui::{text, unit},
};
use gpui_kit::{
    Div,
    component::{Disableable, Sizable, button::ButtonVariants},
    div,
    prelude::*,
};

pub(super) fn origin(source: Source<'_>, zh: bool) -> String {
    match source {
        Source::Server => tr(zh, "当前主机", "This host").into(),
        Source::Manual => tr(zh, "使用连接代理或网卡", "Connection proxy or interface").into(),
        Source::Direct => tr(zh, "系统直连", "System direct").into(),
        Source::Conflict => tr(
            zh,
            "同优先级标签的线路冲突",
            "Conflicting routes on equally ranked tags",
        )
        .into(),
        Source::Global => tr(zh, "全局策略", "Global policy").into(),
        Source::Tag(tag) => format!("{} · {tag}", tr(zh, "标签", "Tag")),
    }
}

fn inherit_label(source: Source<'_>, zh: bool) -> String {
    let detail = match source {
        Source::Global => tr(zh, "跟随全局默认", "follow global default").to_owned(),
        Source::Tag(tag) => format!("{} · {tag}", tr(zh, "跟随标签", "follow tag")),
        Source::Conflict => tr(zh, "标签规则冲突", "conflicting tag rules").to_owned(),
        Source::Manual => {
            tr(zh, "使用连接代理或网卡", "use connection proxy or adapter").to_owned()
        }
        Source::Direct => tr(zh, "系统直连", "system direct").to_owned(),
        Source::Server => origin(source, zh),
    };
    if zh {
        format!("不单独设置（{detail}）")
    } else {
        format!("No custom rule ({detail})")
    }
}

impl Form<'_, '_> {
    pub(in crate::editor) fn supports_editor_routes(&self) -> bool {
        let Some(id) = self.editor.editing_id() else {
            return true;
        };
        self.cx.try_global::<RouteService>().is_some()
            && self.profiles.iter().any(|p| {
                p["id"] == id
                    && p["type"] == "ssh"
                    && p["authType"] != "sshConfig"
                    && jumps(p).is_empty()
            })
    }

    fn controls(&self, i: usize, count: usize) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let mut line = div().flex().items_center().gap(unit(4.));
        for (id, delta, label, disabled) in [
            ("up", -1, tr(zh, "上移", "Move up"), i == 0),
            ("down", 1, tr(zh, "下移", "Move down"), i + 1 >= count),
            ("remove", 0, tr(zh, "移除", "Remove"), false),
        ] {
            if count == 1 && delta != 0 {
                continue;
            }
            let revision = self.editor.revision.clone();
            line = line.child(
                p.icon_button(format!("editor-route-{id}-{i}"))
                    .small()
                    .ghost()
                    .size(unit(28.))
                    .p_0()
                    .map(crate::ui::button_tip(label))
                    .child(crate::icon(
                        match id {
                            "up" => "app-arrow-up",
                            "down" => "app-arrow-down",
                            _ => "app-trash",
                        },
                        14.,
                        if id == "remove" { p.danger } else { p.muted },
                    ))
                    .accessibility_label(format!("{} {} {label}", tr(zh, "线路", "Route"), i + 1))
                    .disabled(disabled || self.editor.testing || self.editor.routing.busy())
                    .on_click(self.cx.listener(move |view, _, _, cx| {
                        if !view.store.locked
                            && let Some(editor) = &mut view.editor
                            && editor.network_revision() == Some(revision.as_str())
                        {
                            editor.adjust(i, delta);
                            cx.notify()
                        }
                    })),
            );
        }
        line
    }

    pub(in crate::editor) fn route_policy(&mut self) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let form = &self.editor.form;
        let existing = self.editor.editing_id().is_some();
        let state = &self.editor.routing;
        let busy = self.editor.testing || state.busy();
        let heading = row()
            .flex_wrap().gap_x(unit(12.)).gap_y(unit(8.))
            .child(
                self.hint(if existing {
                    tr(
                        zh,
                        "单台选路会覆盖手动代理和网卡。选路用「保存 SSH 线路」，手动代理和网卡用窗口底部的「保存」。",
                        "A server route overrides manual proxy and adapter settings. Use “Save SSH route” for routing rules, or the form’s “Save” for manual proxy and adapter settings.",
                    )
                } else {
                    tr(
                        zh,
                        "线路随连接一起保存，可在「SSH 选路与故障切换」中统一管理。",
                        "This route saves with the connection and appears in SSH Routing and Failover.",
                    )
                })
                .text_color(p.faint).line_height(text(17.4))
                .flex_grow(1.).flex_basis(unit(200.)).min_w_0(),
            )
            .when(existing || self.cx.try_global::<NetworkInterfaces>().is_some(), |heading| heading.child(
                self.network_action(
                    "editor-route-refresh",
                    tr(zh, "刷新列表", "Refresh list"),
                    true,
                )
                .disabled(busy || existing && self.editor.route_pending())
                .on_click(self.cx.listener(|view, _, _, cx| {
                    view.refresh_editor_routes(None, cx);
                    view.refresh_interfaces(cx);
                    view.run_route(Action::Read, cx);
                })),
            ));
        let mut body = self
            .network_group(tr(zh, "SSH 连接出口", "SSH connection route"))
            .child(heading);
        if let Some(msg) = &state.feedback {
            body = body.child(
                div()
                    .text_size(text(12.))
                    .text_color(if msg.is_ok() { p.success } else { p.danger })
                    .child(match msg {
                        Ok(s) | Err(s) => s.clone(),
                    }),
            );
        }
        if state.busy() {
            body = body.child(self.hint(tr(zh, "正在处理线路策略…", "Processing route policy…")));
        }
        if existing && !self.editor.routing_ready() {
            return body;
        }
        let mode = self.editor.route_mode();
        let inherit = inherit_label(rules::resolve(form, &state.policy, None).0, zh);
        let options = vec![
            Choice("inherit".into(), inherit),
            Choice("auto".into(), tr(zh, "自动择优", "Automatic").into()),
            Choice(
                "preferred".into(),
                tr(zh, "首选线路", "Preferred route").into(),
            ),
            Choice("fixed".into(), tr(zh, "固定线路", "Fixed route").into()),
        ];
        body = body.child(self.choices("routeMode", tr(zh, "线路策略", "Route policy"), options));
        if mode != "inherit" {
            body = body.child(self.slots());
        }
        if existing {
            let dirty = self.editor.route_pending();
            if state.changed && dirty {
                body = body.child(
                    self.hint(tr(
                        zh,
                        "其他窗口已更新策略。可放弃本次更改后重新读取。",
                        "Policy changed elsewhere. Discard this draft to reload.",
                    ))
                    .text_color(p.warning),
                );
            }
            body = body.child(
                row()
                    .justify_end()
                    .gap(unit(8.))
                    .child(
                        p.action_button("editor-route-reset")
                            .small()
                            .compact_label(tr(zh, "放弃更改", "Discard changes"))
                            .disabled(!dirty || busy)
                            .on_click(self.cx.listener(|ws, _, _, cx| {
                                if let Some(e) = ws.editor.as_mut()
                                    && !ws.store.locked
                                    && !e.routing.busy()
                                    && !e.testing
                                {
                                    e.routing.draft = None;
                                    e.routing.empty_mode = None;
                                    e.routing.feedback = None;
                                    e.revision = fileterm_lib::storage::new_id("draft");
                                    if e.routing.changed {
                                        ws.run_route(Action::Read, cx)
                                    }
                                    cx.notify();
                                }
                            })),
                    )
                    .child(
                        p.action_button("editor-route-save")
                            .small()
                            .primary()
                            .compact_label(tr(zh, "保存 SSH 线路", "Save SSH route"))
                            .disabled(self.editor.route_request(Action::Save).is_none())
                            .on_click(
                                self.cx
                                    .listener(|ws, _, _, cx| ws.run_route(Action::Save, cx)),
                            ),
                    ),
            );
            body = body.child(self.route_status());
        }
        body
    }

    fn slots(&mut self) -> Div {
        let form = &self.editor.form;
        let p = self.palette;
        let mode = self.editor.route_mode();
        let zh = self.zh;
        let mut body = div().flex().flex_col().gap(unit(6.));
        let paths = candidates(self.editor.current_rule());
        for (i, key) in ROUTE_SLOTS.iter().enumerate() {
            if i > paths.len() || (mode == "fixed" && i > 0) {
                break;
            }
            let current = paths.get(i);
            let mut items = vec![];
            if current.is_none() {
                items.push(Choice(
                    String::new(),
                    tr(zh, "添加候选线路", "Add candidate").into(),
                ));
            }
            if !paths
                .iter()
                .any(|path| path["type"] == "direct" && Some(path) != current)
            {
                items.push(Choice(
                    "direct".into(),
                    tr(zh, "系统直连", "System direct").into(),
                ));
            }
            for proxy in &self.editor.proxies {
                let Some(id) = proxy["id"].as_str() else {
                    continue;
                };
                if paths
                    .iter()
                    .any(|path| path["proxyId"] == id && Some(path) != current)
                {
                    continue;
                }
                items.push(Choice(
                    format!("proxy:{id}"),
                    proxy["name"].as_str().unwrap_or_default().into(),
                ));
            }
            items.extend(self.editor.interfaces.choices(form, &paths, current));
            if let Some(current) = current {
                let selected = current["proxyId"]
                    .as_str()
                    .map(|id| format!("proxy:{id}"))
                    .or_else(|| {
                        current["adapterId"]
                            .as_str()
                            .map(|id| format!("interface:{id}"))
                    })
                    .unwrap_or_else(|| "direct".into());
                if !items.iter().any(|item| item.0 == selected) {
                    items.push(Choice(
                        selected.clone(),
                        tr(zh, "线路已不存在", "Missing route").into(),
                    ));
                }
                items.sort_by_key(|item| item.0 != selected);
            } else if items.len() == 1 {
                break;
            }
            body = body.child(
                row()
                    .child(
                        div()
                            .text_size(crate::ui::text(12.))
                            .text_color(p.muted)
                            .child(if mode == "preferred" && i == 0 {
                                tr(zh, "首选", "Primary").to_owned()
                            } else {
                                (i + 1).to_string()
                            }),
                    )
                    .child(self.choices(key, "", items).flex_1())
                    .when(current.is_some(), |d| {
                        d.child(self.controls(i, paths.len()))
                    }),
            );
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn inherited_route_label_identifies_the_source() {
        assert_eq!(
            inherit_label(Source::Direct, true),
            "不单独设置（系统直连）"
        );
        assert_eq!(
            inherit_label(Source::Tag("lab"), false),
            "No custom rule (follow tag · lab)"
        );
        assert_eq!(
            inherit_label(Source::Conflict, true),
            "不单独设置（标签规则冲突）"
        );
        assert_ne!(
            inherit_label(Source::Manual, false),
            inherit_label(Source::Global, false)
        );
    }
}
