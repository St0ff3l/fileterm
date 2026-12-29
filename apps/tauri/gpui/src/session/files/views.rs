use super::{Panel, View, tr};
use crate::Page;
use crate::ui::unit;
use fileterm_lib::commands;
use gpui_kit::{
    Context, Div,
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        scroll::ScrollableElement,
    },
    div,
    prelude::*,
};
impl Panel {
    pub(super) fn navigate(&self, page: Page, cx: &mut Context<Self>) {
        let _ = self.owner.update(cx, |ws, cx| ws.navigate(page, cx));
    }
    pub(super) fn switch(&mut self, tab: View, cx: &mut Context<Self>) {
        self.view = tab;
        self.feedback = None;
        match tab {
            View::Commands => {
                let _ = self.owner.update(cx, |ws, cx| {
                    if ws.store.locked {
                        return;
                    }
                    if let Err(e) = ws.commands.load(&ws.store) {
                        ws.show_error(e, cx);
                    }
                    self.commands = ws.commands.templates.clone();
                });
            }
            View::Tunnels => self.tunnels(None, cx),
            View::Files => {}
        }
        cx.notify();
    }

    fn tunnels(&mut self, toggle: Option<(String, bool)>, cx: &mut Context<Self>) {
        if cfg!(test) || !self.ssh || !self.can_tunnel {
            return;
        }
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !self.current(ws) {
            return;
        }
        let app = ws.store.app.clone();
        let id = self.id.clone();
        let job = ws.store.runtime.spawn(async move {
            match toggle {
                Some((rule, true)) => commands::app_start_ssh_tunnel(app, id, rule).await,
                Some((rule, false)) => commands::app_stop_ssh_tunnel(app, id, rule).await,
                None => commands::app_list_ssh_tunnels(app, id).await,
            }
        });
        cx.spawn(async move |panel, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = panel.update(cx, |panel, cx| {
                if panel.view == View::Tunnels {
                    match result {
                        Ok(items) => panel.tunnels = items,
                        Err(e) => panel.feedback = Some(Err(e)),
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn command_view(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let mut list = div().flex_1().min_h_0();
        if self.commands.is_empty() {
            list = list.child(div().p(unit(14.)).text_color(p.muted).child(tr(
                zh,
                "暂无命令",
                "No commands yet",
            )));
        }
        for (index, row) in self.commands.iter().enumerate() {
            let command = row["command"].as_str().unwrap_or_default().to_string();
            let name = row["name"].as_str().unwrap_or_default().to_string();
            let single = !command.chars().any(char::is_control) && !command.contains("{{");
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .px(unit(10.))
                    .gap(unit(10.))
                    .h(unit(30.))
                    .hover(|s| s.bg(p.hover))
                    .child(div().w(unit(170.)).truncate().child(name))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_family("JetBrains Mono")
                            .text_color(p.muted)
                            .child(command.clone()),
                    )
                    .child(
                        Button::new(("file-command", index))
                            .ghost()
                            .xsmall()
                            .label(if single {
                                tr(zh, "填入终端", "Insert in terminal")
                            } else {
                                tr(zh, "复制命令", "Copy command")
                            })
                            .on_click(cx.listener(move |panel, _, w, cx| {
                                if !single {
                                    cx.write_to_clipboard(gpui_kit::ClipboardItem::new_string(
                                        command.clone(),
                                    ));
                                    return;
                                }
                                let _ = panel.owner.update(cx, |ws, cx| {
                                    if panel.current(ws) {
                                        ws.sessions.focus.focus(w, cx);
                                        ws.terminal_input(command.clone(), true, cx);
                                    }
                                });
                            })),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .child(list.overflow_y_scrollbar())
    }
    pub(super) fn tunnel_view(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let mut list = div().flex_1().min_h_0();
        if self.tunnels.is_empty() {
            list = list.child(div().p(unit(14.)).text_color(p.muted).child(tr(
                zh,
                "暂无会话隧道",
                "No session tunnels",
            )));
        }
        for (index, tunnel) in self.tunnels.iter().enumerate() {
            let id = tunnel["id"].as_str().unwrap_or_default().to_owned();
            let running = tunnel["running"] == true || tunnel["status"] == "running";
            let label = tunnel["name"].as_str().unwrap_or(&id).to_string();
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .h(unit(30.))
                    .px(unit(10.))
                    .gap(unit(8.))
                    .child(div().size(unit(6.)).rounded_full().bg(if running {
                        p.success
                    } else {
                        p.faint
                    }))
                    .child(div().flex_1().truncate().child(label))
                    .child(
                        Button::new(("file-tunnel", index))
                            .xsmall()
                            .ghost()
                            .label(if running {
                                tr(zh, "停止", "Stop")
                            } else {
                                tr(zh, "启动", "Start")
                            })
                            .on_click(cx.listener(move |panel, _, _, cx| {
                                panel.tunnels(Some((id.clone(), !running)), cx)
                            })),
                    ),
            );
        }
        div()
            .flex()
            .flex_col()
            .min_h_0()
            .flex_1()
            .child(
                div()
                    .flex()
                    .gap(unit(8.))
                    .px(unit(8.))
                    .items_center()
                    .h(unit(28.))
                    .child(
                        Button::new("reload-tunnels")
                            .xsmall()
                            .ghost()
                            .label(tr(zh, "刷新", "Refresh"))
                            .on_click(cx.listener(|panel, _, _, cx| panel.tunnels(None, cx))),
                    )
                    .child(
                        Button::new("session-proxies")
                            .xsmall()
                            .ghost()
                            .label(tr(zh, "代理与隧道", "Proxies & tunnels"))
                            .on_click(
                                cx.listener(|panel, _, _, cx| panel.navigate(Page::Proxies, cx)),
                            ),
                    ),
            )
            .child(list.overflow_y_scrollbar())
    }
}
