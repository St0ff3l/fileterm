use super::*;

impl Topology {
    pub(super) fn sync_focus(&mut self, cx: &mut App) {
        let mut previous = std::mem::take(&mut self.focus);
        self.focus = self
            .board
            .nodes
            .iter()
            .filter_map(|n| n["id"].as_str())
            .map(|id| {
                (
                    id.to_owned(),
                    previous
                        .remove(id)
                        .unwrap_or_else(|| cx.focus_handle().tab_stop(true)),
                )
            })
            .collect();
    }

    pub(super) fn related(&self, id: &str) -> Vec<&Value> {
        let routes = self.routes.links.iter().filter(|_| self.show_routes);
        let mut seen = std::collections::HashSet::new();
        self.board
            .links
            .iter()
            .chain(routes)
            .filter_map(|link| {
                let other = if link["from"] == id {
                    link["to"].as_str()?
                } else if link["to"] == id {
                    link["from"].as_str()?
                } else {
                    return None;
                };
                if !seen.insert(other) {
                    return None;
                }
                self.board
                    .nodes
                    .iter()
                    .find(|n| n["id"] == other && self.visible(n))
            })
            .collect()
    }
    pub(super) fn manual_link(&self) -> Option<Board> {
        let mut board = self.board.clone();
        let (from, to) = (&self.selected, &self.target);
        if from == to || board.link(from, to).is_some() {
            return None;
        }
        for id in [from, to] {
            let node = board.node_mut(id)?;
            if !self.visible(node) || id.starts_with("topology-proxy:") {
                return None;
            }
            node.as_object_mut()?.remove("routeOnly");
        }
        board
            .links
            .push(json!({"from":from,"to":to,"kind":"relation","direction":"none"}));
        Some(board)
    }
}

impl Workspace {
    pub(super) fn topology_title(&self, node: &Value) -> String {
        let id = node["id"].as_str().unwrap_or_default();
        node["label"]
            .as_str()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .or_else(|| {
                self.store
                    .profiles
                    .iter()
                    .find(|p| p["id"] == id)?
                    .get("name")?
                    .as_str()
            })
            .or_else(|| self.topology.routes.names.get(id).map(String::as_str))
            .unwrap_or(tr(self.zh, "连接已不可用", "Connection unavailable"))
            .to_owned()
    }

    pub(super) fn topology_role(&mut self, id: &str, value: Value, cx: &mut Context<Self>) {
        if self.topology.selected != id || self.topology.link_draft.is_some() || self.store.locked {
            return;
        }
        let Some(profile) = self.store.profiles.iter().find(|p| p["id"] == id) else {
            return;
        };
        let sync = matches!(
            value.as_str(),
            Some(
                "server"
                    | "vm"
                    | "workstation"
                    | "router"
                    | "switch"
                    | "firewall"
                    | "database"
                    | "storage"
            )
        ) && profile["deviceRole"] != value;
        let mut board = self.topology.board.clone();
        let Some(n) = board.node_mut(id) else { return };
        n["role"] = value.clone();
        if self.save_board(board, cx)
            && sync
            && let Err(error) = self
                .store
                .save_profile(Some(id), json!({"deviceRole":value}))
        {
            self.show_error(error, cx)
        }
    }

    pub(super) fn topology_relations(&self, mut panel: Div, w: &Window, cx: &Context<Self>) -> Div {
        panel = panel.child(div().font_weight(FontWeight::SEMIBOLD).child(tr(
            self.zh,
            "关联节点",
            "Related nodes",
        )));
        let t = &self.topology;
        let related = t.related(&t.selected);
        if related.is_empty() {
            return panel.child(div().text_color(self.palette.muted).child(tr(
                self.zh,
                "暂无关联",
                "No related nodes",
            )));
        }
        for node in related {
            let id = node["id"].as_str().unwrap_or_default().to_string();
            panel = panel.child(
                self.palette
                    .panel_button(
                        SharedString::from(format!("topology-related-{id}")),
                        self.zh,
                        w,
                    )
                    .ghost()
                    .label(self.topology_title(node))
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        let t = &ws.topology;
                        if !t.related(&t.selected).iter().any(|n| n["id"] == id) {
                            return;
                        }
                        if let Some(handle) = t.focus.get(&id) {
                            handle.focus(w, cx);
                        }
                        ws.select_topology_node(id.clone(), w, cx);
                        cx.notify();
                    })),
            );
        }
        panel
    }
}

pub(super) fn role_info(role: &str, zh: bool) -> (&'static str, &'static str) {
    match role {
        "vm" => ("app-vm", tr(zh, "虚拟机", "Virtual machine")),
        "workstation" => ("app-workstation", tr(zh, "个人电脑", "Workstation")),
        "router" => ("app-connections", tr(zh, "路由器", "Router")),
        "switch" => ("app-connections", tr(zh, "交换机", "Switch")),
        "firewall" => ("app-shield", tr(zh, "防火墙", "Firewall")),
        "database" => ("app-database", tr(zh, "数据库", "Database")),
        "storage" => ("app-disk", tr(zh, "存储设备", "Storage")),
        "proxy" => ("app-cloud", tr(zh, "代理", "Proxy")),
        "custom" => ("app-grid", tr(zh, "其他设备", "Custom")),
        _ => ("app-server", tr(zh, "服务器", "Server")),
    }
}
