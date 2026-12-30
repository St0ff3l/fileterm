//! "All SSH" follows live sessions. A checked list is a snapshot and must not
//! grow when a new tab appears or follow a reused tab into a new connection.
use super::*;
use crate::ui::PanelButton as _;
use crate::{
    scroll,
    ui::{select::select, text, unit},
};
use gpui_kit::{
    Anchor,
    base::Popover,
    component::{Disableable, Sizable, button::ButtonVariants, checkbox::Checkbox},
};

impl Center {
    pub(super) fn sync_targets(&mut self, targets: Vec<Target>, cx: &mut Context<Self>) {
        let previous = self.preferences.selected_tab_ids.clone();
        let mut seen = std::collections::HashSet::new();
        self.preferences.selected_tab_ids.retain(|id| {
            seen.insert(id.clone())
                && targets.iter().any(|target| {
                    &target.id == id
                        && self
                            .targets
                            .iter()
                            .find(|old| &old.id == id)
                            .is_none_or(|old| old.same_binding(target))
                })
        });
        self.targets = targets;
        if previous != self.preferences.selected_tab_ids && self.preferences.remember_selection {
            // Avoid writing during render or overwriting another window's newer choice.
            let owner = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = owner.update(cx, |s, cx| {
                    let Some(workspace) = s.owner.upgrade() else {
                        return;
                    };
                    let ws = workspace.read(cx);
                    if !s.current(ws) || !s.preferences.remember_selection {
                        return;
                    }
                    if let Ok(stored) =
                        commands::app_get_command_send_preferences(ws.store.app.clone())
                        && stored.remember_selection
                        && stored.send_scope == s.preferences.send_scope
                        && stored.selected_tab_ids == previous
                    {
                        s.persist_targets(cx);
                    }
                });
            });
        }
    }

    pub(super) fn check_target(
        &mut self,
        target: Option<&Target>,
        on: bool,
        cx: &mut Context<Self>,
    ) {
        if self.busy.is_some() || self.source.local {
            return;
        }
        let Some(workspace) = self.owner.upgrade() else {
            return;
        };
        let ws = workspace.read(cx);
        if !self.current(ws) || self.targets != Target::available(ws, &self.source) {
            return;
        }
        let ids = &mut self.preferences.selected_tab_ids;
        if let Some(target) = target {
            if !self.targets.contains(target) {
                return;
            }
            ids.retain(|id| id != &target.id);
            if on {
                ids.push(target.id.clone())
            }
        } else if on {
            *ids = self.targets.iter().map(|t| t.id.clone()).collect();
        } else {
            ids.clear();
        }
        self.preferences.send_scope = "selected-ssh".into();
        self.persist_targets(cx);
    }

    fn checklist(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let busy = self.busy.is_some();
        let count = self.preferences.selected_tab_ids.len();
        let total = self.targets.len();
        let mut list = div().flex().flex_col().gap(unit(2.)).p(unit(4.));
        for target in &self.targets {
            let target = target.clone();
            let checked = self.preferences.selected_tab_ids.contains(&target.id);
            let badge = if target.id == self.source.id {
                tr(zh, " · 当前", " · Current")
            } else {
                ""
            };
            let label = format!("#{} {}{badge}", target.index, target.title);
            list = list.child(
                div()
                    .rounded(unit(5.))
                    .py(unit(6.))
                    .px(unit(8.))
                    .when(checked, |d| d.bg(p.active))
                    .hover(move |s| s.bg(p.hover))
                    .child(
                        Checkbox::new(("cmd-target", target.index))
                            .checked(checked)
                            .disabled(busy)
                            .label(label.clone())
                            .tooltip(label)
                            .on_change(cx.listener(move |s, on: &bool, _, cx| {
                                s.check_target(Some(&target), *on, cx)
                            })),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .w(unit(250.))
            .p(unit(6.))
            .gap(unit(4.))
            .rounded(unit(8.))
            .border_1()
            .border_color(p.border)
            .bg(p.panel)
            .text_color(p.text)
            .text_size(text(11.))
            .occlude()
            .child(
                div().py(unit(6.)).px(unit(10.)).text_size(text(10.)).child(
                    Checkbox::new("cmd-select-all-targets")
                        .checked(total > 0 && count == total)
                        .indeterminate(count > 0 && count < total)
                        .disabled(busy || total == 0)
                        .label(format!(
                            "{} ({count}/{total})",
                            tr(zh, "选择会话", "Select sessions")
                        ))
                        .on_change(
                            cx.listener(|s, on: &bool, _, cx| s.check_target(None, *on, cx)),
                        ),
                ),
            )
            .when(total != 0, |d| {
                d.child(
                    div()
                        .h(unit((total as f32 * 32. + 8.).min(160.)))
                        .child(scroll::pane("cmd-target-list".into(), list, p)),
                )
            })
            .when(total == 0, |d| {
                d.child(div().p(unit(8.)).text_color(p.muted).child(tr(
                    zh,
                    "没有可用的发送目标",
                    "No available targets",
                )))
            })
            .child(
                div().py(unit(6.)).px(unit(10.)).child(
                    Checkbox::new("cmd-remember-targets")
                        .checked(self.preferences.remember_selection)
                        .disabled(busy)
                        .label(tr(zh, "记住选择", "Remember selection"))
                        .on_change(cx.listener(|s, on: &bool, _, cx| {
                            if s.busy.is_none() {
                                s.preferences.remember_selection = *on;
                                s.persist_targets(cx)
                            }
                        })),
                ),
            )
    }

    pub(super) fn target_controls(&self, cx: &Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let busy = self.busy.is_some();
        let options = vec![
            (
                json!("current"),
                tr(zh, "当前会话", "Current Session").into(),
            ),
            (
                json!("all-ssh"),
                format!(
                    "{} ({})",
                    tr(zh, "所有 SSH 会话", "All SSH Sessions"),
                    self.targets.len()
                ),
            ),
            (
                json!("selected-ssh"),
                tr(zh, "选择会话", "Choose Sessions").into(),
            ),
        ];
        let count = self.recipients().len();
        let label = match self.preferences.send_scope.as_str() {
            "current" => format!(
                "{} (#{})",
                tr(zh, "当前会话", "Current Session"),
                self.targets
                    .iter()
                    .find(|t| t.id == self.source.id)
                    .map_or_else(|| "-".to_string(), |t| t.index.to_string())
            ),
            "all-ssh" => format!("{} ({count})", tr(zh, "所有 SSH 会话", "All SSH Sessions")),
            _ => format!("{} ({count})", tr(zh, "选择会话", "Choose Sessions")),
        };
        let popup = self.checklist(cx).child(
            select(
                "cmd-send-scope",
                json!(self.preferences.send_scope),
                options,
                p,
                cx,
                |s, v, _, cx| {
                    if s.busy.is_some() {
                        return;
                    }
                    if let Some(scope) = v.as_str() {
                        s.preferences.send_scope = scope.into();
                        s.persist_targets(cx);
                    }
                },
            )
            .compact(busy),
        );
        div().flex_none().child(
            Popover::new("cmd-target-popover")
                .when(busy, |popup| popup.open(false))
                .anchor(Anchor::TopRight)
                .offset(unit(4.))
                .trigger_with(move |_, _, _| {
                    p.action_button("cmd-targets")
                        .xsmall()
                        .ghost()
                        .disabled(busy)
                        .h(unit(18.))
                        .px(unit(6.))
                        .min_w(unit(108.))
                        .rounded(unit(4.))
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.border)
                        .toolbar_label(label.clone())
                        .child(crate::ui::icon("app-chevron-down", 10., p.muted))
                        .into_any_element()
                })
                .content(move |_, _, _| popup),
        )
    }
}
