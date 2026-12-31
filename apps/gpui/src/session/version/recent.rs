use super::*;
use std::{cmp::Reverse, time::SystemTime};

const KEY: &str = "fileterm:version-control:recent-paths:v1";
const LIMIT: usize = 12;

fn normalized(raw: &str) -> &str {
    let path = raw.trim();
    let drive =
        matches!(path.as_bytes(), [letter, b':', b'/' | b'\\'] if letter.is_ascii_alphabetic());
    if path == "/" || drive {
        path
    } else {
        path.trim_end_matches(['/', '\\'])
    }
}

fn sort(items: &mut Vec<Value>) {
    items.sort_by_key(|item| {
        (
            item["pinned"] != true,
            Reverse(item["lastOpenedAt"].as_u64().unwrap_or_default()),
            Reverse(item["useCount"].as_u64().unwrap_or_default()),
        )
    });
    items.truncate(LIMIT);
}

fn parse(raw: &str) -> Vec<Value> {
    let Ok(rows) = serde_json::from_str::<Vec<Value>>(raw) else {
        return Vec::new();
    };
    let mut entries: Vec<Value> = Vec::new();
    let mut by_path = std::collections::HashMap::<String, usize>::new();
    for row in rows {
        let path = normalized(string(&row["path"]));
        if path.is_empty() || !matches!(string(&row["kind"]), "git" | "svn") {
            continue;
        }
        let count = row["useCount"].as_u64().unwrap_or_default().max(1);
        let time = row["lastOpenedAt"].as_u64().unwrap_or_default();
        let index = by_path.entry(path.to_owned()).or_insert_with(|| {
            let i = entries.len();
            entries.push(json!({"path":path,"kind":row["kind"],"useCount":0,"lastOpenedAt":0}));
            i
        });
        let item = &mut entries[*index];
        if row["pinned"] == true {
            item["pinned"] = true.into();
        }
        if row.get("lastOpenedAt").is_some()
            && time >= item["lastOpenedAt"].as_u64().unwrap_or_default()
        {
            item["kind"] = row["kind"].clone();
            item["lastOpenedAt"] = time.into();
        }
        item["useCount"] = item["useCount"]
            .as_u64()
            .unwrap_or_default()
            .saturating_add(count)
            .into();
    }
    sort(&mut entries);
    entries
}

pub(super) fn load(app: &AppHandle) -> Vec<Value> {
    commands::app_get_ui_state_item(app.clone(), KEY.into())
        .ok()
        .flatten()
        .map_or_else(Vec::new, |raw| parse(&raw))
}

impl Board {
    pub(super) fn remember(&mut self, app: &AppHandle) {
        let path = normalized(&self.root);
        if self.source != Source::Local || path.is_empty() {
            return;
        }
        let mut item = self
            .recent
            .iter()
            .position(|r| r["path"] == path)
            .map(|i| self.recent.remove(i))
            .unwrap_or_else(|| json!({"path":path}));
        item["kind"] = json!(self.kind);
        item["useCount"] = item["useCount"]
            .as_u64()
            .unwrap_or_default()
            .saturating_add(1)
            .into();
        item["lastOpenedAt"] = json!(
            SystemTime::now()
                .duration_since(SystemTime::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        );
        self.recent.insert(0, item);
        self.save_recent(app);
    }

    fn save_recent(&mut self, app: &AppHandle) {
        sort(&mut self.recent);
        if let Err(e) =
            commands::app_set_ui_state_item(app.clone(), KEY.into(), json!(self.recent).to_string())
        {
            self.error = Some(e.to_string());
        }
    }
}

impl Workspace {
    // Like subscribeRecentLocalRepos, update hidden local tabs too. Never
    // publish local paths to SSH or SVN connection workspaces.
    pub(super) fn sync_recent_repos(&mut self, key: &str) {
        let Some(origin) = self
            .sessions
            .versions
            .get(key)
            .filter(|b| b.source == Source::Local)
        else {
            return;
        };
        let recent = origin.recent.clone();
        for (other, b) in &mut self.sessions.versions {
            if other != key && b.source == Source::Local {
                b.recent.clone_from(&recent);
                b.recent_open &= !b.recent.is_empty();
            }
        }
    }

    pub(super) fn change_recent_repo(
        &mut self,
        key: &str,
        path: &str,
        pin: bool,
        popup: bool,
        cx: &mut Context<Self>,
    ) {
        if !self.vc_visible(key) {
            return;
        }
        let Some(board) = self
            .sessions
            .versions
            .get_mut(key)
            .filter(|b| b.source == Source::Local)
        else {
            return;
        };
        // Another board may have changed the ordering since the menu opened.
        let Some(i) = board.recent.iter().position(|r| r["path"] == path) else {
            return;
        };
        if pin {
            board.recent[i]["pinned"] = (board.recent[i]["pinned"] != true).into();
        } else {
            board.recent.remove(i);
        }
        board.recent_open = popup && !board.recent.is_empty();
        board.save_recent(&self.store.app);
        self.sync_recent_repos(key);
        cx.notify();
    }

    pub(super) fn open_recent_repo(
        &mut self,
        key: &str,
        path: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.vc_visible(key) {
            return;
        }
        let Some(board) = self.sessions.versions.get_mut(key).filter(|b| {
            b.source == Source::Local
                && !b.foreground_busy()
                && b.recent.iter().any(|r| r["path"] == path)
        }) else {
            return;
        };
        board.recent_open = false;
        board
            .path
            .update(cx, |s, cx| s.set_value(path.to_owned(), w, cx));
        self.run_version(key, json!({"action":"locate"}), false, w, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::{LIMIT, normalized, parse};
    use serde_json::json;

    #[test]
    fn recent_paths_normalize_merge_sort_and_prefer_pinned_entries() {
        assert_eq!(normalized(" / "), "/");
        assert_eq!(normalized("C:\\"), "C:\\");
        assert_eq!(normalized("C:\\work\\"), "C:\\work");
        assert!(parse("not json").is_empty());
        let mut entries = vec![
            json!({"path":" /demo/ ","kind":"git","useCount":2,"lastOpenedAt":1}),
            json!({"path":"/demo","kind":"svn","pinned":true,"lastOpenedAt":2}),
            json!({"path":"/not-supported","kind":"hg"}),
            json!({"path":"", "kind":"git"}),
        ];
        entries.extend(
            (0..20).map(|n| json!({"path":format!("/another/{n}"),"kind":"git","lastOpenedAt":n})),
        );
        let recent = parse(&json!(entries).to_string());
        assert_eq!(recent.len(), LIMIT);
        assert_eq!(
            recent[0],
            json!({"path":"/demo","kind":"svn","pinned":true,"lastOpenedAt":2,"useCount":3})
        );
        assert_eq!(recent[1]["path"], "/another/19");
    }
}
