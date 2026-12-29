use super::*;
use crate::ui::unit;

impl Workspace {
    fn save_topology_memo(&mut self, cx: &mut Context<Self>) {
        let id = self.topology.selected.clone();
        let memo = self.topology.memo.read(cx).value().to_string();
        if memo.encode_utf16().count() > 2000 {
            self.show_error(
                tr(
                    self.zh,
                    "备忘录最多 2000 字符。",
                    "Use up to 2000 characters for the memo.",
                )
                .into(),
                cx,
            );
            return;
        }
        if self
            .topology
            .board
            .nodes
            .iter()
            .any(|n| n["id"] == id && n["memo"].as_str().unwrap_or_default() != memo)
        {
            self.update_node(&id, |n| n["memo"] = json!(memo), cx);
        }
    }
    pub(super) fn topology_details(&self, w: &Window, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let state = &self.topology;
        let mut panel = div()
            .flex()
            .flex_col()
            .p(unit(14.))
            .gap(unit(10.))
            .text_size(crate::ui::text(13.));
        if let Some(draft) = &state.link_draft {
            return self.link_editor(panel, draft, w, cx);
        }
        panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(tr(
            zh,
            "连接信息",
            "Connection details",
        )));
        let Some(node) = state.board.nodes.iter().find(|n| n["id"] == state.selected) else {
            return panel.child(div().text_color(p.muted).child(tr(
                zh,
                "选择画布中的节点或连线，查看详情。",
                "Select a node or link on the canvas to see details.",
            )));
        };
        let id = state.selected.clone();
        let title = state
            .routes
            .names
            .get(&id)
            .cloned()
            .unwrap_or_else(|| name(&self.store.profiles, node, zh));
        panel = panel.child(title.clone());
        if self.store.profiles.iter().any(|v| v["id"] == id) {
            let key = id.clone();
            panel = panel.child(
                p.action_button("topology-connect")
                    .primary()
                    .label(tr(zh, "连接", "Connect"))
                    .on_click(cx.listener(move |ws, _, w, cx| ws.open_profile(key.clone(), w, cx))),
            );
        }
        for (field, label, options) in [
            (
                "role",
                tr(zh, "设备类型", "Device type"),
                vec![
                    ("server", "服务器", "Server"),
                    ("vm", "虚拟机", "Virtual machine"),
                    ("workstation", "个人电脑", "Workstation"),
                    ("firewall", "防火墙", "Firewall"),
                    ("router", "路由器", "Router"),
                    ("switch", "交换机", "Switch"),
                    ("database", "数据库", "Database"),
                    ("storage", "存储设备", "Storage"),
                    ("proxy", "代理", "Proxy"),
                    ("custom", "其他设备", "Custom"),
                ],
            ),
            (
                "size",
                tr(zh, "节点大小", "Node size"),
                vec![
                    ("compact", "紧凑", "Compact"),
                    ("standard", "标准", "Standard"),
                    ("expanded", "展开", "Expanded"),
                ],
            ),
        ] {
            if field == "size" {
                panel = panel.child(self.topology_disclosure(
                    super::services::DISPLAY,
                    tr(zh, "显示设置", "Display settings"),
                    cx,
                ));
                if !state.display_expanded {
                    continue;
                }
            }
            let key = id.clone();
            panel = panel.child(label).child(select(
                field,
                node[field].clone(),
                options
                    .into_iter()
                    .map(|(key, cn, en)| (json!(key), tr(zh, cn, en).into()))
                    .collect(),
                p,
                cx,
                move |ws, v, _, cx| {
                    ws.update_node(
                        &key,
                        |n| {
                            n[field] = v;
                            super::metrics::fit(n);
                        },
                        cx,
                    );
                },
            ));
        }
        let profile = self.store.profiles.iter().find(|v| v["id"] == id);
        if state.display_expanded && profile.is_some_and(super::services::supports_metrics) {
            panel = panel.child(self.metric_choices(node, cx));
        }
        let dirty =
            state.memo.read(cx).value().as_str() != node["memo"].as_str().unwrap_or_default();
        panel = panel
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(unit(6.))
                    .child(tr(zh, "画板显示名称", "Canvas label"))
                    .child(
                        p.panel_button("topology-restore-label", zh, w)
                            .label(tr(zh, "恢复原名", "Restore original name"))
                            .disabled(state.label.read(cx).value().is_empty())
                            .on_click(cx.listener(|ws, _, w, cx| {
                                ws.topology
                                    .label
                                    .update(cx, |label, cx| label.replace_all("", w, cx));
                            })),
                    ),
            )
            .child(Input::new(&state.label).h(unit(32.)))
            .child(tr(zh, "备忘录", "Memo"))
            .child(
                div()
                    .capture_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                        let mods = e.keystroke.modifiers;
                        if matches!(e.keystroke.key.as_str(), "enter" | "return")
                            && (mods.control || mods.platform)
                            && !e.prefer_character_input
                            && !ws.topology.memo.read(cx).is_composing()
                        {
                            w.prevent_default();
                            cx.stop_propagation();
                            ws.save_topology_memo(cx);
                        }
                    }))
                    .child(Textarea::new(&state.memo)),
            )
            .child(
                div().flex().child(
                    p.panel_button("topology-save", zh, w)
                        .disabled(!dirty)
                        .label(tr(zh, "保存", "Save"))
                        .on_click(cx.listener(|ws, _, _, cx| ws.save_topology_memo(cx))),
                ),
            );
        if profile.is_some_and(|p| p["type"] != "serial") {
            panel = panel.child(self.service_settings(node, w, cx));
        }
        let mut options = vec![(
            json!(""),
            tr(zh, "选择另一个节点", "Select another node").into(),
        )];
        options.extend(
            state
                .board
                .nodes
                .iter()
                .filter(|n| n["id"] != id && state.visible(n))
                .map(|n| {
                    (
                        n["id"].clone(),
                        state
                            .routes
                            .names
                            .get(n["id"].as_str().unwrap_or_default())
                            .cloned()
                            .unwrap_or_else(|| name(&self.store.profiles, n, zh)),
                    )
                }),
        );
        panel = panel.child(select(
            "topology-link-target",
            json!(state.target),
            options,
            p,
            cx,
            |ws, v, _, cx| {
                let s = &mut ws.topology;
                s.target = v.as_str().unwrap_or_default().to_owned();
                cx.notify();
            },
        ));
        let exists = state.board.link(&id, &state.target).is_some();
        panel=panel.child(div().flex().child(p.panel_button("topology-link",zh,w)
            .disabled(state.target.is_empty())
            .label(if exists{tr(zh,"删除连线","Remove link")}else{tr(zh,"添加连线","Add link")})
            .on_click(cx.listener(|ws,_,w,cx|{
                let s=&ws.topology;
                if s.board.link(&s.selected,&s.target).is_some(){ws.confirm_topology_removal(true,w,cx);return}
                if s.target.is_empty()||s.target==s.selected||!s.board.nodes.iter().any(|n|n["id"]==s.target){return}
                let mut board=s.board.clone();
                board.links.push(json!({"from":s.selected,"to":s.target,"kind":"relation","direction":"none"}));
                ws.save_board(board,cx);
            }))));
        panel.child(
            p.panel_button("topology-remove", zh, w)
                .label(tr(zh, "移除节点", "Remove node"))
                .on_click(cx.listener(|ws, _, w, cx| ws.confirm_topology_removal(false, w, cx))),
        )
    }
    pub(super) fn confirm_topology_removal(
        &self,
        link: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let zh = self.zh;
        let title = if link {
            tr(zh, "删除连线", "Remove link")
        } else {
            tr(zh, "移除节点", "Remove node")
        };
        let text = if link {
            tr(
                zh,
                "从画板删除这条连线？",
                "Remove this link from the board?",
            )
        } else {
            tr(
                zh,
                "从画板移除节点及其连线。已保存的连接会保留。",
                "Remove this node and its links from the board? The saved connection will remain.",
            )
        };
        let view = cx.weak_entity();
        let id = self.topology.selected.clone();
        let target = self.topology.target.clone();
        w.open_alert_dialog(cx, move |d, _, cx| {
            let view = view.clone();
            let id = id.clone();
            let target = target.clone();
            crate::ui::confirm::action(d, cx, title, Some(text))
                .ok_text(title)
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        let mut board = ws.topology.board.clone();
                        if link {
                            if let Some(i) = board.link(&id, &target) {
                                board.links.remove(i);
                            }
                        } else {
                            board.remove(&id);
                        }
                        if ws.save_board(board, cx) {
                            ws.topology.target.clear();
                            if !link || ws.topology.link_draft.is_some() {
                                ws.topology.select(String::new(), w, cx);
                            }
                        }
                    });
                    true
                })
        });
    }
}
