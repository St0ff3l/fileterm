use super::{Chat, Workspace, api, icon, tr};
use crate::Palette;
use crate::ui::unit;
use fileterm_lib::services::ai::{
    AiContextMode, AiContextPreview, CreateAiContextPreviewInput, SetAiContextAttachInput,
};
use gpui_kit::{
    component::{Disableable, button::ButtonVariants},
    prelude::*,
    *,
};

#[derive(PartialEq)]
pub(super) struct Target {
    tab: String,
    root: String,
    revision: String,
}
impl Target {
    pub(super) fn current(ws: &Workspace) -> Option<Self> {
        let s = &ws.sessions;
        if !s.copilot_open || !ws.can_navigate() {
            return None;
        }
        let tab = s.pane_id()?;
        let root = s.active.as_ref()?;
        let session = &s.snapshot["sessions"][tab];
        if s.pending_panes.contains_key(root)
            || session["connected"] != true
            || !s.session_tabs().any(|t| {
                t["id"] == tab && matches!(t["sessionType"].as_str(), Some("ssh" | "local"))
            })
        {
            return None;
        }
        Some(Self {
            tab: tab.into(),
            root: root.clone(),
            revision: session["aiSessionRevision"].as_str()?.into(),
        })
    }
    fn matches(&self, preview: &AiContextPreview) -> bool {
        let t = &preview.target;
        t.connected
            && t.tab_id == self.tab
            && t.root_tab_id == self.root
            && t.session_revision == self.revision
            && preview.mode == AiContextMode::Level2
    }
}

impl Chat {
    pub(super) fn prepare_context(
        &mut self,
        retry: bool,
        message: String,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        let unavailable = tr(
            self.zh,
            "当前终端不可用，未发送消息",
            "The current terminal is unavailable. Message not sent.",
        );
        let Some(target) = self
            .owner
            .upgrade()
            .and_then(|ws| Target::current(ws.read(cx)))
        else {
            self.error = Some(unavailable.into());
            cx.notify();
            return;
        };
        let Some(provider) = &self.provider else {
            return;
        };
        let provider_id = provider.id.clone();
        let input = CreateAiContextPreviewInput {
            tab_id: target.tab.clone(),
            root_tab_id: Some(target.root.clone()),
            provider_id: provider_id.clone(),
            mode: AiContextMode::Level2,
        };
        let job = self.runtime.spawn(api::app_create_ai_context_preview(
            self.app.clone(),
            "main".into(),
            input,
        ));
        self.pending = Some(message);
        self.stopping = false;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |chat, w, cx| {
                let Some(message) = chat.pending.take() else {
                    return;
                };
                cx.notify();
                if chat.stopping {
                    return;
                }
                let current = chat
                    .owner
                    .upgrade()
                    .and_then(|ws| Target::current(ws.read(cx)));
                match result {
                    Ok(preview)
                        if chat.attach
                            && current.as_ref() == Some(&target)
                            && target.matches(&preview)
                            && chat.provider.as_ref().is_some_and(|p| p.id == provider_id) =>
                    {
                        chat.start_request(retry, message, Some(preview.snapshot_id), w, cx);
                    }
                    Ok(_) => chat.error = Some(unavailable.into()),
                    Err(e) => chat.error = Some(e),
                }
            });
        })
        .detach();
    }

    pub(super) fn context_switch(&self, p: Palette, available: bool, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let active = self.attach;
        let label = tr(zh, "参考终端", "Reference terminal");
        let state = if active {
            tr(zh, "已开启", "On")
        } else {
            tr(zh, "未开启", "Off")
        };
        let hint = if !active {
            tr(
                zh,
                "对话模式 · 不读取终端输出",
                "Chat only · terminal output is not read",
            )
        } else if available {
            tr(
                zh,
                "开启后每条消息都会附加最新终端上下文",
                "When on, each message attaches the latest terminal context",
            )
        } else {
            tr(
                zh,
                "切换到已连接的终端后才会附加上下文",
                "Switch to a connected terminal to attach context",
            )
        };
        let button = p
            .action_button("chat-reference")
            .ghost()
            .h(unit(26.))
            .px(unit(8.))
            .gap(unit(5.))
            .disabled(self.pending.is_some() || (!available && !active))
            .aria_selected(active)
            .accessibility_label(label)
            .when(active, |b| b.bg(p.active))
            .child(icon(
                if active {
                    "material-visibility"
                } else {
                    "material-visibility_off"
                },
                14.,
                p.muted,
            ))
            .child(label)
            .child(state)
            .on_click(cx.listener(|chat, _, _, cx| {
                if chat.pending.is_some() {
                    return;
                }
                match api::app_set_ai_context_attach(
                    "main".into(),
                    SetAiContextAttachInput {
                        attach_terminal_context: !chat.attach,
                    },
                ) {
                    Ok(s) => chat.attach = s.attach_terminal_context,
                    Err(e) => chat.error = Some(e.to_string()),
                }
                cx.notify();
            }));
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(unit(8.))
            .child(button)
            .child(
                div()
                    .text_size(crate::ui::text(11.))
                    .text_color(p.muted)
                    .whitespace_normal()
                    .child(hint),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{AiContextPreview, Target};
    #[test]
    fn preview_must_match_live_pane_and_revision() {
        let target = Target {
            root: "r".into(),
            tab: "t".into(),
            revision: "4".into(),
        };
        let mut preview:AiContextPreview=serde_json::from_value(serde_json::json!({
            "snapshotId":"example","expiresAt":"","mode":"L2",
            "target":{"tabId":"t","rootTabId":"r","sessionType":"ssh","sessionRevision":"4","displayHost":"demo","connected":true},
            "redactions":[],"truncated":false,"preview":""
        })).unwrap();
        assert!(target.matches(&preview));
        preview.target.session_revision = "5".into();
        assert!(!target.matches(&preview));
        preview.target.session_revision = "4".into();
        preview.target.tab_id = "other".into();
        assert!(!target.matches(&preview));
    }
}
