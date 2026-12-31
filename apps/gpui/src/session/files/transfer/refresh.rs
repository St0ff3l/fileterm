use super::{LOCAL, Value, Workspace};
use gpui_kit::Context;

fn affected(task: &Value, id: &str, profile: &Value, path: &str) -> bool {
    if task["status"] != "done" || path.is_empty() {
        return false;
    }
    let local = id == LOCAL;
    if local != (task["direction"] == "download") {
        return false;
    }
    if !local
        && task["tabId"] != id
        && !(profile.as_str().is_some_and(|s| !s.is_empty()) && task["profileId"] == *profile)
    {
        return false;
    }
    let Some(dest) = task["destinationPath"].as_str().filter(|s| !s.is_empty()) else {
        return true;
    };
    let normalize = |s: &str| {
        let s = if local && cfg!(windows) {
            s.replace('\\', "/").to_lowercase()
        } else {
            s.to_owned()
        };
        s.trim_end_matches('/').to_owned()
    };
    let dest = normalize(dest);
    let current = normalize(path);
    dest.rsplit_once('/')
        .is_some_and(|(parent, _)| parent == current)
        || (task["targetType"] == "folder"
            && (current == dest || current.starts_with(&format!("{dest}/"))))
}

impl Workspace {
    pub(crate) fn refresh_transfer_destination(&self, task: &Value, cx: &mut Context<Self>) {
        if self.store.locked || task["status"] != "done" {
            return;
        }
        let Some(board) = &self.sessions.transfer else {
            return;
        };
        board.update(cx, |board, cx| {
            for end in &mut board.ends {
                let profile = &self.sessions.snapshot["sessions"][&end.id]["profileId"];
                let path = if end.files.loading {
                    &end.requested_path
                } else {
                    &end.files.path
                };
                if !end.detached
                    && super::connected(self, &end.id)
                    && end.revision == super::revision(self, &end.id)
                    && end.error.is_none()
                    && affected(task, &end.id, profile, path)
                {
                    end.refresh_pending = true;
                    cx.notify();
                }
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    #[test]
    fn refresh_only_the_matching_destination() {
        let task = json!({"status":"done","direction":"upload","tabId":"one","profileId":"a","targetType":"folder","destinationPath":"/srv/config"});
        for path in ["/srv", "/srv/config", "/srv/config/nginx"] {
            assert!(super::affected(&task, "two", &json!("a"), path));
        }
        for path in ["/", "/srv/config-old", "/srv2"] {
            assert!(!super::affected(&task, "one", &json!("a"), path));
        }
        assert!(!super::affected(&task, "local", &json!("a"), "/srv"));
        assert!(!super::affected(&task, "two", &json!("b"), "/srv"));
    }
}
