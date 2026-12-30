//! Optional WebKitGTK preference. GPUI has no WebKit renderer of its own.
//! The host must opt in with the same machine-local configure operation as Tauri.
use super::{controls::*, *};
use crate::ui::PanelButton as _;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Mode {
    Auto,
    Shm,
    Compatibility,
}

pub(crate) struct LinuxRendering(pub fn(Option<Mode>) -> Result<Mode, String>);
impl Global for LinuxRendering {}

#[derive(Default)]
pub(super) struct State {
    mode: Option<Mode>,
    failed: bool,
    busy: bool,
}

impl State {
    pub(super) fn leave(&mut self) {
        // An old write must finish before this window reads the preference again.
        self.mode = None;
        self.failed = false;
    }
}

impl Workspace {
    fn linux_request(
        &mut self,
        generation: u64,
        change: Option<Mode>,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(call) = cx.try_global::<LinuxRendering>().map(|host| host.0) else {
            return false;
        };
        let state = &self.settings.linux;
        if !self.settings_current(generation)
            || self.settings.tab != "interface"
            || state.busy
            || change.is_some() != state.mode.is_some()
            || change.is_some() && change == state.mode
        {
            return false;
        }
        self.settings.linux.busy = true;
        self.settings.linux.failed = false;
        let job = cx.background_executor().spawn(async move { call(change) });
        cx.spawn(async move |view, cx| {
            let result = job.await;
            let _ = view.update(cx, |ws, cx| {
                ws.settings.linux.busy = false;
                if ws.settings_current(generation) && ws.settings.tab == "interface" {
                    match result {
                        Ok(mode) => ws.settings.linux.mode = Some(mode),
                        Err(_) => ws.settings.linux.failed = true,
                    }
                }
                cx.notify();
            });
        })
        .detach();
        true
    }

    pub(super) fn with_linux_mode(&mut self, panel: Div, cx: &mut Context<Self>) -> Div {
        if cx.try_global::<LinuxRendering>().is_none() {
            return panel;
        }
        let generation = self.settings.generation;
        if self.settings.linux.mode.is_none() && !self.settings.linux.failed {
            self.linux_request(generation, None, cx);
        }
        let zh = self.zh;
        let p = self.palette;
        let state = &self.settings.linux;
        let disabled = state.busy || state.mode.is_none();
        let title = tr(zh, "Linux 渲染模式", "Linux rendering mode");
        let choices = [
            (
                Mode::Auto,
                tr(zh, "自动（默认）", "Automatic (default)"),
                tr(
                    zh,
                    "由 WebKitGTK 选择渲染方式。",
                    "Let WebKitGTK choose how to render.",
                ),
            ),
            (
                Mode::Shm,
                tr(zh, "共享内存（SHM）", "Shared memory (SHM)"),
                tr(
                    zh,
                    "通过共享内存传递画面，仍使用 DMA-BUF 渲染器。如果仍会卡死，请选择兼容模式。",
                    "Use shared memory with the DMA-BUF renderer. If freezes persist, select compatibility mode.",
                ),
            ),
            (
                Mode::Compatibility,
                tr(zh, "兼容模式", "Compatibility mode"),
                tr(
                    zh,
                    "禁用 DMA-BUF 渲染器。菜单、主题切换或窗口缩放卡死时可尝试，滚动和动画可能变慢。",
                    "Disable the DMA-BUF renderer if menus, theme changes or resizing freeze the window. Scrolling and animations may slow down.",
                ),
            ),
        ];
        let list = radio_options(
            p,
            "linux-rendering",
            choices,
            state.mode,
            disabled,
            cx.listener(move |ws, mode: &Mode, _, cx| {
                if ws.linux_request(generation, Some(*mode), cx) {
                    cx.notify();
                }
            }),
        );
        panel.child(section(p, title)
            .child(hint(p, tr(zh, "完全退出 FileTerm（包括托盘）后重启生效。检测到持续卡死且退出前未恢复时，下次启动将改用兼容模式。设置仅保存在本机，手动设置的渲染环境变量优先。", "Quit FileTerm completely, including the tray, then reopen it. After a detected freeze that lasts until exit, FileTerm switches to compatibility mode on the next launch. Settings stay on this device. Explicit rendering environment variables take priority.")))
            .child(list)
            .when(state.failed, |d| d.child(hint(p, tr(zh, "无法读取或保存渲染设置，请检查本机配置目录权限。", "Could not read or save rendering settings. Check the permissions on your local configuration directory.")).text_color(p.danger))
                .when(state.mode.is_none(), |d| d.child(p.action_button("retry-linux-mode")
                    .panel_label(tr(zh, "重试", "Retry"))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.linux_request(generation, None, cx) { cx.notify(); }
                    }))))))
    }
}

#[cfg(test)]
mod tests {
    use super::{LinuxRendering, Mode, Page};
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn linux_mode_requires_host_serializes_writes_and_reloads_on_reentry(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (owner, cx, root) = crate::visual::open_workspace(cx);
        let generation = cx.update(|w, cx| {
            owner.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                assert!(!ws.linux_request(ws.settings.generation, None, cx));
            });
            w.render_frame(cx);
            cx.set_global(LinuxRendering(|_| Err("synthetic read failure".into())));
            w.render_frame(cx);
            owner.update(cx, |ws, cx| {
                let generation = ws.settings.generation;
                if !ws.settings.linux.busy {
                    assert!(ws.linux_request(generation, None, cx));
                }
                assert!(!ws.linux_request(generation, Some(Mode::Shm), cx));
                generation
            })
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            cx.set_global(LinuxRendering(|next| match next {
                None => Ok(Mode::Auto),
                Some(Mode::Compatibility) => Err("synthetic write failure".into()),
                Some(mode) => Ok(mode),
            }));
            owner.update(cx, |ws, cx| {
                assert!(ws.settings.linux.failed);
                assert!(!ws.linux_request(generation, Some(Mode::Shm), cx));
                assert!(ws.linux_request(generation, None, cx));
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            owner.update(cx, |ws, cx| {
                assert_eq!(ws.settings.linux.mode, Some(Mode::Auto));
                assert!(!ws.linux_request(generation, Some(Mode::Auto), cx));
                assert!(ws.linux_request(generation, Some(Mode::Compatibility), cx));
                assert!(!ws.linux_request(generation, Some(Mode::Shm), cx));
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            owner.update(cx, |ws, cx| {
                assert!(ws.settings.linux.failed);
                assert_eq!(ws.settings.linux.mode, Some(Mode::Auto));
                assert!(ws.linux_request(generation, Some(Mode::Shm), cx));
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            owner.update(cx, |ws, cx| {
                assert!(!ws.settings.linux.failed);
                assert_eq!(ws.settings.linux.mode, Some(Mode::Shm));
                assert!(ws.linux_request(generation, Some(Mode::Compatibility), cx));
                ws.settings.select("terminal");
                ws.settings.select("interface");
                assert!(!ws.linux_request(ws.settings.generation, None, cx));
                cx.notify();
            })
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            owner.update(cx, |ws, cx| {
                assert!(!ws.settings.linux.failed);
                assert!(!ws.linux_request(generation, Some(Mode::Compatibility), cx));
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            assert_eq!(owner.read(cx).settings.linux.mode, Some(Mode::Auto));
        });
        crate::settings::tests::cleanup(root);
    }
}
