use super::Editor;
use fileterm_lib::services::connections::normalize_svn_profile;
use serde_json::{Value, json};

fn identity(form: &Value) -> Option<(Value, &str)> {
    let mut endpoint = json!({"type": "svn", "remotePath": form["remotePath"]});
    normalize_svn_profile(endpoint.as_object_mut()?).ok()?;
    Some((
        endpoint["remotePath"].take(),
        form["username"].as_str().unwrap_or_default().trim(),
    ))
}

impl Editor {
    pub(super) fn edit_svn_identity(&mut self, key: &str, value: Value) {
        let entered = self.form["password"]
            .as_str()
            .is_some_and(|s| !s.is_empty());
        if !entered {
            self.form[key] = value;
            return;
        }
        let previous = identity(&self.form).map(|(url, user)| (url, user.to_owned()));
        self.form[key] = value;
        if !previous.is_some_and(|(url, user)| identity(&self.form) == Some((url, user.as_str()))) {
            self.form["password"] = "".into();
            // Reset just the masked input. The user is still typing in the URL or username.
            self.svn_password_revision = self.svn_password_revision.wrapping_add(1);
        }
    }

    pub(super) fn svn_credentials_changed(&self, profiles: &[Value]) -> bool {
        if self.form["type"] != "svn" || self.form["hasSavedPassword"] != true {
            return false;
        }
        let Some(source) = self
            .editing_id()
            .or_else(|| self.form["copyPasswordFromProfileId"].as_str())
        else {
            return false;
        };
        profiles.iter().any(|p| {
            p["id"] == source
                && p["type"] == "svn"
                && p["hasSavedPassword"] == true
                && identity(&self.form)
                    .is_none_or(|(url, user)| p["remotePath"] != url || p["username"] != user)
        })
    }
}

#[cfg(all(test, target_os = "macos"))]
impl crate::Workspace {
    pub(crate) fn preview_svn_editor(
        &mut self,
        edit: bool,
        w: &mut gpui_kit::Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        if self.editor.is_none() {
            self.create_svn(w, cx);
        }
        let e = self.editor.as_mut().unwrap();
        let mut form = super::draft::new_form("svn", &e.defaults);
        form["name"] = "文档仓库".into();
        form["remotePath"] = "https://svn.example.com/docs".into();
        form["localPath"] = "/work/docs".into();
        form["username"] = "demo".into();
        e.editing = edit.then(|| ("preview-svn".into(), "svn".into()));
        if edit {
            form["id"] = "preview-svn".into();
            form["hasSavedPassword"] = true.into();
            self.store.profiles.push(form.clone());
        }
        e.form = form;
        e.revision = fileterm_lib::storage::new_id("draft");
        if edit {
            e.change("remotePath", "https://svn.example.com/manual".into());
        }
        cx.notify();
    }
}
