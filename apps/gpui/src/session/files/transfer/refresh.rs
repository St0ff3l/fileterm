use super::super::Panel;
use super::{LOCAL, Value, Workspace};
use gpui_kit::{Context, Entity, EventEmitter, Window};

struct DownloadCompleted(String);
impl EventEmitter<DownloadCompleted> for Workspace {}

// Only compare normalized paths. Always list the original, case-preserving path.
fn local_key(path: &str) -> String {
    path.trim_end_matches(['/', '\\'])
        .replace('\\', "/")
        .to_lowercase()
}

fn local_parent(dest: &str) -> &str {
    if let [b'a'..=b'z', b':'] = dest.as_bytes() {
        return fileterm_lib::sessions::local_files::WINDOWS_DRIVES_PATH;
    }
    dest.rsplit_once('/').map_or(".", |(parent, _)| parent)
}

impl Panel {
    pub(in crate::session::files) fn watch_downloads(
        ws: &Entity<Workspace>,
        cx: &mut Context<Self>,
    ) {
        cx.subscribe(ws, |panel, ws, event: &DownloadCompleted, cx| {
            if panel.current(ws.read(cx))
                && !panel.local.path.is_empty()
                && local_key(&panel.local.path) == event.0
            {
                panel.download_refresh = Some(panel.local.path.clone());
                cx.notify();
            }
        })
        .detach();
    }

    pub(in crate::session::files) fn refresh_after_download(
        &mut self,
        ws: &Workspace,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A burst of downloads during a listing needs one more read, provided the
        // user is still looking at that directory. A passive refresh cannot prompt.
        if !self.busy
            && !self.local.loading
            && let Some(path) = self.download_refresh.take()
            && self.local.path == path
            && self.current(ws)
        {
            self.load_local_directory(path, ws.store.runtime.handle().clone(), false, w, cx);
        }
    }
}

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
    let within = |current: &str, dest: &str| {
        task["targetType"] == "folder"
            && (current == dest || current.starts_with(&format!("{dest}/")))
    };
    if local {
        let (dest, current) = (local_key(dest), local_key(path));
        return local_parent(&dest) == current || within(&current, &dest);
    }
    let dest = dest.trim_end_matches('/');
    let current = path.trim_end_matches('/');
    let parent = dest.rsplit_once('/').map_or("", |(parent, _)| parent);
    parent == current || (!dest.is_empty() && within(current, dest))
}

impl Workspace {
    pub(crate) fn refresh_transfer_destination(&self, task: &Value, cx: &mut Context<Self>) {
        if self.store.locked || task["status"] != "done" {
            return;
        }
        if task["direction"] == "download"
            && let Some(dest) = task["destinationPath"].as_str().filter(|s| !s.is_empty())
        {
            cx.emit(DownloadCompleted(local_parent(&local_key(dest)).to_owned()));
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
    fn local_destinations_match_across_drives_shares_and_case() {
        let download = |destination: &str, path: &str| {
            let task = json!({"status":"done","direction":"download","destinationPath":destination,"targetType":"folder"});
            super::affected(&task, "local", &serde_json::Value::Null, path)
        };
        assert!(download("C:/Reports", "c:\\"));
        assert!(download("C:/Reports/", "c:\\reports\\sub"));
        assert!(!download("C:/Reports", "c:/reports-other"));
        assert!(download(r"\\host\Docs\Files", "//HOST/docs"));
        assert!(download("/Downloads/report", "/downloads/"));
        assert!(download("/Downloads", "/"));
        assert!(download("relative", "."));
    }

    #[gpui_kit::test]
    fn completed_download_queues_only_the_visible_local_directory(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        let panel = cx.update(|w, cx| {
            let panel = crate::session::files::tests::fixture_panel(&ws, w, cx);
            panel.update(cx, |p, _| {
                p.local.path = "/Downloads".into();
                p.local.loading = true;
            });
            panel
        });
        let send = |cx: &mut gpui_kit::VisualTestContext, status: &str, dest: &str| {
            cx.update(|_, cx| {
                ws.update(cx, |ws, cx| {
                    ws.update_transfer(
                        json!({"id":"event","status":status,"direction":"download","destinationPath":dest}),
                        cx,
                    );
                });
            });
            cx.run_until_parked();
        };
        send(cx, "running", "/Downloads/report");
        send(cx, "done", "/Downloads/sub/report");
        send(cx, "done", "");
        cx.update(|_, cx| assert!(panel.read(cx).download_refresh.is_none()));
        send(cx, "done", "/downloads/report");
        send(cx, "done", "/downloads/other");
        cx.update(|w, cx| {
            ws.update(cx, |ws, cx| {
                panel.update(cx, |p, cx| {
                    p.refresh_after_download(ws, w, cx);
                    assert_eq!(p.download_refresh.as_deref(), Some("/Downloads"));
                    p.local.loading = false;
                    p.local.path = "/elsewhere".into();
                    p.refresh_after_download(ws, w, cx);
                    assert!(p.download_refresh.is_none());
                    assert_eq!(p.local.path, "/elsewhere");
                })
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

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
