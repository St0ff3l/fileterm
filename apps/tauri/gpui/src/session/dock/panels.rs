use super::{Dock, Scope, Workspace, commands, icon, tr};
use crate::Palette;
use crate::ui::{selection::SelectionControl, unit};
use gpui_kit::{
    component::button::{Button, ButtonCustomVariant, ButtonVariants},
    prelude::*,
    *,
};
use serde_json::json;

#[derive(Clone, Default)]
pub(super) struct PanelBounds(std::rc::Rc<std::cell::Cell<[Option<Bounds<Pixels>>; 2]>>);

impl PanelBounds {
    // The target picker is painted in a separate overlay above the options panel.
    pub(super) fn track<E: ParentElement>(&self, panel: E, overlay: bool) -> E {
        let areas = self.0.clone();
        panel.child(
            canvas(
                |_, _, _| (),
                move |bounds, _, _, _| {
                    let mut current = areas.get();
                    current[usize::from(overlay)] = Some(bounds);
                    areas.set(current);
                },
            )
            .absolute()
            .inset_0(),
        )
    }

    pub(super) fn contains(&self, position: Point<Pixels>) -> bool {
        self.0
            .get()
            .iter()
            .flatten()
            .any(|area| area.contains(&position))
    }
}

impl Workspace {
    fn dock_targets(&self) -> impl Iterator<Item = (usize, &String, &serde_json::Value)> {
        self.sessions
            .order
            .iter()
            .enumerate()
            .filter_map(|(index, entry)| {
                let crate::tabs::Tab::Session(id) = entry else {
                    return None;
                };
                let tab = self.sessions.tabs.iter().find(|tab| tab["id"] == *id)?;
                (tab["sessionType"] == "ssh"
                    && self.sessions.snapshot["sessions"][id]["connected"] == true)
                    .then_some((index + 1, id, tab))
            })
    }

    pub(super) fn dock_summary(&self, dock: &Dock) -> String {
        if dock.scope != Scope::Current {
            let indices = self
                .dock_targets()
                .filter(|(_, id, _)| dock.scope == Scope::All || dock.selection.contains(id))
                .map(|(index, _, _)| index.to_string())
                .collect::<Vec<_>>();
            if !indices.is_empty() {
                return indices.join(", ");
            }
        }
        tr(self.zh, "当前会话", "Current Session").into()
    }

