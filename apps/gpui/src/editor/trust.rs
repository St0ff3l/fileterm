use super::{Editor, Workspace, draft};
use crate::{
    store::{Store, normalize_host},
    tr,
};
use fileterm_lib::{services::WorkspaceState, storage};
use gpui_kit::Context;
use serde_json::Value;

const SSH_KEY: &str = "trustedHostFingerprint";

fn address(profile: &Value) -> Option<&str> {
    normalize_host(profile["host"].as_str()?)
        .ok()
        .filter(|s| !s.is_empty())
}

pub(crate) fn same_endpoint(a: &Value, b: &Value) -> bool {
    let host = address(a);
    let port = draft::effective_port(a);
    a["type"] == b["type"]
        && host.is_some()
        && host == address(b)
        && port.is_some()
        && port == draft::effective_port(b)
        && (a["type"] == "rdp"
            || (a["jumpProfileId"] == b["jumpProfileId"]
                && draft::same_hops(a, &b["jumpProfileIds"])))
}

pub(super) fn rdp_pin(profile: &Value) -> Option<&str> {
    profile["rdpFingerprint"]
        .as_str()
        .filter(|pin| !pin.trim().is_empty())
}

impl Editor {
    pub(super) fn check_rdp_pin(&self, store: &mut Store, zh: bool) -> Result<(), String> {
        let Some(id) = self.editing_id().filter(|_| self.form["type"] == "rdp") else {
            return Ok(());
        };
        // RDP writes the entire certificate field at save time. A session can
        // have pinned another certificate since the editor was opened.
        store.reload()?;
        if !store.profiles.iter().any(|p| {
            p["id"] == id && p["type"] == "rdp" && rdp_pin(p) == self.saved_rdp_pin.as_deref()
        }) {
            return Err(tr(zh, "连接或证书指纹已更改，请重新打开连接配置。", "The connection or certificate fingerprint has changed. Reopen the connection settings.").into());
        }
        Ok(())
    }

    pub(super) fn pin<'a>(&'a self, profiles: &'a [Value]) -> Option<&'a str> {
        let key = match self.form["type"].as_str()? {
            "rdp" => "rdpFingerprint",
            "ssh" | "sftp" => SSH_KEY,
            _ => return None,
        };
        let value = match self.form.get(key) {
            Some(value) => value,
            None => {
                let id = self.editing_id()?;
                profiles
                    .iter()
                    .find(|p| p["id"] == id && same_endpoint(p, &self.form))?
                    .get(key)?
            }
        };
        value.as_str().filter(|s| !s.trim().is_empty())
    }

    fn forget_pin(&mut self) {
        // SSH and SSH Config can point to the same saved record. Do not
        // restore a forgotten key when returning to the other draft.
        for draft in self.drafts.values_mut() {
            if same_endpoint(draft, &self.form) && draft[SSH_KEY] == self.form[SSH_KEY] {
                draft.as_object_mut().unwrap().remove(SSH_KEY);
            }
        }
        if self.form["type"] == "sftp" {
            self.form[SSH_KEY] = "".into();
        } else {
            self.form.as_object_mut().unwrap().remove(SSH_KEY);
        }
        self.feedback = None;
        self.revision = storage::new_id("draft");
    }
}

impl Workspace {
    pub(super) fn clear_editor_pin(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if self.store.locked
            || editor.busy()
            || editor.routing.busy()
            || editor.key_import.is_some()
        {
            return;
        }
        let Some(id) = editor.editing_id().map(str::to_owned) else {
            return;
        };
        let Some(pin) = editor.pin(&self.store.profiles).map(str::to_owned) else {
            return;
        };
        let Some(profile) = self
            .store
            .profiles
            .iter()
            .find(|p| p["id"] == id && p["type"] == editor.form["type"])
        else {
            return;
        };
        // The Tauri handler only persists a clear for SSH. Its SFTP form
        // sends the redacted empty string on the next save, never null.
        if profile["type"] == "sftp"
            || (profile["type"] == "ssh" && !same_endpoint(profile, &editor.form))
        {
            editor.forget_pin();
            cx.notify();
            return;
        }
        if profile["type"] != "ssh" {
            return;
        }
        let expected = profile.clone();
        let app = self.store.app.clone();
        let lock = app.state::<WorkspaceState>().library_mutation.clone();
        let focus = editor.focus.clone();
        let revision = editor.revision.clone();
        editor.feedback = None;
        editor.pin_clearing = true;
        cx.notify();
        cx.spawn(async move |view, cx| {
            // The queue can outlive a lock-screen transition. Never start a
            // write until this form and this particular decision still match.
            let guard = lock.lock_owned().await;
            let live = |ws: &Self| {
                !ws.store.locked
                    && ws.editor.as_ref().is_some_and(|e| {
                        e.focus == focus
                            && e.pin_clearing
                            && e.revision == revision
                            && e.editing_id() == Some(id.as_str())
                            && e.pin(&ws.store.profiles) == Some(pin.as_str())
                            && same_endpoint(&e.form, &expected)
                    })
            };
            let cleared = if view.read_with(cx, |ws, _| live(ws)).unwrap_or(false) {
                let source = expected.clone();
                let fingerprint = pin.clone();
                cx.background_executor()
                    .spawn(async move {
                        let _guard = guard;
                        crate::store::clear_ssh_pin(&app, &source, &fingerprint).is_ok()
                    })
                    .await
            } else {
                drop(guard);
                false
            };
            let _ = view.update(cx, |ws, cx| {
                let current = live(ws);
                let Some(e) = ws.editor.as_mut().filter(|e| e.focus == focus && e.pin_clearing)
                else {
                    return;
                };
                e.pin_clearing = false;
                cx.notify();
                if !current {
                    return;
                }
                if cleared
                    && let Some(p) = ws.store.profiles.iter_mut().find(|p| {
                        p["id"] == id
                            && same_endpoint(p, &expected)
                            && p[SSH_KEY] == expected[SSH_KEY]
                    })
                {
                    p[SSH_KEY] = "".into();
                    e.forget_pin();
                } else {
                    // The cache may still hold the old key if another session
                    // won the race. A retry must show the current identity.
                    let _ = ws.store.reload();
                    e.feedback = Some(Err(tr(
                        ws.zh,
                        "无法清除主机指纹，请重新打开连接配置后重试。",
                        "Could not clear the host fingerprint. Reopen the connection settings and try again.",
                    ).into()));
                }
            });
        }).detach();
    }
}

#[cfg(test)]
mod tests;
