use super::{Board, Workspace};
use gpui_kit::Context;
use serde_json::{Value, json};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Routes {
    pub links: Vec<Value>,
    pub protocols: HashMap<String, String>,
    pub names: HashMap<String, String>,
    pub addresses: HashMap<String, String>,
    pub ids: HashSet<String>,
}
fn field<'a>(p: &'a Value, key: &str) -> &'a str {
    p[key].as_str().unwrap_or_default()
}
fn proxied(p: &Value) -> bool {
    !field(p, "proxyProfileId").is_empty() || !matches!(field(&p["proxy"], "type"), "" | "none")
}
fn chain<'a>(p: &'a Value, profiles: &HashMap<&str, &'a Value>) -> Option<Vec<&'a Value>> {
    let mut hops = Vec::new();
    let mut seen = HashSet::from([field(p, "id")]);
    let mut hop = |id: &str| {
        let node = *profiles.get(id)?;
        if field(node, "type") != "ssh"
            || !node["sshNetworkInterface"].is_null()
            || !seen.insert(field(node, "id"))
        {
            return None;
        }
        Some(node)
    };
    if p["type"] == "ssh" {
        if let Some(raw) = p.get("jumpProfileIds") {
            let ids = raw.as_array()?;
            if ids.len() > 8
                || (!ids.is_empty() && (proxied(p) || !p["sshNetworkInterface"].is_null()))
            {
                return None;
            }
            for id in ids {
                let node = hop(id.as_str()?.trim())?;
                if !hops.is_empty() && proxied(node) {
                    return None;
                }
                hops.push(node);
            }
        } else {
            let mut current = p;
            while !field(current, "jumpProfileId").is_empty() {
                if hops.len() == 8 || proxied(current) || !current["sshNetworkInterface"].is_null()
                {
                    return None;
                }
                current = hop(field(current, "jumpProfileId"))?;
                hops.push(current);
            }
            hops.reverse();
        }
    }
    hops.push(p);
    Some(hops)
}
impl Routes {
    fn build(profiles: &[Value], proxies: &[Value], masked: bool) -> Self {
        let map = profiles
            .iter()
            .map(|p| (field(p, "id"), p))
            .collect::<HashMap<_, _>>();
        let mut routes = Self::default();
        let mut unique = HashSet::new();
        let mut add = |a: &str, b: &str, kind: &str| {
            if unique.insert((a.to_owned(), b.to_owned(), kind.to_owned())) {
                routes.ids.insert(a.into());
                routes.ids.insert(b.into());
                routes
                    .links
                    .push(json!({"from":a,"to":b,"direction":"forward","kind":kind}));
            }
        };
        for target in profiles
            .iter()
            .filter(|p| !matches!(p["type"].as_str(), Some("serial" | "svn")))
        {
            let Some(path) = chain(target, &map) else {
                continue;
            };
            let first = path[0];
            let key = field(first, "proxyProfileId").trim();
            let proxy = if key.is_empty() {
                Some(&first["proxy"])
            } else {
                proxies.iter().find(|p| p["id"] == key)
            };
            if let Some(proxy) = proxy
                && matches!(field(proxy, "type"), "socks5" | "http")
                && let Some(port @ 1..=65535) = proxy["port"].as_u64()
                && !field(proxy, "host").trim().is_empty()
            {
                let host = field(proxy, "host").trim();
                let identity = if key.is_empty() {
                    json!([proxy["type"], host.to_lowercase(), port])
                } else {
                    json!([key])
                };
                let id = format!("topology-proxy:{identity}");
                let label = match field(proxy, "name") {
                    "" if masked => "••••".into(),
                    "" if host.contains(':') && !host.starts_with('[') => {
                        format!("[{host}]:{port}")
                    }
                    "" => format!("{host}:{port}"),
                    name => name.into(),
                };
                add(&id, field(first, "id"), "proxy");
                let address = if host.contains(':') && !host.starts_with('[') {
                    format!("[{host}]:{port}")
                } else {
                    format!("{host}:{port}")
                };
                routes.addresses.insert(id.clone(), address);
                routes
                    .protocols
                    .insert(id.clone(), field(proxy, "type").to_ascii_uppercase());
                routes.names.insert(id, label);
            }
            for pair in path.windows(2) {
                add(field(pair[0], "id"), field(pair[1], "id"), "jump");
            }
        }
        routes
    }
    pub fn place(&self, board: &mut Board, scale: f32) {
        for link in &self.links {
            for key in ["from", "to"] {
                let id = field(link, key);
                if board.add(id, scale) {
                    board.nodes.last_mut().unwrap()["routeOnly"] = json!(true);
                }
            }
        }
    }
}

impl Workspace {
    pub(super) fn refresh_routes(&mut self, cx: &mut Context<Self>) {
        self.topology.revision += 1;
        let revision = self.topology.revision;
        let app = self.store.app.clone();
        if cfg!(test) {
            let t = &mut self.topology;
            t.routes = Routes::build(
                &self.store.profiles,
                &[],
                self.store.preferences["maskConnectionAddresses"] == true,
            );
            t.routes.place(&mut t.board, t.scale);
            t.sync_focus(cx);
            cx.notify();
            return;
        }
        let task = self
            .store
            .runtime
            .spawn(fileterm_lib::commands::app_list_proxy_profiles(app));
        cx.spawn(async move |view, cx| {
            let result = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                if ws.store.locked
                    || ws.page != crate::Page::Topology
                    || ws.topology.revision != revision
                {
                    return;
                }
                let proxies = result.unwrap_or_else(|error| {
                    ws.show_error(error, cx);
                    vec![]
                });
                let t = &mut ws.topology;
                t.routes = Routes::build(
                    &ws.store.profiles,
                    &proxies,
                    ws.store.preferences["maskConnectionAddresses"] == true,
                );
                t.routes.place(&mut t.board, t.scale);
                t.sync_focus(cx);
                cx.notify();
            });
        })
        .detach();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn overlay_is_deduplicated_and_excludes_cycles() {
        let profiles = [
            json!({"id":"a","type":"ssh","proxyProfileId":"edge"}),
            json!({"id":"b","type":"ssh","jumpProfileId":"a"}),
            json!({"id":"c","type":"ssh","jumpProfileIds":["a","b"]}),
            json!({"id":"d","type":"ssh","jumpProfileIds":["d"]}),
            json!({"id":"repo","type":"svn","proxyProfileId":"edge"}),
        ];
        let routes = Routes::build(
            &profiles,
            &[json!({"id":"edge","type":"socks5","host":"::1","port":1080})],
            true,
        );
        assert_eq!(routes.links.len(), 3);
        assert!(!routes.ids.contains("d"));
        assert!(!routes.ids.contains("repo"));
        assert_eq!(routes.names.values().next().unwrap(), "••••");
        let mut board = Board::default();
        routes.place(&mut board, 1.);
        assert_eq!(board.nodes.len(), 4);
        assert!(board.nodes.iter().all(|n| n["routeOnly"] == true));
        assert!(board.links.is_empty());
    }
}
