use super::Workspace;
use crate::tr;
use gpui_kit::Context;
use serde_json::Value;

fn eligible(tab: &Value, session: &Value, displayed: Option<&str>) -> bool {
    tab["status"] == "error"
        && tab["id"]
            .as_str()
            .is_some_and(|id| !id.is_empty() && Some(id) != displayed)
        && tab["isBackground"] != true
        && tab["source"].is_null()
        && tab["paneRoot"].is_null()
        && tab["paneRootTabId"].is_null()
        && session["connected"] == false
        && session["reconnectMode"] != "auto"
}

fn detail(session: &Value, zh: bool) -> String {
    let line = session["terminalTranscript"]
        .as_str()
        .unwrap_or_default()
        .lines()
        .rev()
        .map(str::trim)
        .find(|line| !line.is_empty())
        .unwrap_or_default();
    let detail = line
        .strip_prefix("连接失败：")
        .or_else(|| line.strip_prefix("连接失败:"))
        .unwrap_or(line)
        .trim();
    if detail.is_empty() {
        tr(zh, "已断开", "Disconnected").to_owned()
    } else {
        detail.to_owned()
    }
}

impl Workspace {
    pub(crate) fn close_hidden_failure(&mut self, cx: &mut Context<Self>) {
        if !self.server_mode() || self.store.locked || self.sessions.pending_opens != 0 {
            return;
        }
        let s = &mut self.sessions;
        s.failed_close.retain(|id, _| {
            s.tabs
                .iter()
                .any(|t| t["id"] == *id && t["status"] == "error")
        });
        let Some((id, revision, tab, session)) = s.tabs.iter().find_map(|tab| {
            if tab["status"] != "error" {
                return None;
            }
            let id = tab["id"].as_str()?;
            let session = &s.snapshot["sessions"][id];
            let revision = session["aiSessionRevision"].as_str()?.parse::<u64>().ok()?;
            (eligible(tab, session, s.active.as_deref())
                && s.failed_close.get(id) != Some(&revision))
            .then_some((id.to_owned(), revision, tab, session))
        }) else {
            return;
        };
        let title = tab["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(tr(self.zh, "新建标签", "New Tab"));
        let reason = detail(session, self.zh);
        let message = if self.zh {
            format!("“{title}”连接失败，已自动关闭标签页：{reason}")
        } else {
            format!("Connection failed for “{title}”; the tab was closed: {reason}")
        };
        s.failed_close.insert(id.clone(), revision);
        let job = self
            .store
            .runtime
            .spawn(fileterm_lib::commands::app_close_failed_tab(
                self.store.app.clone(),
                id,
                revision,
            ));
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| match result {
                Ok(Some(snapshot)) => {
                    ws.sessions.apply(snapshot, cx);
                    ws.show_error(message, cx);
                }
                Ok(None) => {}
                Err(e) => ws.show_error(e, cx),
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn ignores_live_external_split_and_auto_reconnecting_tabs() {
        let tab = json!({"id":"a","status":"error"});
        let session =
            json!({"connected":false,"terminalTranscript":"old\r\n连接失败： timeout\r\n "});
        assert!(eligible(&tab, &session, None));
        assert_eq!(detail(&session, true), "timeout");
        assert!(!eligible(&tab, &session, Some("a")));
        for (key, value) in [
            ("source", json!("cli")),
            ("isBackground", json!(true)),
            ("paneRoot", json!({})),
            ("paneRootTabId", json!("root")),
            ("status", json!("connecting")),
        ] {
            let mut changed = tab.clone();
            changed[key] = value;
            assert!(!eligible(&changed, &session, None));
        }
        assert!(!eligible(&tab, &json!({"connected":true}), None));
        assert!(!eligible(
            &tab,
            &json!({"connected":false,"reconnectMode":"auto"}),
            None
        ));
        assert!(!eligible(&tab, &Value::Null, None));
    }

    #[test]
    fn backend_claim_checks_revision_and_reconnect_before_cleanup() {
        use fileterm_lib::{
            commands::app_close_failed_tab,
            services::{WorkspaceState, WorkspaceTabStatus, workspace::ConnectionCapabilities},
        };
        let (store, root) = crate::visual::fixture();
        store.runtime.block_on(async{
            let state=store.app.state::<WorkspaceState>();
            state.tabs.write().await.push(serde_json::from_value(json!({
                "id":"a","profileId":"profile","sessionType":"ssh","title":"Demo","layout":"terminal-file","status":"error"
            })).unwrap());
            let session=serde_json::from_value(json!({
                "profileId":"profile","aiSessionRevision":"0","accessHost":"demo","summary":"",
                "terminalTranscript":"","remotePath":"/","followShellCwd":false,"remoteFilesLoading":false,
                "remoteFiles":[],"fileAccessMode":"user","hasReusableSudoAuth":false,"connected":false,
                "capabilities":ConnectionCapabilities::for_session_type("ssh")
            })).unwrap();
            state.sessions.write().await.insert("a".into(),session);
            state.touch_ai_session_revision("a").await;
            state.touch_ai_session_revision("a").await;
            let close=|revision|app_close_failed_tab(store.app.clone(),"a".into(),revision);
            assert!(close(1).await.unwrap().is_none());
            state.tabs.write().await[0].status=WorkspaceTabStatus::Connecting;
            assert!(close(2).await.unwrap().is_none());
            state.tabs.write().await[0].status=WorkspaceTabStatus::Error;
            assert!(close(2).await.unwrap().is_some());
            assert!(state.tabs.read().await.is_empty());
            assert!(state.sessions.read().await.is_empty());
            assert!(close(2).await.unwrap().is_none());
        });
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }
}
