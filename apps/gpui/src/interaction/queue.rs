use super::{Interaction, Workspace};
use gpui_kit::{Context, Window};

impl Workspace {
    pub(crate) fn end_interaction_flow(
        &mut self,
        flow: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remove_interactions(|i| i.request["flowId"] == flow, window, cx);
    }

    pub(super) fn remove_interactions(
        &mut self,
        remove: impl Fn(&Interaction) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let active = self.interactions.front().is_some_and(&remove);
        let previous = self.interactions.front().and_then(|i| i.previous.clone());
        self.interactions.retain(|i| !remove(i));
        if !active {
            return;
        }
        if let Some(next) = self.interactions.front_mut() {
            next.previous = previous;
            if !self.store.locked {
                next.focus(window, cx);
            }
        } else if !self.store.locked {
            if let Some(focus) = previous {
                window.focus(&focus, cx);
            } else if self.editor_window == Some(window.window_handle())
                && let Some(editor) = &self.editor
            {
                editor.focus.focus(window, cx);
            } else if self.sessions.active.is_some() {
                self.sessions.focus.focus(window, cx);
            } else {
                self.focus.focus(window, cx);
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::Focusable;
    use serde_json::json;

    #[gpui_kit::test]
    fn queued_prompts_preserve_focus_through_lock_and_expiry(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let prompt =
                    |id: &str| json!({"kind":"host-verification", "flowId":id, "requestId":id});
                ws.focus.focus(w, cx);
                ws.request_interaction(prompt("first"), w, cx);
                ws.store.has_lock_password = true;
                ws.lock(w, cx);
                ws.request_interaction(prompt("second"), w, cx);
                ws.end_interaction_flow("first", w, cx);
                assert!(ws.password.read(cx).focus_handle(cx).is_focused(w));
                assert_eq!(
                    ws.interactions.front().unwrap().previous.as_ref(),
                    Some(&ws.focus)
                );
                ws.end_interaction_flow("second", w, cx);
                ws.request_interaction(prompt("third"), w, cx);
                assert!(ws.interactions.front().unwrap().previous.is_none());
                assert!(ws.password.read(cx).focus_handle(cx).is_focused(w));
                ws.store.locked = false;
                ws.interactions.front().unwrap().focus(w, cx);
                ws.end_interaction_flow("third", w, cx);
                assert!(ws.focus.is_focused(w));
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
