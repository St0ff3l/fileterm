//! "All SSH" follows live sessions. A checked list is a snapshot and must not
//! grow when a new tab appears or follow a reused tab into a new connection.
use super::*;
use crate::{
    scroll,
    ui::{selection::SelectionControl, text, unit},
};
use gpui_kit::{
    Anchor, FontWeight, Role, TestSupportExt,
    base::Popover,
    component::{Disableable, Sizable, button::ButtonVariants},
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

    fn checklist(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let count = self.preferences.selected_tab_ids.len();
        let total = self.targets.len();
        let mut body = div()
            .mt(unit(4.))
            .border_t_1()
            .border_color(p.border)
            .flex()
            .flex_col();
        if total == 0 {
            return body.child(div().p(unit(8.)).text_color(p.faint).child(tr(
                zh,
                "当前没有可发送的 SSH 会话。",
                "There are no SSH sessions available to send to right now.",
            )));
        }
        let mut list = div().flex().flex_col().gap(unit(2.)).p(unit(4.));
        for target in &self.targets {
            let target = target.clone();
            let checked = self.preferences.selected_tab_ids.contains(&target.id);
            let current = target.id == self.source.tab_id();
            let badge = if current {
                tr(zh, " · 当前", " · Current")
            } else {
                ""
            };
            let bound = target.clone();
            let change =
                cx.listener(move |s, on: &bool, _, cx| s.check_target(Some(&bound), *on, cx));
            list = list.child(
                SelectionControl::new(("cmd-target", target.index))
                    .target()
                    .checked(checked)
                    .label(format!("#{} {}{badge}", target.index, target.title))
                    .session_row(target.index, target.title, current, w, cx, change),
            );
        }
        let label = format!(
            "{} ({count}/{total})",
            tr(zh, "选择会话", "Choose Sessions")
        );
        let change = cx.listener(|s, on: &bool, _, cx| s.check_target(None, *on, cx));
        body = body.child(
            SelectionControl::new("cmd-select-all-targets")
                .target()
                .checked(count == total)
                .mixed(count > 0 && count < total)
                .label(label.clone())
                .into_checkbox(w, cx, change)
                .items_center()
                .gap(unit(8.))
                .px(unit(10.))
                .py(unit(6.))
                .bg(p.chip)
                .border_b_1()
                .border_color(p.border)
                .text_color(p.faint)
                .text_size(text(10.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(label),
        );
        body.child(
            div()
                .h(unit((total as f32 * 28. + 6.).min(160.)))
                .child(scroll::pane("cmd-target-list".into(), list, p)),
        )
    }

    pub(super) fn target_controls(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (zh, p) = (self.zh, self.p);
        let busy = self.busy.is_some();
        let active = self.preferences.send_scope.clone();
        let selected = active == "selected-ssh";
        let current = self
            .targets
            .iter()
            .find(|t| t.id == self.source.tab_id())
            .map_or_else(|| "-".to_string(), |t| t.index.to_string());
        let names = [
            (
                "current",
                format!("{} (#{current})", tr(zh, "当前会话", "Current Session")),
            ),
            (
                "all-ssh",
                format!(
                    "{} ({})",
                    tr(zh, "所有 SSH 会话", "All SSH Sessions"),
                    self.targets.len()
                ),
            ),
            (
                "selected-ssh",
                tr(zh, "选择会话", "Choose Sessions").to_owned(),
            ),
        ];
        let label = names
            .iter()
            .find(|(scope, _)| *scope == active)
            .unwrap_or(&names[0])
            .1
            .clone();
        let owner = cx.weak_entity();
        let checklist = (selected && !busy).then(|| self.checklist(w, cx));
        let picker = Popover::new("cmd-target-popover")
            .when(busy, |popup| popup.open(false))
            .anchor(Anchor::BottomRight)
            .offset(unit(6.))
            .trigger_with(move |open, _, _| {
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
                    .border_color(if open { p.input_focus_inset } else { p.border })
                    .child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_size(text(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(label.clone()),
                    )
                    .child(crate::ui::icon("app-chevron-down", 10., p.muted))
                    .into_any_element()
            })
            .content(move |_, _, cx| {
                let mut popup = div()
                    .id("cmd-scope-menu")
                    .flex()
                    .flex_col()
                    .w(unit(250.))
                    .p(unit(4.))
                    .gap(unit(2.))
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.border_strong)
                    .shadow_lg()
                    .bg(p.bg)
                    .text_size(text(11.))
                    .line_height(text(15.))
                    .text_color(p.text)
                    .occlude();
                for (i, (scope, label)) in names.into_iter().enumerate() {
                    let owner = owner.clone();
                    let on = scope == active;
                    popup = popup.child(
                        div()
                            .id(["cmd-current", "cmd-all", "cmd-choose"][i])
                            .role(Role::Button)
                            .tab_index(0)
                            .aria_selected(on)
                            .aria_label(label.clone())
                            .cursor_pointer()
                            .px(unit(10.))
                            .py(unit(6.))
                            .rounded(unit(5.))
                            .text_color(p.faint)
                            .when(on, |d| {
                                d.bg(p.accent_muted)
                                    .text_color(p.highlight)
                                    .font_weight(FontWeight::SEMIBOLD)
                            })
                            .when(!on, |d| d.hover(move |h| h.bg(p.hover).text_color(p.text)))
                            .child(label)
                            .on_click(cx.listener(move |popover, _, w, cx| {
                                let _ = owner.update(cx, |s, cx| {
                                    if s.busy.is_none() && !s.source.local {
                                        s.preferences.send_scope = scope.into();
                                        s.persist_targets(cx);
                                    }
                                });
                                if scope != "selected-ssh" {
                                    popover.dismiss(w, cx);
                                }
                            }))
                            .test_support(),
                    );
                }
                popup.children(checklist).test_support()
            });
        div()
            .flex()
            .flex_none()
            .gap(unit(8.))
            .items_center()
            .text_size(text(11.))
            .child(picker)
            .when(selected, |d| {
                d.child(
                    SelectionControl::new("cmd-remember-targets")
                        .target()
                        .checked(self.preferences.remember_selection)
                        .disabled(busy)
                        .label(tr(zh, "记住发送目标", "Remember send target"))
                        .on_change(cx.listener(|s, on: &bool, _, cx| {
                            if s.busy.is_none() {
                                s.preferences.remember_selection = *on;
                                s.persist_targets(cx);
                            }
                        })),
                )
            })
    }
}
