//! SSH login owns a separate picker and import draft for each pending request.
use super::{Interaction, MenuItems, SelectEvent, SelectState, Workspace, commands, text, tr};
use crate::editor::key_import::{KeyField, KeyImport, key_options, library};
use gpui_kit::{App, Context, Div, Window, div, prelude::*};
use serde_json::Value;

impl Interaction {
    pub(crate) fn login_import(&mut self) -> &mut Option<KeyImport> {
        &mut self.key_import
    }

    pub(crate) fn cancel_login_import(&mut self, w: &mut Window, cx: &mut App) {
        KeyImport::cancel(&mut self.key_import, &mut self.key_notice, w, cx);
    }

    fn set_key_picker(
        &mut self,
        selected: Option<&str>,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let choices = key_options(&self.key_metadata, zh);
        let selected = selected.or_else(|| {
            self.keys
                .as_ref()?
                .read(cx)
                .selected_value()
                .map(String::as_str)
        });
        let index = selected
            .and_then(|id| choices.iter().position(|c| c.0 == id))
            .unwrap_or_default();
        let items = MenuItems::from(choices);
        let key = cx.new(|cx| SelectState::new(items, Some(MenuItems::index(index)), w, cx));
        cx.subscribe_in(&key, w, |ws, key, _: &SelectEvent<MenuItems>, w, cx| {
            if let Some(item) = ws
                .interactions
                .iter_mut()
                .find(|i| i.owner == w.window_handle())
                && !ws.store.locked
                && !item.busy
                && item.keys.as_ref() == Some(key)
                && item.key_import.is_none()
            {
                item.key_notice = None;
                cx.notify();
            }
        })
        .detach();
        self.keys = Some(key);
    }

    pub(crate) fn finish_login_import(
        &mut self,
        id: &str,
        result: Result<Option<Value>, String>,
        zh: bool,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        if let Some(key) = KeyImport::finish(
            &mut self.key_import,
            &mut self.key_metadata,
            &mut self.key_notice,
            id,
            result,
            zh,
        ) {
            self.set_key_picker(Some(&key), zh, w, cx);
        }
    }
}

impl Workspace {
    pub(super) fn load_keys(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(item) = self
            .interactions
            .iter_mut()
            .find(|i| i.owner == w.window_handle())
        else {
            return;
        };
        if self.store.locked || item.busy || item.key_import.is_some() {
            return;
        }
        item.key_notice = None;
        if !item.wants_key(cx) {
            return;
        }
        item.set_key_picker(None, self.zh, w, cx);
        if cfg!(test) {
            return;
        }
        // Changing method, importing, receiving a list event, or advancing the
        // queue replaces this picker. A stale load must not replace the new one.
        let original = item.keys.clone();
        let app = self.store.app.clone();
        let job = self
            .store
            .runtime
            .spawn_blocking(move || commands::app_list_ssh_keys(app));
        cx.spawn_in(w, async move |ws, cx| {
            let loaded = match job.await {
                Ok(result) => library(result),
                Err(error) => (vec![], Some(Err(error.to_string()))),
            };
            let _ = ws.update_in(cx, |ws, w, cx| {
                if let Some(i) = ws
                    .interactions
                    .iter_mut()
                    .find(|i| i.owner == w.window_handle())
                    && !ws.store.locked
                    && i.keys == original
                    && i.wants_key(cx)
                    && !i.busy
                {
                    (i.key_metadata, i.key_notice) = loaded;
                    i.set_key_picker(None, ws.zh, w, cx);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(crate) fn login_library_changed(&mut self, keys: Vec<Value>, cx: &mut Context<Self>) {
        for item in self.interactions.iter_mut().filter(|i| i.keys.is_some()) {
            item.key_metadata = keys.clone();
            if matches!(item.key_notice, Some(Err(_))) {
                item.key_notice = None;
            }
            let owner = item.owner;
            let request = item.request["requestId"].clone();
            let view = cx.weak_entity();
            // The event can arrive from a different window. Rebuild with the latest
            // selection and list, never a snapshot taken before an import completed.
            cx.defer(move |cx| {
                let _ = owner.update(cx, |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if let Some(i) = ws
                            .interactions
                            .iter_mut()
                            .find(|i| i.owner == w.window_handle())
                            && !ws.store.locked
                            && i.request["requestId"] == request
                        {
                            i.set_key_picker(None, ws.zh, w, cx);
                            cx.notify();
                        }
                    });
                });
            });
        }
    }

    pub(crate) fn begin_login_import(&mut self, id: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(i) = self
            .interactions
            .iter_mut()
            .find(|i| i.owner == w.window_handle())
        else {
            return;
        };
        if self.store.locked
            || i.busy
            || !i.wants_key(cx)
            || i.request["requestId"] != id
            || i.key_import.is_some()
        {
            return;
        }
        i.key_notice = None;
        i.key_import = Some(KeyImport::new(None, w, cx, self.zh));
        cx.notify();
    }

    pub(super) fn key_field(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(i) = self.active_prompt(w.window_handle()) else {
            return div();
        };
        let selector = div().w_full().children(i.keys.as_ref().map(|key| {
            crate::ui::select::form_field(
                key,
                self.palette,
                tr(self.zh, "私钥", "Private key"),
                tr(self.zh, "请选择已导入的密钥", "Choose an imported key"),
                i.busy || i.key_import.is_some(),
            )
        }));
        KeyField {
            login: Some(text(&i.request, "requestId")),
            legacy: None,
            dialog: i.key_import.as_ref(),
            notice: i.key_notice.as_ref(),
            disabled: i.busy,
        }
        .render(selector, self.palette, self.zh, cx)
    }
}

#[cfg(test)]
#[gpui_kit::test]
fn escape_retires_only_the_nested_login_import(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.request_interaction(
                serde_json::json!({
                    "requestId":"nested-login", "kind":"credentials", "username":"deploy"
                }),
                w,
                cx,
            )
        });
        w.render_frame(cx);
        w.click("dropdown-chevron", cx);
        w.render_frame(cx);
        w.render_frame(cx);
        w.click(("dropdown-option", 1usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("editor-key-new", cx);
        w.render_frame(cx);
        w.find("editor-key-dialog");
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("editor-key-dialog").is_none());
        w.find("interaction-card");
        let item = view.read(cx).interactions.front().unwrap();
        assert!(item.wants_key(cx) && !item.busy && item.key_import.is_none());
        assert_eq!(item.fields[0].1.read(cx).value().as_str(), "deploy");
    });
    std::fs::remove_dir_all(root).unwrap();
}
