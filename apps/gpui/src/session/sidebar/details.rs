use super::{MonitorPage, Selection, label, model::*, row, table_row};
use crate::ui::unit;
use crate::{Workspace, chrome::HoverButton, icon, scroll, tr};
use gpui_kit::{
    BoxShadow, Context, Div, Entity, FontWeight, Role, TestSupportExt, div, prelude::*,
};
use serde_json::Value;

impl Workspace {
    pub(super) fn process_panel(
        &self,
        id: &str,
        metrics: &Value,
        state: &Entity<Selection>,
        w: &gpui_kit::Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let enabled = state.read(cx).can_open_details;
        let open = |pid| {
            cx.listener(move |ws, e: &gpui_kit::KeyDownEvent, w, cx| {
                if !e.is_held && matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    w.prevent_default();
                    cx.stop_propagation();
                    ws.show_monitor(MonitorPage::Processes, pid, w, cx);
                }
            })
        };
        let selected = state.read(cx).sort;
        let codex = text(&self.store.preferences["theme"]).starts_with("codex");
        let (active_bg, active_text) = if p.dark && !codex {
            (
                p.hover.blend(p.accent.opacity(0.33)),
                p.highlight.blend(p.muted.opacity(0.1)),
            )
        } else {
            (p.focus_ring, p.highlight)
        };
        let mut slots = row(26.)
            .id("process-tabs")
            .flex_1()
            .min_w_0()
            .p(unit(2.))
            .rounded(unit(6.))
            .bg(p.text.opacity(0.04));
        for (i, (sort, name)) in [
            (Sort::Memory, tr(zh, "内存", "Memory")),
            (Sort::Cpu, "CPU"),
            (Sort::Command, tr(zh, "命令", "Command")),
        ]
        .into_iter()
        .enumerate()
        {
            let active = selected == sort;
            let state = state.clone();
            let button = row(22.)
                .id(("process-sort", i))
                .role(Role::Button)
                .when(!state.read(cx).obscured, |d| d.tab_index(0))
                .aria_label(name)
                .aria_selected(active)
                .cursor_pointer()
                .when(i < 2, |d| d.w(unit(58.)))
                .when(i == 2, |d| d.flex_1())
                .justify_center()
                .rounded(unit(4.))
                .font_weight(FontWeight::SEMIBOLD)
                .when(!active, |d| {
                    d.hover(move |s| s.text_color(p.text).bg(p.text.opacity(0.03)))
                        .active(move |s| s.bg(p.active).text_color(p.text))
                })
                .focus_visible(move |s| {
                    s.shadow(vec![
                        BoxShadow::new(unit(0.), unit(0.), p.focus_ring).spread_radius(unit(1.)),
                    ])
                })
                .child(name)
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if ws.store.locked {
                        return;
                    }
                    state.update(cx, |s, _| s.sort = sort);
                    cx.notify();
                }));
            slots = slots.child(
                HoverButton::new(button, move |d, t| {
                    d.bg(active_bg.opacity(t))
                        .text_color(p.muted.blend(active_text.opacity(t)))
                })
                .selected_only(active),
            );
        }
        let title = label(zh, "processes");
        let header = row(26.)
            .pl(unit(6.))
            .gap(unit(4.))
            .mb(unit(3.))
            .child(slots.test_support())
            .child(
                row(24.)
                    .id("process-details")
                    .w(unit(24.))
                    .justify_center()
                    .when(enabled, |d| {
                        d.cursor_pointer().tab_index(0).on_key_down(open(None))
                    })
                    .role(Role::Button)
                    .aria_label(title)
                    .tooltip(move |w, cx| crate::ui::compact_tip(title, w, cx))
                    .hover(move |s| s.bg(p.hover))
                    .child(icon("material-open_in_new", 14., p.muted))
                    .when(enabled, |d| {
                        d.on_click(cx.listener(move |ws, _, w, cx| {
                            ws.show_monitor(MonitorPage::Processes, None, w, cx)
                        }))
                    })
                    .test_support(),
            );
        let rows = processes(metrics, selected);
        let entries = (0..rows.len().max(4)).map(|i| {
            let entry = table_row(p, i).id(("process-row", i));
            let Some(process) = rows.get(i) else {
                return entry.test_support();
            };
            let pid = process["pid"].as_u64();
            let cmd = text(&process["command"]).to_owned();
            let scroll = rows.len() > 4;
            let room =
                unit(self.session_sidebar_width() - 64. - 58. - 6. - if scroll { 10. } else { 0. });
            let clipped = crate::session::caption_width(&cmd, true, w) > room;
            let value = |field: &str| text(&process[field]).to_owned();
            entry
                .when(enabled, |d| {
                    d.cursor_pointer().tab_index(0).on_key_down(open(pid))
                })
                .role(Role::Button)
                .hover(move |s| s.bg(p.hover))
                .child(
                    div()
                        .w(unit(64.))
                        .text_center()
                        .truncate()
                        .child(value("memory")),
                )
                .child(
                    div()
                        .w(unit(58.))
                        .text_center()
                        .when(p.dark, |d| d.text_color(p.on_accent))
                        .font_weight(FontWeight::BOLD)
                        .truncate()
                        .child(cpu_text(process)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .pl(unit(6.))
                        .when(scroll, |d| d.pr(unit(10.)))
                        .truncate()
                        .child(cmd.clone())
                        .id(("process-command", i))
                        .when(clipped, |d| {
                            d.tooltip(move |w, cx| crate::ui::compact_tip(cmd.clone(), w, cx))
                        })
                        .test_support(),
                )
                .when(enabled, |d| {
                    d.on_click(cx.listener(move |ws, _, w, cx| {
                        ws.show_monitor(MonitorPage::Processes, pid, w, cx)
                    }))
                })
                .test_support()
        });
        div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .h(unit(125.))
            .child(header)
            .child(div().h(unit(96.)).overflow_hidden().child(scroll::pane(
                format!("process-list:{id}"),
                div().flex().flex_col().children(entries),
                p,
            )))
    }
}