    pub(super) fn options_panel(
        &self,
        dock: &Dock,
        areas: PanelBounds,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let panel = panel_shell(p).w(unit(320.)).gap(unit(8.)).px(unit(12.));
        let current = self.sessions.pane_id();
        let targets = self.dock_targets().collect::<Vec<_>>();
        let index = targets
            .iter()
            .find(|(_, id, _)| Some(id.as_str()) == current)
            .map_or_else(|| "-".to_owned(), |(i, _, _)| i.to_string());
        let names = [
            (
                Scope::Current,
                if zh {
                    format!("当前会话（#{index}）")
                } else {
                    format!("Current Session (#{index})")
                },
            ),
            (
                Scope::All,
                if zh {
                    format!("所有 SSH 会话（{}）", targets.len())
                } else {
                    format!("All SSH Sessions ({})", targets.len())
                },
            ),
            (
                Scope::Selected,
                tr(zh, "选择会话", "Choose Sessions").to_owned(),
            ),
        ];
        let active = dock.scope;
        let owner = cx.weak_entity();
        let title = names.iter().find(|(v, _)| *v == active).unwrap().1.clone();
        let picker = Button::new("dock-scope")
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(p.text)
                    .hover(p.hover),
            )
            .rounded(unit(6.))
            .border_1()
            .border_color(p.border)
            .bg(p.bg)
            .w(unit(140.))
            .h(unit(26.))
            .px(unit(8.))
            .child(
                div()
                    .flex_1()
                    .text_size(crate::ui::text(11.))
                    .truncate()
                    .child(title),
            )
            .child(icon("app-chevron-down", 10., p.text))
            .accessibility_id("dock-scope");
        let mut menu = div()
            .flex()
            .flex_col()
            .mt(unit(4.))
            .border_t_1()
            .border_color(p.border)
            .gap(unit(2.))
            .text_size(crate::ui::text(11.))
            .line_height(crate::ui::text(14.))
            .text_color(p.text);
        if dock.scope == Scope::Selected {
            let ids: Vec<_> = targets.iter().map(|(_, id, _)| (*id).clone()).collect();
            let count = ids.iter().filter(|id| dock.selection.contains(id)).count();
            if ids.is_empty() {
                menu = menu.child(div().text_color(p.faint).whitespace_normal().child(tr(
                    zh,
                    "当前没有可发送的 SSH 会话。",
                    "There are no SSH sessions available to send to right now.",
                )));
            } else {
                let total = ids.len();
                let change = cx.listener(move |ws, value: &bool, _, cx| {
                    if let Some(dock) = ws.dock_mut() {
                        dock.selection = if *value { ids.clone() } else { Vec::new() };
                        cx.notify();
                    }
                });
                menu = menu.child(
                    SelectionControl::new("dock-select-all")
                        .target()
                        .label(format!(
                            "{} ({count}/{})",
                            tr(zh, "选择会话", "Choose Sessions"),
                            total
                        ))
                        .checked(count == total)
                        .mixed(count > 0 && count < total)
                        .into_checkbox(w, cx, change)
                        .items_center()
                        .gap(unit(8.))
                        .px(unit(10.))
                        .py(unit(6.))
                        .bg(p.chip)
                        .text_color(p.faint)
                        .text_size(crate::ui::text(10.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(format!(
                            "{} ({count}/{})",
                            tr(zh, "选择会话", "CHOOSE SESSIONS"),
                            total
                        )),
                );
            }
            let mut list = div()
                .id("dock-targets")
                .flex()
                .flex_col()
                .gap(unit(2.))
                .p(unit(4.))
                .max_h(unit(160.))
                .overflow_y_scroll();
            for (number, key, tab) in targets {
                let id = key.clone();
                let is_current = current == Some(key.as_str());
                let badge = if is_current {
                    tr(zh, "  当前", "  Current")
                } else {
                    ""
                };
                let checked = dock.selection.contains(&id);
                let change = cx.listener(move |ws, value: &bool, _, cx| {
                    if let Some(dock) = ws.dock_mut() {
                        if !*value {
                            dock.selection.retain(|v| *v != id);
                        } else {
                            dock.selection.push(id.clone());
                        }
                        cx.notify();
                    }
                });
                list = list.child(
                    SelectionControl::new(format!("dock-target-{key}"))
                        .target()
                        .label(format!(
                            "#{number}  {}{badge}",
                            tab["title"].as_str().unwrap_or_default()
                        ))
                        .checked(checked)
                        .into_checkbox(w, cx, change)
                        .flex_none()
                        .items_center()
                        .gap(unit(8.))
                        .px(unit(8.))
                        .py(unit(6.))
                        .rounded(unit(5.))
                        .text_color(if checked { p.text } else { p.faint })
                        .when(checked, |d| d.bg(p.accent_muted))
                        .hover(move |d| {
                            d.text_color(p.text)
                                .bg(if checked { p.focus_ring } else { p.hover })
                        })
                        .child(icon(
                            "app-terminal",
                            12.,
                            if checked {
                                p.info.opacity(0.9)
                            } else {
                                p.faint.opacity(0.6)
                            },
                        ))
                        .child(
                            div()
                                .flex_none()
                                .font(crate::ui::mono(cx))
                                .text_size(crate::ui::text(10.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .rounded(unit(4.))
                                .px(unit(4.))
                                .py(unit(1.))
                                .bg(if checked { p.focus_ring } else { p.chip })
                                .text_color(if checked { p.info } else { p.faint })
                                .opacity(0.8)
                                .child(format!("#{number}")),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(tab["title"].as_str().unwrap_or_default().to_owned()),
                        )
                        .when(is_current, |d| {
                            d.child(
                                div()
                                    .id("dock-current-badge")
                                    .test_support()
                                    .flex_none()
                                    .text_size(crate::ui::text(9.))
                                    .line_height(crate::ui::text(9.))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .rounded(unit(4.))
                                    .border_1()
                                    .border_color(p.success)
                                    .text_color(p.success)
                                    .bg(p.success.opacity(if p.dark { 0.12 } else { 0.1 }))
                                    .px(unit(4.))
                                    .py(unit(1.))
                                    .child(tr(zh, "当前", "CURRENT")),
                            )
                        }),
                );
            }
            menu = menu.child(list);
        }
        let picker = gpui_kit::base::Popover::new("dock-scope-popup")
            .anchor(Anchor::BottomRight)
            .offset(unit(6.))
            .trigger_with(move |_, _, _| picker.into_any_element())
            .content(move |_, _, cx| {
                let mut options = div().flex().flex_col().gap(unit(2.));
                for (i, (scope, name)) in names.into_iter().enumerate() {
                    let owner = owner.clone();
                    let id = ["dock-current", "dock-all", "dock-choose"][i];
                    options = options.child(
                        Button::new(id)
                            .accessibility_id(id)
                            .custom(
                                ButtonCustomVariant::new(cx)
                                    .foreground(if active == scope { p.info } else { p.text })
                                    .hover(p.hover),
                            )
                            .w_full()
                            .h(unit(26.))
                            .rounded(unit(5.))
                            .px(unit(10.))
                            .when(active == scope, |d| {
                                d.bg(p.accent_muted).font_weight(FontWeight::SEMIBOLD)
                            })
                            .child(div().flex_1().text_size(crate::ui::text(11.)).child(name))
                            .on_click(cx.listener(move |popover, _, w, cx| {
                                let _ = owner.update(cx, |ws, cx| {
                                    if let Some(dock) = ws.dock_mut() {
                                        dock.set_scope(scope);
                                        cx.notify();
                                    }
                                });
                                if scope != Scope::Selected {
                                    popover.dismiss(w, cx);
                                }
                            })),
                    );
                }
                areas.track(
                    div()
                        .id("dock-scope-menu")
                        .test_support()
                        .w(unit(250.))
                        .flex()
                        .flex_col()
                        .bg(p.bg)
                        .border_1()
                        .border_color(p.border_strong)
                        .rounded(unit(8.))
                        .shadow_lg()
                        .p(unit(4.))
                        .child(options)
                        .when(active == Scope::Selected, |d| d.child(menu)),
                    true,
                )
            });
        let toggle = |clear: bool| {
            cx.listener(move |ws, value: &bool, _, cx| {
                let app = ws.store.app.clone();
                if let Some(dock) = ws.dock_mut() {
                    if clear {
                        dock.clear = *value;
                    } else {
                        dock.remember = *value;
                    }
                    let prefs =
                        json!({"clearAfterSend":dock.clear,"rememberSendTarget":dock.remember});
                    if let Err(e) = commands::app_set_ui_state_item(
                        app,
                        super::preferences_key(&dock.profile),
                        prefs.to_string(),
                    ) {
                        ws.show_error(e.to_string(), cx);
                    }
                    cx.notify();
                }
            })
        };
        let panel = panel
            .child(
                div().flex().items_center().min_h(unit(24.)).child(
                    SelectionControl::new("dock-clear")
                        .target()
                        .label(tr(zh, "发送后清空", "Clear after send"))
                        .checked(dock.clear)
                        .on_change(toggle(true)),
                ),
            )
            .child(
                div()
                    .flex()
                    .gap(unit(8.))
                    .items_center()
                    .text_color(p.faint)
                    .child(tr(zh, "发送目标", "Send Target"))
                    .child(picker),
            );
        panel.child(
            SelectionControl::new("dock-remember")
                .target()
                .label(tr(zh, "记住发送目标", "Remember send target"))
                .checked(dock.remember)
                .on_change(toggle(false)),
        )
    }
}
pub(super) fn panel_shell(p: Palette) -> Div {
    div()
        .absolute()
        .right_0()
        .bottom(relative(1.))
        .mb(unit(8.))
        .max_w_full()
        .flex()
        .flex_col()
        .gap(unit(6.))
        .p(unit(10.))
        .bg(p.panel)
        .rounded(unit(12.))
        .border_1()
        .border_color(p.border_default)
        .shadow_lg()
}

#[cfg(test)]
mod tests {
    use super::json;
    #[gpui_kit::test]
    fn select_all_tracks_only_connected_ssh_tabs(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            w.click("dock-options", cx);
            view.update(cx, |ws, cx| {
                for (id, kind, connected) in [("offline", "ssh", false), ("other", "rdp", true)] {
                    ws.sessions
                        .tabs
                        .push(json!({"id":id,"sessionType":kind,"status":"connected"}));
                    ws.sessions.order.push(crate::tabs::Tab::Session(id.into()));
                    ws.sessions.snapshot["sessions"][id] = json!({"connected":connected});
                }
                let dock = ws.dock_mut().unwrap();

                dock.selection.push("offline".into());
                cx.notify();
            });
            w.render_frame(cx);
            w.click("dock-scope", cx);
            w.render_frame(cx);
            w.click("dock-choose", cx);
            w.render_frame(cx);
            assert_eq!(
                w.find("dock-scope-menu").bounds().size.width,
                crate::ui::unit(250.)
            );
            let menu = w.find("dock-scope-menu").bounds();
            let trigger = w.find("dock-scope").bounds();
            assert!(
                menu.bottom() <= trigger.top() && menu.top() >= crate::ui::unit(0.),
                "{menu:?} {trigger:?}"
            );
            assert!(w.try_find("dock-current-badge").is_some());
            assert!(w.try_find("dock-target-offline").is_none());
            assert!(w.try_find("dock-target-other").is_none());
            w.click("dock-select-all", cx);
            assert_eq!(
                view.read(cx).sessions.docks["terminal-demo"].selection,
                ["terminal-demo"]
            );
            let ws = view.read(cx);
            assert_eq!(ws.dock_summary(&ws.sessions.docks["terminal-demo"]), "2");
            w.render_frame(cx);
            w.click("dock-select-all", cx);
            let ws = view.read(cx);
            assert_eq!(
                ws.dock_summary(&ws.sessions.docks["terminal-demo"]),
                "当前会话"
            );
            assert!(
                view.read(cx).sessions.docks["terminal-demo"]
                    .selection
                    .is_empty()
            );
            w.click("dock-select-all", cx);
            w.render_frame(cx);
            w.click("dock-current", cx);
            assert!(
                view.read(cx).sessions.docks["terminal-demo"]
                    .selection
                    .is_empty()
            );
            w.render_frame(cx);
            assert!(w.try_find("dock-scope-menu").is_none());
            w.click("dock-scope", cx);
            w.render_frame(cx);
            assert!(w.try_find("dock-select-all").is_none());
            assert!(w.try_find("dock-scope-menu").is_some());
            assert!(
                view.read(cx).sessions.docks["terminal-demo"]
                    .panel
                    .is_some()
            );
            w.click("terminal-area", cx);
            assert!(
                view.read(cx).sessions.docks["terminal-demo"]
                    .panel
                    .is_none()
            );
            w.render_frame(cx);
            assert!(w.try_find("dock-scope-menu").is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[gpui_kit::test]
    fn remembered_selection_does_not_return_after_reconnect(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                let dock = ws.dock_mut().unwrap();
                dock.remember = true;
                dock.set_scope(super::Scope::Selected);
                dock.selection.push("terminal-demo".into());
                for (connected, expected) in [(true, 1), (false, 0), (true, 0)] {
                    let mut snapshot = ws.sessions.snapshot.clone();
                    let revision = snapshot["workspaceRevision"].as_u64().unwrap_or_default();
                    snapshot["workspaceRevision"] = json!(revision + 1);
                    snapshot["sessions"]["terminal-demo"]["connected"] = json!(connected);
                    ws.sessions.apply(snapshot, cx);
                    let dock = &ws.sessions.docks["terminal-demo"];
                    assert!(dock.remember && dock.scope == super::Scope::Selected);
                    assert_eq!(dock.selection.len(), expected);
                }
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
