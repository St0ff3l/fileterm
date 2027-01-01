use super::*;
use crate::ui::unit;

impl Workspace {
    pub(crate) fn topology_proxy_address(&self, id: &str) -> Option<String> {
        self.topology.routes.addresses.get(id).cloned()
    }
    pub(crate) fn topology_removable(&self, id: &str) -> bool {
        let t = &self.topology;
        t.loaded
            && !(t.show_routes && t.routes.ids.contains(id))
            && t.board.nodes.iter().any(|n| n["id"] == id && t.visible(n))
    }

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
        let notice = |id: &'static str, message: &'static str| {
            div()
                .id(id)
                .test_support()
                .text_color(self.palette.danger)
                .text_size(crate::ui::text(12.))
                .line_height(crate::ui::text(18.))
                .aria_label(message)
                .child(message)
        };
        self.topology_selection(w, cx)
            .when(self.topology.save_failed, |panel| {
                panel.child(notice("topology-save-error", save_error(self.zh)))
            })
            .when(
                self.topology.show_routes && self.topology.proxy_failed,
                |panel| {
                    panel.child(notice(
                        "topology-proxy-error",
                        tr(
                            self.zh,
                            "无法读取代理配置。",
                            "Could not load proxy configurations.",
                        ),
                    ))
                },
            )
    }

    fn topology_selection(&self, w: &Window, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let state = &self.topology;
        let mut panel = div()
            .flex()
            .flex_col()
            .p(unit(14.))
            .gap(unit(12.))
            .line_height(crate::ui::text(16.))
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
            let help = if state.board.nodes.iter().any(|n| state.visible(n)) {
                tr(
                    zh,
                    "选择画布中的节点或连线，查看详情。",
                    "Select a node or a link to see its details.",
                )
            } else {
                tr(
                    zh,
                    "选择一个已保存的连接，再点「+」添加节点。",
                    "Select a saved connection, then click + to add it.",
                )
            };
            return panel.child(div().text_color(p.muted).child(help));
        };
        let id = state.selected.clone();
        let title = self.topology_title(node);
        let profile = self.store.profiles.iter().find(|v| v["id"] == id);
        panel = panel.child(self.topology_facts(title, &id, profile));
        let role = profile
            .and_then(|p| p["deviceRole"].as_str())
            .or_else(|| node["role"].as_str())
            .unwrap_or("server");
        if profile.is_some() {
            panel = panel.child(self.server_actions(&id, true, cx));
        }
        if profile.is_some() {
            let key = id.clone();
            let roles = super::facts::ROLES
                .into_iter()
                .chain(["proxy", "custom"])
                .filter(|k| super::facts::allowed_role(k, role))
                .map(|k| {
                    (
                        json!(k),
                        crate::manager::dashboard::role_info(k, zh).1.into(),
                    )
                })
                .collect();
            let identity = div()
                .flex()
                .flex_col()
                .gap(unit(8.))
                .py(unit(12.))
                .border_b_1()
                .border_color(p.border)
                .text_color(p.muted)
                .text_size(crate::ui::text(12.))
                .child(tr(zh, "设备类型", "Device role"))
                .child(
                    select("role", json!(role), roles, p, cx, move |ws, v, _, cx| {
                        if ws.can_navigate() {
                            ws.topology_role(&key, v, cx);
                        }
                    })
                    .panel(false),
                );
            panel = panel.child(
                identity
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .gap(unit(6.))
                            .child(tr(zh, "画板显示名称", "Canvas label"))
                            .child(
                                p.panel_button("topology-restore-label", zh, w)
                                    .panel_label(tr(zh, "恢复原名", "Restore original name"))
                                    .disabled(state.label.read(cx).value().is_empty())
                                    .on_click(cx.listener(|ws, _, w, cx| {
                                        ws.topology
                                            .label
                                            .update(cx, |label, cx| label.replace_all("", w, cx));
                                    })),
                            ),
                    )
                    .child(crate::ui::form_input(&state.label, p, w, cx)),
            );
        }
        panel = panel.child(self.topology_disclosure(
            super::services::DISPLAY,
            tr(zh, "节点显示", "Display settings"),
            cx,
        ));
        if state.display_expanded {
            let key = id.clone();
            let sizes = [
                ("compact", "紧凑", "Compact"),
                ("standard", "标准", "Standard"),
                ("expanded", "展开", "Expanded"),
            ]
            .into_iter()
            .map(|(k, cn, en)| (json!(k), tr(zh, cn, en).into()))
            .collect();
            panel = panel.child(tr(zh, "节点大小", "Node size")).child(select(
                "size",
                node["size"].clone(),
                sizes,
                p,
                cx,
                move |ws, v, _, cx| {
                    if !ws.can_navigate()
                        || ws.topology.selected != key
                        || ws.topology.link_draft.is_some()
                        || !ws.topology.display_expanded
                    {
                        return;
                    }
                    ws.update_node(
                        &key,
                        |n| {
                            n["size"] = v;
                            super::metrics::fit(n);
                        },
                        cx,
                    );
                },
            ));
            if profile.is_some_and(super::services::supports_metrics) {
                panel = panel.child(self.metric_choices(node, cx));
            }
        }
        if profile.is_some_and(|p| p["type"] != "serial") {
            panel = panel.child(self.service_settings(node, w, cx));
        }
        panel = self.topology_relations(panel, w, cx);
        if !id.starts_with("topology-proxy:") {
            let mut options = vec![(
                json!(""),
                tr(zh, "选择另一个节点", "Select another node").into(),
            )];
            options.extend(
                state
                    .board
                    .nodes
                    .iter()
                    .filter(|n| {
                        n["id"] != id
                            && state.visible(n)
                            && !n["id"]
                                .as_str()
                                .unwrap_or_default()
                                .starts_with("topology-proxy:")
                    })
                    .map(|n| (n["id"].clone(), self.topology_title(n))),
            );
            let key = id.clone();
            let available = options.len() > 1;
            let target = state.target.clone();
            let valid = !target.is_empty() && options.iter().any(|(v, _)| v == &target);
            let picker = select(
                "topology-link-target",
                if valid { json!(target) } else { json!("") },
                options,
                p,
                cx,
                move |ws, v, _, cx| {
                    if !ws.can_navigate()
                        || ws.topology.selected != key
                        || ws.topology.link_draft.is_some()
                    {
                        return;
                    }
                    let s = &mut ws.topology;
                    let Some(target) = v.as_str().filter(|target| {
                        *target != s.selected
                            && !target.starts_with("topology-proxy:")
                            && s.board
                                .nodes
                                .iter()
                                .any(|n| n["id"] == *target && s.visible(n))
                    }) else {
                        return;
                    };
                    s.target = target.to_owned();
                    cx.notify();
                },
            )
            .unavailable(vec![json!("")])
            .panel(!available);
            let exists = valid && state.board.link(&id, &target).is_some();
            let key = id.clone();
            panel = panel.child(
                line().child(div().flex_1().min_w_0().child(picker)).child(
                    p.action_button("topology-link")
                        .disabled(!valid)
                        .panel_label(if exists {
                            tr(zh, "删除连线", "Remove link")
                        } else {
                            tr(zh, "添加连线", "Add link")
                        })
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            let s = &ws.topology;
                            if !ws.can_navigate()
                                || !valid
                                || s.selected != key
                                || s.target != target
                                || s.link_draft.is_some()
                                || !s
                                    .board
                                    .nodes
                                    .iter()
                                    .any(|n| n["id"] == target && s.visible(n))
                                || exists != s.board.link(&key, &target).is_some()
                            {
                                return;
                            }
                            if s.board.link(&s.selected, &s.target).is_some() {
                                ws.confirm_topology_removal(true, w, cx);
                                return;
                            }
                            if let Some(board) = s.manual_link() {
                                ws.save_board(board, cx);
                            }
                        })),
                ),
            );
        }
        let dirty =
            state.memo.read(cx).value().as_str() != node["memo"].as_str().unwrap_or_default();
        panel = panel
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
                    .child(crate::ui::form_textarea(&state.memo, p, w, cx)),
            )
            .child(
                div().flex().child(
                    p.panel_button("topology-save", zh, w)
                        .disabled(!dirty)
                        .panel_label(tr(zh, "保存", "Save"))
                        .on_click(cx.listener(|ws, _, _, cx| ws.save_topology_memo(cx))),
                ),
            );
        if !self.topology_removable(&id) {
            return panel;
        }
        panel.child(
            p.panel_button("topology-remove", zh, w)
                .panel_label(tr(zh, "移除节点", "Remove node"))
                .on_click(cx.listener(|ws, _, w, cx| ws.confirm_topology_removal(false, w, cx))),
        )
    }
    pub(crate) fn confirm_topology_removal(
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
        let view = cx.weak_entity();
        let id = self.topology.selected.clone();
        let target = self.topology.target.clone();
        let stored = self.topology.stored.clone();
        let board = &self.topology.board;
        let text = if link {
            let Some(index) = board.link(&id, &target) else {
                return;
            };
            self.endpoints_label(&board.links[index])
        } else {
            if !self.topology_removable(&id) {
                return;
            }
            let Some(node) = board.nodes.iter().find(|n| n["id"] == id) else {
                return;
            };
            if let Some(handle) = self.topology.focus.get(&id) {
                handle.focus(w, cx);
            }
            let name = self.topology_title(node);
            if zh {
                format!("从画板移除「{name}」及其连线。已保存的连接会保留。")
            } else {
                format!(
                    "Remove “{name}” and its links from the board. The saved connection stays available."
                )
            }
        };
        w.open_alert_dialog(cx, move |d, w, cx| {
            let failed = view
                .upgrade()
                .is_some_and(|ws| ws.read(cx).topology.save_failed);
            let view = view.clone();
            let id = id.clone();
            let target = target.clone();
            let stored = stored.clone();
            crate::ui::confirm::action(d, cx, title, Some(text.clone()))
                .in_window(w)
                .when(failed, |dialog| {
                    dialog.child(crate::interaction::modal_error(
                        *cx.global::<crate::Palette>(),
                        save_error(zh).to_owned(),
                    ))
                })
                .ok_text(title)
                .ok_variant(ButtonVariant::Danger)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_ok(move |_, w, cx| {
                    view.update(cx, |ws, cx| {
                        if ws.store.locked
                            || ws.page != crate::Page::Topology
                            || ws.topology.selected != id
                            || ws.topology.stored != stored
                            || (link && ws.topology.target != target)
                            || (!link && !ws.topology_removable(&id))
                        {
                            return true;
                        }
                        let mut board = ws.topology.board.clone();
                        if link {
                            if let Some(i) = board.link(&id, &target) {
                                board.links.remove(i);
                            }
                        } else {
                            board.remove(&id);
                        }
                        if !ws.save_board(board, cx) {
                            w.refresh();
                            return false;
                        }
                        if !link || ws.topology.link_draft.is_some() {
                            ws.topology.select(String::new(), w, cx);
                        }
                        true
                    })
                    .unwrap_or(true)
                })
        });
    }
}

fn save_error(zh: bool) -> &'static str {
    tr(zh, "无法保存画板更改。", "Could not save the board change.")
}
