use crate::{
    Palette, tr,
    ui::{PanelButton as _, text, unit},
};
use fileterm_lib::sessions::svn::cli;
use gpui_kit::{component::Disableable, prelude::*, *};

#[derive(IntoElement)]
pub(crate) struct Installer {
    pub runtime: tokio::runtime::Handle,
    pub palette: Palette,
    pub zh: bool,
    pub missing: bool,
}

#[derive(Default)]
struct State {
    manager: Option<&'static str>,
    busy: bool,
    result: Option<bool>,
}

impl RenderOnce for Installer {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let Self {
            runtime,
            palette: p,
            zh,
            missing,
        } = self;
        let state = w.use_state(cx, |_, cx: &mut Context<State>| {
            let task = runtime.spawn_blocking(cli::status);
            cx.spawn(async move |state, cx| {
                let manager = task.await.unwrap_or("manual");
                let _ = state.update(cx, |s, cx| {
                    s.manager = Some(manager);
                    cx.notify();
                });
            })
            .detach();
            State::default()
        });
        let s = state.read(cx);
        let base = div().text_size(text(12.)).text_color(p.muted);
        let Some(manager) = s.manager else {
            return base;
        };
        if manager == "installed" && !missing {
            return base;
        }
        if manager == "installed" || s.result == Some(true) {
            return base.child(tr(zh, "SVN 命令行工具已安装。", "SVN CLI installed."));
        }
        if manager == "manual" {
            return base.child(if cfg!(windows) {
                super::localize_connection_error("svn.exe not found.", zh)
            } else {
                tr(
                    zh,
                    "请手动安装 SVN 1.10+ 并加入 PATH。",
                    "Install SVN 1.10+ manually and add it to PATH.",
                )
                .to_owned()
            });
        }
        let busy = s.busy;
        let failed = s.result == Some(false);
        let title = tr(zh, "安装 SVN 命令行工具", "Install SVN CLI");
        let source = if manager == "WinGet" {
            "Slik SVN (WinGet)"
        } else {
            manager
        };
        base.flex()
            .items_center()
            .when_else(
                missing,
                |d| {
                    d.flex_col().child(tr(
                        zh,
                        "未找到本机 SVN 命令行工具。",
                        "The SVN CLI was not found on this computer.",
                    ))
                },
                |d| d.flex_wrap().mt(unit(4.)),
            )
            .gap(unit(8.))
            .child(
                p.action_button("svn-cli-install")
                    .compact_label(format!("{title} · {source}"))
                    .loading(busy)
                    .disabled(busy)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |s, cx| {
                            if s.busy {
                                return;
                            }
                            s.busy = true;
                            s.result = None;
                            cx.notify();
                            let task = runtime.spawn(cli::install());
                            cx.spawn(async move |state, cx| {
                                let ok = matches!(task.await, Ok(Ok(())));
                                let _ = state.update(cx, |s, cx| {
                                    s.busy = false;
                                    s.result = Some(ok);
                                    cx.notify();
                                });
                            })
                            .detach();
                        });
                    }),
            )
            .when(failed, |d| {
                d.child(
                    div()
                        .id("svn-cli-error")
                        .role(Role::Alert)
                        .text_color(p.danger)
                        .child(tr(
                            zh,
                            "安装未完成。请重试或手动安装 SVN 1.10+。",
                            "Installation did not finish. Retry or install SVN 1.10+ manually.",
                        )),
                )
            })
    }
}
