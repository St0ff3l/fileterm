use super::{Dock, Scope, Workspace, commands, icon, tr};
use crate::Palette;
use crate::ui::unit;
use gpui_kit::{
    component::{
        button::{Button, ButtonCustomVariant, ButtonVariants},
        input::Input,
        menu::{DropdownMenu, PopupMenuItem},
    },
    prelude::*,
    *,
};
use serde_json::json;

impl Workspace {
    pub(super) fn history_panel(&self, dock: &Dock, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let filter = dock.filter.read(cx).value().to_string().to_lowercase();
        let mut rows = div()
            .id("dock-history-list")
            .max_h(unit(170.))
            .overflow_y_scroll();
        if dock.history.is_empty() {
            rows = rows.child(div().p_3().text_color(p.muted).child(tr(
                zh,
                "还没有发送历史",
                "No command history yet",
            )));
        }
        for (i, entry) in dock
            .history
            .iter()
            .enumerate()
            .filter(|(_, entry)| entry.command.to_lowercase().contains(&filter))
        {
            let text = entry.command.clone();
            rows = rows.child(
                div()
                    .id(("history-row", i))
                    .cursor_pointer()
                    .p_1()
                    .rounded(unit(4.))
                    .hover(move |s| s.bg(p.hover))
                    .font_family("JetBrains Mono")
                    .truncate()
                    .child(text.clone())
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if let Some(dock) = ws.dock_mut() {
                            dock.panel = None;
                            dock.input.update(cx, |s, cx| {
                                s.set_value(text.clone(), w, cx);
                                s.focus(w, cx);
                            });
                            cx.notify();
                        }
                    })),
            );
        }
        panel_shell(p)
            .w(unit(480.))
            .child(rows)
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(tr(zh, "点击插入命令", "Click to insert"))
                    .child(
                        Button::new("clear-history")
                            .ghost()
                            .h(unit(26.))
                            .label(tr(zh, "清空列表", "Clear history"))
                            .on_click(cx.listener(|ws, _, _, cx| {
                                let app = ws.store.app.clone();
                                if let Some(dock) = ws.dock_mut() {
                                    match commands::app_set_terminal_command_history(
                                        app,
                                        dock.profile.clone(),
                                        vec![],
                                    ) {
                                        Ok(()) => dock.history.clear(),
                                        Err(e) => ws.show_error(e.to_string(), cx),
                                    }
                                    cx.notify();
                                }
                            })),
                    ),
            )
            .child(Input::new(&dock.filter).aria_label(tr(
                zh,
                "搜索历史命令",
                "Search command history",
            )))
    }

    pub(super) fn options_panel(&self, dock: &Dock, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let mut panel = panel_shell(p).w(unit(320.)).gap(unit(8.)).px(unit(12.));
        let targets = self
            .sessions
            .tabs
            .iter()
            .filter(|t| t["sessionType"] == "ssh" && t["status"] == "connected")
            .collect::<Vec<_>>();
        let index = self.sessions.selected() + 1;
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
                    format!("全部会话（{}）", targets.len())
                } else {
                    format!("All Sessions ({})", targets.len())
                },
            ),
            (
                Scope::Selected,
                tr(zh, "指定会话", "Selected Sessions").to_owned(),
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
            .dropdown_menu(move |mut menu, _, _| {
                for (scope, name) in &names {
                    let scope = *scope;
                    let owner = owner.clone();
                    menu = menu.item(
                        PopupMenuItem::new(name.clone())
                            .checked(scope == active)
                            .on_click(move |_, _, cx| {
                                let _ = owner.update(cx, |ws, cx| {
                                    if let Some(dock) = ws.dock_mut() {
                                        dock.scope = scope;
                                        cx.notify();
                                    }
                                });
                            }),
                    );
                }
                menu
            });
        let toggle = |clear: bool| {
            cx.listener(move |ws, _, _, cx| {
                let app = ws.store.app.clone();
                if let Some(dock) = ws.dock_mut() {
                    if clear {
                        dock.clear = !dock.clear;
                    } else {
                        dock.remember = !dock.remember;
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
        panel = panel
            .child(
                option(
                    "dock-clear",
                    tr(zh, "发送后清空", "Clear after send"),
                    dock.clear,
                    p,
                    cx,
                )
                .on_click(toggle(true)),
            )
            .child(
                div()
                    .flex()
                    .gap(unit(8.))
                    .items_center()
                    .text_color(p.faint)
                    .child(tr(zh, "发送目标", "Send to"))
                    .child(picker),
            );
        if dock.scope == Scope::Selected {
            let mut list = div()
                .id("dock-targets")
                .max_h(unit(100.))
                .overflow_y_scroll();
            for tab in targets {
                let Some(id) = tab["id"].as_str().map(str::to_owned) else {
                    continue;
                };
                let checked = dock.selection.contains(&id);
                list = list.child(
                    option(
                        format!("dock-target-{id}"),
                        tab["title"].as_str().unwrap_or_default(),
                        checked,
                        p,
                        cx,
                    )
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if let Some(dock) = ws.dock_mut() {
                            if checked {
                                dock.selection.retain(|v| *v != id);
                            } else {
                                dock.selection.push(id.clone());
                            }
                            cx.notify();
                        }
                    })),
                );
            }
            panel = panel.child(list);
        }
        panel.child(
            option(
                "dock-remember",
                tr(zh, "记住发送目标", "Remember selection"),
                dock.remember,
                p,
                cx,
            )
            .h(unit(14.))
            .on_click(toggle(false)),
        )
    }
}
fn panel_shell(p: Palette) -> Div {
    div()
        .absolute()
        .right_0()
        .bottom(unit(37.))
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

fn option(
    key: impl Into<gpui_kit::ElementId>,
    label: &str,
    selected: bool,
    p: Palette,
    cx: &App,
) -> Button {
    Button::new(key)
        .custom(
            ButtonCustomVariant::new(cx)
                .foreground(p.text)
                .hover(p.hover),
        )
        .h(unit(24.))
        .w_full()
        .px_0()
        .aria_selected(selected)
        .child(
            div()
                .flex()
                .items_center()
                .w_full()
                .gap(unit(8.))
                .child(
                    div()
                        .size(unit(13.))
                        .flex_none()
                        .rounded_full()
                        .border_1()
                        .border_color(if selected {
                            p.highlight
                        } else {
                            p.border_default
                        })
                        .flex()
                        .justify_center()
                        .items_center()
                        .when(selected, |d| {
                            d.child(div().size(unit(7.)).bg(p.highlight).rounded_full())
                        }),
                )
                .child(
                    div()
                        .text_size(crate::ui::text(11.))
                        .truncate()
                        .child(label.to_owned()),
                ),
        )
}
