use super::*;
use gpui_kit::{AnyWindowHandle, AsyncApp, Entity, ScrollDelta, ScrollEvent, point};

fn scroll_to(w: &mut Window, cx: &mut App, id: &str) {
    w.render_frame(cx);
    let y = w.find(id.to_owned()).bounds().top();
    w.dispatch_event(
        ScrollEvent {
            position: point(px(820.), px(450.)),
            delta: ScrollDelta::Pixels(point(px(0.), px(230.) - y)),
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
}

pub(super) async fn record(
    window: AnyWindowHandle,
    view: &Entity<Workspace>,
    cx: &mut AsyncApp,
    shot: &mut impl FnMut(&str, &mut Window, &mut App),
) {
    let settle = Duration::from_millis(365);
    window
        .update(cx, |_, w, cx| {
            w.resize(size(px(1280.), px(808.)));
            view.update(cx, |s, cx| {
                s.set_preference(
                    json!({
                        "workspaceMode": "standard",
                        "compactTabBar": true,
                        "filePanelRememberRatio": false
                    }),
                    w,
                    cx,
                );
            });
            connected_workspace(view, w, cx);
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    for name in [
        "custom-terminal",
        "custom-scope",
        "custom-search",
        "custom-transfer",
    ] {
        window
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                match name {
                    "custom-scope" => {
                        w.click("dock-options", cx);
                        w.render_frame(cx);
                        w.click("dock-scope", cx);
                    }
                    "custom-search" => {
                        w.press("escape", cx);
                        w.render_frame(cx);
                        w.click("terminal-area", cx);
                        w.render_frame(cx);
                        view.update(cx, |ws, cx| ws.terminal_find(w, cx));
                    }
                    "custom-transfer" => {
                        w.press("escape", cx);
                        view.update(cx, |ws, cx| {
                            ws.sessions.active = None;
                            ws.sessions.select_local(Page::Transfers);
                            ws.page = Page::Transfers;
                            cx.notify();
                        });
                    }
                    _ => {}
                }
            })
            .unwrap();
        cx.background_executor().timer(settle).await;
        window.update(cx, |_, w, cx| shot(name, w, cx)).unwrap();
    }
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |ws, cx| ws.desktop_fixture("rdp", w, cx))
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    for button in [
        "desktop-display",
        "desktop-type-text",
        "desktop-clipboard",
        "desktop-audio",
        "desktop-shares",
        "desktop-stats",
        "desktop-settings",
    ] {
        window
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                w.click(button, cx);
                w.render_frame(cx);
            })
            .unwrap();
        cx.background_executor().timer(settle).await;
        window
            .update(cx, |_, w, cx| {
                shot(&format!("custom-{button}"), w, cx);
                w.click(button, cx);
                w.render_frame(cx);
            })
            .unwrap();
    }
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(Page::Connections, cx);
                ws.edit_profile(None, false, w, cx);
            })
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    let editor = cx.update(|cx| view.read(cx).editor_window.unwrap());
    editor
        .update(cx, |_, w, _| w.resize(size(px(900.), px(920.))))
        .unwrap();
    cx.background_executor().timer(settle).await;
    editor
        .update(cx, |_, w, cx| {
            w.render_frame(cx);
            w.click("editor-input-tags", cx);
            w.input("demo,lab,", cx);
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    editor
        .update(cx, |_, w, cx| {
            shot("custom-tags", w, cx);
            w.click("editor-section-reliability", cx);
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    editor
        .update(cx, |_, w, cx| {
            shot("custom-reconnect", w, cx);
            view.update(cx, |s, cx| s.close_editor(w, cx));
        })
        .unwrap();
    window
        .update(cx, |_, w, cx| {
            view.update(cx, |ws, cx| ws.open_settings_window(w, cx))
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    let settings = cx.update(|cx| {
        view.read(cx)
            .forms
            .iter()
            .find(|f| f.kind == "settings")
            .unwrap()
            .handle
            .unwrap()
    });
    settings
        .update(cx, |_, w, _| w.resize(size(px(1160.), px(850.))))
        .unwrap();
    cx.background_executor().timer(settle).await;
    settings
        .update(cx, |_, w, cx| scroll_to(w, cx, "appearance-advanced"))
        .unwrap();
    cx.background_executor().timer(settle).await;
    settings
        .update(cx, |_, w, cx| w.click("appearance-advanced", cx))
        .unwrap();
    cx.background_executor().timer(settle).await;
    settings
        .update(cx, |_, w, cx| {
            shot("custom-color", w, cx);
            w.click("settings-workspace", cx);
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    settings
        .update(cx, |_, w, cx| {
            shot("custom-mode", w, cx);
            w.click("settings-agent", cx);
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    settings
        .update(cx, |_, w, cx| {
            shot("custom-policy", w, cx);
            w.click("settings-security", cx);
            view.update(cx, |ws, cx| {
                ws.settings.preview_tab("security", &server::fixture_data());
                cx.notify();
            });
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    settings
        .update(cx, |_, w, cx| w.click("preview-security", cx))
        .unwrap();
    cx.background_executor().timer(settle).await;
    settings
        .update(cx, |_, w, cx| {
            shot("custom-lock", w, cx);
            w.click("preview-close", cx);
            view.update(cx, |s, cx| s.close_form(w, cx));
        })
        .unwrap();
}
