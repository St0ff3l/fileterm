use crate::{
    Palette, tr,
    ui::{PanelButton as _, button::Size, text, unit},
};
use fileterm_lib::sessions::svn::cli;
use gpui_kit::{component::Disableable, prelude::*, *};

pub(crate) fn is_missing(summary: &str) -> bool {
    static MISSING: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"(?i)^(?:command error:\s*)?svn(?:\.exe)? not found\.").unwrap()
    });
    MISSING.is_match(summary)
}

#[cfg(test)]
pub(crate) struct Preview(pub String);

#[cfg(test)]
impl Global for Preview {}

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
            #[cfg(test)]
            if let Some(preview) = cx.try_global::<Preview>() {
                return State {
                    manager: Some(if preview.0 == "manual" {
                        "manual"
                    } else {
                        "Homebrew"
                    }),
                    ..State::default()
                };
            }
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
        let base = div()
            .id("svn-cli-installer")
            .test_support()
            .text_size(text(if missing { 13. } else { 12. }))
            .text_color(p.muted);
        let Some(manager) = s.manager else {
            return base;
        };
        if manager == "installed" && !missing {
            return base;
        }
        if manager == "installed" || s.result == Some(true) {
            return base.role(Role::Status).child(tr(
                zh,
                "SVN 命令行工具已安装。",
                "SVN CLI installed.",
            ));
        }
        if manager == "manual" {
            return base.role(Role::Status).child(if cfg!(windows) {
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
                    d.flex_col()
                        .child(div().id("svn-cli-missing").role(Role::Status).child(tr(
                            zh,
                            "未找到本机 SVN 命令行工具。",
                            "The SVN CLI was not found on this computer.",
                        )))
                },
                |d| d.flex_wrap().mt(unit(4.)),
            )
            .gap(unit(8.))
            .child(
                p.action_button("svn-cli-install")
                    .border_color(p.secondary_border())
                    .h(unit(28.))
                    .px(unit(12.))
                    .gap(unit(6.))
                    .when(busy, |b| {
                        b.child(crate::motion::button_spinner(
                            p.text.opacity(crate::ui::button::DISABLED_OPACITY),
                            cx,
                        ))
                    })
                    // The workspace's .svn-empty span rule overrides the small button label.
                    .sized_label(
                        if missing { Size::Panel } else { Size::Small },
                        format!("{title} · {source}"),
                    )
                    .disabled(busy)
                    .on_click(move |_, _, cx| {
                        state.update(cx, |s, cx| {
                            if s.busy {
                                return;
                            }
                            s.busy = true;
                            s.result = None;
                            cx.notify();
                            #[cfg(test)]
                            if let Some(preview) = cx.try_global::<Preview>() {
                                s.busy = preview.0 == "busy";
                                s.result = (!s.busy).then_some(preview.0 == "ready");
                                return;
                            }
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
                        .test_support()
                        .text_size(text(12.))
                        .line_height(text(18.))
                        .max_w(unit(420.))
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
