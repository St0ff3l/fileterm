use super::request::Phase;
use super::{Chat, Workspace, api, icon, tr};
use crate::Palette;
use crate::ui::PanelButton as _;
use crate::ui::unit;
use fileterm_lib::services::ai::{AiContextMode, AiContextPreview, CreateAiContextPreviewInput};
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
    kind: String,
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
        if s.pending_panes.contains_key(root) || session["connected"] != true {
            return None;
        }
        let kind = s.session_tabs().find(|t| t["id"] == tab)?["sessionType"].as_str()?;
        if !matches!(kind, "ssh" | "local") {
            return None;
        }
        Some(Self {
            tab: tab.into(),
            root: root.clone(),
            revision: session["aiSessionRevision"]
                .as_str()
                .filter(|s| !s.is_empty())?
                .into(),
            kind: kind.into(),
        })
    }
    fn matches(&self, preview: &AiContextPreview) -> bool {
        let t = &preview.target;
        t.connected
            && t.tab_id == self.tab
            && t.root_tab_id == self.root
            && t.session_revision == self.revision
            && t.session_type == self.kind
            && preview.mode == AiContextMode::Level2
    }
}

fn now_millis() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis()
}

impl Chat {
    pub(super) fn target(&self, cx: &Context<Self>) -> Option<Target> {
        Target::current(self.owner.upgrade()?.read(cx))
    }

    pub(super) fn prepare_context(&mut self, ticket: u64, w: &Window, cx: &mut Context<Self>) {
        let Some(turn) = &self.pending else { return };
        let Some(target) = &turn.target else { return };
        let input = CreateAiContextPreviewInput {
            tab_id: target.tab.clone(),
            root_tab_id: Some(target.root.clone()),
            provider_id: turn.provider.clone(),
            mode: AiContextMode::Level2,
        };
        if cfg!(test) {
            return;
        }
        let job = self.runtime.spawn(api::app_create_ai_context_preview(
            self.app.clone(),
            self.window_label.clone(),
            input,
        ));
        cx.spawn_in(w, async move |view, cx| {
            let result = job.await.ok().and_then(Result::ok);
            let _ = view.update(cx, |chat, cx| chat.preview_ready(ticket, result, cx));
        })
        .detach();
    }

    fn accepts_preview(
        &self,
        ticket: u64,
        preview: &AiContextPreview,
        now: u128,
        cx: &Context<Self>,
    ) -> bool {
        self.current(ticket, cx)
            && self.attach
            && self.mode_current()
            && !preview.snapshot_id.trim().is_empty()
            && !self.used_snapshots.contains_key(&preview.snapshot_id)
            && preview
                .expires_at
                .parse::<u128>()
                .is_ok_and(|expiry| expiry > now)
            && self.pending.as_ref().is_some_and(|turn| {
                turn.target
                    .as_ref()
                    .is_some_and(|target| target.matches(preview))
                    && (turn.retry || turn.message == self.draft.read(cx).value().as_ref())
            })
    }

    fn expired(&mut self, ticket: u64, cx: &mut Context<Self>) {
        self.fail_start(
            ticket,
            tr(
                self.zh,
                "预览已失效或终端已变更，请重新预览。",
                "Preview expired or terminal changed. Preview again.",
            )
            .into(),
            cx,
        )
    }

    pub(super) fn preview_ready(
        &mut self,
        ticket: u64,
        result: Option<AiContextPreview>,
        cx: &mut Context<Self>,
    ) {
        if ticket != self.generation
            || !self
                .pending
                .as_ref()
                .is_some_and(|turn| matches!(turn.phase, Phase::Reading))
        {
            return;
        }
        let now = now_millis();
        self.used_snapshots.retain(|_, expires| *expires > now);
        let Some(preview) = result else {
            self.fail_start(
                ticket,
                tr(
                    self.zh,
                    "无法读取终端预览，消息未发送。",
                    "Unable to read terminal preview. Message not sent.",
                )
                .into(),
                cx,
            );
            return;
        };
        if !self.accepts_preview(ticket, &preview, now, cx) {
            self.expired(ticket, cx);
            return;
        }
        let expires = preview.expires_at.parse::<u128>().unwrap_or(now);
        self.pending.as_mut().unwrap().phase = Phase::Review(Box::new(preview));
        if !cfg!(test) {
            let duration = std::time::Duration::from_millis((expires - now).min(86_400_000) as u64);
            let timer = cx.background_executor().timer(duration);
            cx.spawn(async move |view, cx| {
                timer.await;
                let _ = view.update(cx, |chat, cx| {
                    if chat.generation == ticket
                        && chat
                            .pending
                            .as_ref()
                            .is_some_and(|turn| matches!(turn.phase, Phase::Review(_)))
                    {
                        chat.expired(ticket, cx);
                    }
                });
            })
            .detach();
        }
        cx.notify();
    }

    pub(super) fn accept_preview(&mut self, ticket: u64, w: &mut Window, cx: &mut Context<Self>) {
        if ticket != self.generation {
            return;
        }
        let Some(Phase::Review(preview)) = self.pending.as_ref().map(|turn| &turn.phase) else {
            return;
        };
        if !self.accepts_preview(ticket, preview, now_millis(), cx) {
            self.expired(ticket, cx);
            return;
        }
        let snapshot = preview.snapshot_id.clone();
        self.used_snapshots.insert(
            snapshot.clone(),
            preview.expires_at.parse().unwrap_or_default(),
        );
        let target = preview.target.clone();
        let turn = self.pending.as_mut().unwrap();
        turn.phase = Phase::Starting;
        turn.approved_target = Some(target);
        self.start_request(ticket, Some(snapshot), w, cx);
        cx.notify();
    }

