use crate::{Workspace, tr};
use gpui_kit::{App, Entity};
#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
pub use linux::*;
#[cfg(not(target_os = "linux"))]
mod native;
#[cfg(not(target_os = "linux"))]
pub use native::*;

fn labels(zh: bool) -> [(&'static str, &'static str); 5] {
    [
        ("show", tr(zh, "显示主窗口", "Show Main Window")),
        ("connections", tr(zh, "连接管理器", "Connection Manager")),
        ("commands", tr(zh, "命令管理器", "Command Manager")),
        ("quit", tr(zh, "退出 FileTerm", "Quit FileTerm")),
        ("force", tr(zh, "强制退出 FileTerm", "Force Quit FileTerm")),
    ]
}

fn manager_page(action: &str, locked: bool) -> Option<crate::Page> {
    match action {
        "connections" if !locked => Some(crate::Page::Connections),
        "commands" if !locked => Some(crate::Page::Commands),
        _ => None,
    }
}

fn listen(
    view: &Entity<Workspace>,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<String>,
    cx: &mut App,
) {
    let main = view.read(cx).main_window;
    let view = view.downgrade();
    cx.spawn(async move |cx| {
        while let Some(action) = rx.recv().await {
            if main
                .update(cx, |_, w, cx| {
                    if before_action(&action, w, cx) {
                        return;
                    }
                    let _ = view.update(cx, |ws, cx| {
                        if let Some(page) = manager_page(&action, ws.store.locked) {
                            ws.open_manager_window(page, w, cx);
                            return;
                        }
                        match action.as_str() {
                            "quit" => ws.request_close(true, w, cx),
                            "force" => {
                                restore(w, cx);
                                if ws.allow_main_close(cx) {
                                    ws.save_geometry(w);
                                    w.remove_window();
                                }
                            }
                            "show" | "toggle" | "connections" | "commands" => restore(w, cx),
                            _ => {}
                        }
                    });
                })
                .is_err()
            {
                break;
            }
        }
    })
    .detach();
}

#[test]
fn tray_managers_only_open_when_unlocked() {
    for (action, page) in [
        ("connections", crate::Page::Connections),
        ("commands", crate::Page::Commands),
    ] {
        assert_eq!(manager_page(action, false), Some(page));
        assert_eq!(manager_page(action, true), None);
    }
    assert_eq!(manager_page("show", false), None);
}