    pub(super) fn preview_controls(&self, p: Palette, cx: &Context<Self>) -> Option<Div> {
        let Phase::Review(preview) = &self.pending.as_ref()?.phase else {
            return None;
        };
        let zh = self.zh;
        let ticket = self.generation;
        let redacted = preview
            .redactions
            .iter()
            .fold(0usize, |n, r| n.saturating_add(r.count));
        let header = format!(
            "{} · L2 · {} {}{}",
            preview.target.display_host,
            redacted,
            tr(zh, "处已脱敏", "redactions"),
            if preview.truncated {
                tr(zh, " · 已截断", " · truncated")
            } else {
                ""
            }
        );
        let provider = self.provider.as_ref()?;
        let model = self.model.as_deref().unwrap_or(&provider.model);
        Some(
            div()
                .mx(unit(12.))
                .p(unit(10.))
                .rounded(unit(10.))
                .bg(p.section)
                .flex()
                .flex_col()
                .gap(unit(6.))
                .text_size(crate::ui::text(12.))
                .text_color(p.text)
                .child(header)
                .child(div().text_color(p.muted).whitespace_normal().child(format!(
                    "{} {} · {model}",
                    tr(zh, "仅本次发送给", "Send once to"),
                    provider.name
                )))
                .child(crate::scroll::bounded(
                    "chat-preview",
                    144.,
                    div()
                        .bg(p.bg)
                        .py(unit(8.))
                        .px(unit(9.))
                        .whitespace_normal()
                        .font_family("JetBrains Mono")
                        .text_size(crate::ui::text(11.))
                        .child(preview.preview.clone()),
                    p,
                ))
                .child(
                    div()
                        .flex()
                        .justify_end()
                        .gap(unit(6.))
                        .child(
                            p.action_button("chat-preview-cancel")
                                .ghost()
                                .panel_label(tr(zh, "取消", "Cancel"))
                                .on_click(cx.listener(move |chat, _, _, cx| {
                                    if ticket == chat.generation
                                        && chat
                                            .pending
                                            .as_ref()
                                            .is_some_and(|turn| turn.in_preview())
                                    {
                                        chat.stop(cx)
                                    }
                                })),
                        )
                        .child(
                            p.action_button("chat-preview-send")
                                .panel_label(tr(zh, "确认并发送", "Confirm and send"))
                                .on_click(cx.listener(move |chat, _, w, cx| {
                                    chat.accept_preview(ticket, w, cx)
                                })),
                        ),
                ),
        )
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
        let semi = self.mode == fileterm_lib::services::ai::AiCopilotMode::SemiAutomatic;
        let auto = self.mode == fileterm_lib::services::ai::AiCopilotMode::FullyAutomatic;
        let hint = if auto && available {
            tr(
                zh,
                "托管需要 L2 预览，检查通过后自动执行",
                "Autopilot requires L2 preview and runs checked calls automatically",
            )
        } else if semi && available {
            tr(
                zh,
                "半自动需要 L2 预览，命令逐条审批",
                "Semi-auto requires L2 preview and command review",
            )
        } else if !active {
            tr(
                zh,
                "对话模式 · 不读取终端输出",
                "Chat only · terminal output is not read",
            )
        } else if available {
            tr(
                zh,
                "每次发送前预览并确认终端上下文",
                "Review terminal context before each send",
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
            .bg(p.input)
            .border_1()
            .border_color(p.border)
            .rounded(unit(7.))
            .text_size(crate::ui::text(9.))
            .h(unit(26.))
            .flex_none()
            .px(unit(8.))
            .gap(unit(5.))
            .disabled(self.pending.is_some() || semi || auto || (!available && !active))
            .aria_selected(active)
            .accessibility_label(label)
            .when(active, |b| b.bg(p.accent_muted).border_color(p.outline))
            .child(icon(
                if active {
                    "material-visibility"
                } else {
                    "material-visibility_off"
                },
                13.,
                if active { p.highlight } else { p.muted },
            ))
            .child(
                div()
                    .font_weight(FontWeight::NORMAL)
                    .text_size(crate::ui::text(9.))
                    .text_color(if active { p.highlight } else { p.muted })
                    .child(label),
            )
            .child(
                div()
                    .font_weight(FontWeight::NORMAL)
                    .text_size(crate::ui::text(8.))
                    .text_color(if active { p.highlight } else { p.faint })
                    .child(state),
            )
            .on_click(cx.listener(|chat, _, _, cx| chat.change_attach(cx)));
        div()
            .flex()
            .items_center()
            .justify_between()
            .flex_wrap()
            .gap(unit(8.))
            .child(button)
            .child(
                div()
                    .flex_grow(1.)
                    .flex_basis(unit(180.))
                    .min_w_0()
                    .text_right()
                    .text_size(crate::ui::text(9.))
                    .line_height(crate::ui::text(12.15))
                    .text_color(p.faint)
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
            kind: "ssh".into(),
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
