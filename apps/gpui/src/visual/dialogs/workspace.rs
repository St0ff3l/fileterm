use super::*;
use gpui_kit::{AnyWindowHandle, AsyncApp, Entity};
use serde_json::Value;

// Compare the session below the tab strip and above the transfer strip. The
// adjacent native tool window is captured separately, at the same DPI.
pub(super) fn save_region(
    name: &str,
    img: &image::RgbaImage,
    file: &std::path::Path,
    w: &mut Window,
) {
    let px = |n: f32| (n * w.scale_factor()).round() as u32;
    let top = px(64.);
    let height = img.height() - top - px(24.);
    let main = image::imageops::crop_imm(img, 0, top, img.width(), height).to_image();
    if name != "workspace-ai" {
        main.save(file).unwrap();
        return;
    }
    let host = image::open(file.with_file_name("tools-services.png"))
        .unwrap()
        .into_rgba8();
    let mut combined = image::RgbaImage::new(img.width() + px(8.) + host.width(), height);
    image::imageops::replace(&mut combined, &main, 0, 0);
    image::imageops::replace(
        &mut combined,
        &host,
        (img.width() + px(8.)) as i64,
        -(top as i64),
    );
    combined.save(file).unwrap();
}

fn snapshot(name: &str) -> Value {
    let mut data: Value = serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
    let root = "terminal-demo";
    data["sessions"][root]["aiSessionRevision"] = "region-preview".into();
    if name == "workspace-connecting" {
        data["tabs"][0]["status"] = "connecting".into();
        let session = &mut data["sessions"][root];
        session["connected"] = false.into();
        session["systemMetrics"] = Value::Null;
        session["remoteFiles"] = json!([]);
        session["terminalTranscript"] = "连接主机...\r\n".into();
    }
    let regions: Value = serde_json::from_str(include_str!("../workspace_regions.json")).unwrap();
    if name == "workspace-sftp" {
        data["sessions"][root]["remoteCapabilities"]
            .as_object_mut()
            .unwrap()
            .extend(regions["sftp"].as_object().unwrap().clone());
    }
    if name == "workspace-process-tip" {
        data["sessions"][root]["systemMetrics"]["topProcesses"][0]["command"] =
            regions["longCommand"].clone();
    }
    if matches!(name, "workspace-split" | "workspace-nested") {
        let nested = name == "workspace-nested";
        for id in if nested {
            &["right", "bottom"][..]
        } else {
            &["right"][..]
        } {
            let mut tab = data["tabs"][0].clone();
            tab["id"] = json!(id);
            tab["paneRootTabId"] = root.into();
            data["tabs"].as_array_mut().unwrap().push(tab);
            let mut child = data["sessions"][root].clone();
            child["aiSessionRevision"] = json!(id);
            child["terminalTranscript"] = format!("demo@dev-server:{id}$ ").into();
            data["sessions"][*id] = child;
        }
        data["tabs"][0]["paneRoot"] = regions[if nested { "nested" } else { "pair" }].clone();
        data["activePaneTabIdByRoot"][root] = "right".into();
    }
    data
}

pub(super) async fn record(
    window: AnyWindowHandle,
    view: &Entity<Workspace>,
    cx: &mut AsyncApp,
    shot: &mut impl FnMut(&str, &mut Window, &mut App),
) {
    let settle = Duration::from_millis(400);
    window
        .update(cx, |_, w, cx| {
            w.resize(size(px(1280.), px(808.)));
            view.update(cx, |ws, cx| {
                // The preceding batch and file previews change the mode and save a dragged divider.
                ws.set_preference(json!({"workspaceMode":"standard","compactTabBar":true,"filePanelRememberRatio":false}), w, cx);
                ws.sessions.clear_copilot();
                ws.sessions.inspector = None;
            });
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    for name in [
        "workspace-connecting",
        "workspace-ready",
        "workspace-path-focus",
        "workspace-filter-focus",
        "workspace-sftp",
        "workspace-file-mode",
        "workspace-file-menu",
        "workspace-send-scope",
        "workspace-send-selected",
        "workspace-process-tip",
        "workspace-compact",
        "workspace-split",
        "workspace-nested",
        "workspace-ai",
    ] {
        window
            .update(cx, |_, w, cx| {
                view.update(cx, |ws, cx| {
                    let mut snapshot = snapshot(name);
                    let rev = ws.sessions.snapshot["workspaceRevision"]
                        .as_u64()
                        .unwrap_or(200);
                    ws.sessions.apply(
                        json!({"workspaceRevision":rev+1,"tabs":[],"sessions":{}}),
                        cx,
                    );
                    snapshot["workspaceRevision"] = json!(rev + 2);
                    ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
                    ws.sessions.apply(snapshot, cx);
                    ws.sessions.active = Some("terminal-demo".into());
                    ws.sessions.sidebar_collapsed = name == "workspace-compact";
                    ws.sessions.focus.focus(w, cx);
                    cx.notify();
                });
                w.render_frame(cx);
                if w.try_find("file-tab-files").is_some() {
                    w.click("file-tab-files", cx);
                }
                if name.starts_with("workspace-send-") {
                    w.click("file-tab-commands", cx);
                }
                if name == "workspace-ai" {
                    w.click("material-auto_awesome", cx);
                    w.render_frame(cx);
                    w.click("app-server", cx);
                }
            })
            .unwrap();
        cx.background_executor().timer(settle).await;
        window
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                match name {
                    "workspace-path-focus" => w.click("local-path", cx),
                    "workspace-filter-focus" => w.click("remote-filter", cx),
                    "workspace-sftp" => {
                        let files = w.find("session-file-region").bounds();
                        let from = gpui_kit::point(files.center().x, files.top());
                        w.drag(from, gpui_kit::point(from.x, files.bottom() - px(320.)), cx);
                        w.render_frame(cx);
                        w.click("remote-capabilities", cx);
                    }
                    "workspace-file-mode" => w.click("file-pane-mode", cx),
                    "workspace-file-menu" => w.right_click(("remote-item", 0usize), cx),
                    "workspace-process-tip" => w.hover(("process-command", 0usize), cx),
                    "workspace-send-scope" | "workspace-send-selected" => {
                        w.click(("cmd-folder", 0usize), cx);
                        w.render_frame(cx);
                        w.click("cmd-targets", cx);
                        w.render_frame(cx);
                        if name == "workspace-send-selected" {
                            w.click("cmd-choose", cx);
                            w.render_frame(cx);
                            w.click("cmd-select-all-targets", cx);
                        }
                    }
                    _ => {}
                }
            })
            .unwrap();
        cx.background_executor()
            .timer(if name == "workspace-process-tip" {
                Duration::from_millis(1000)
            } else {
                Duration::from_millis(180)
            })
            .await;
        window
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                match name {
                    "workspace-sftp" => {
                        assert!(
                            w.find("capability-body").bounds().top()
                                >= w.find("remote-capabilities").bounds().bottom()
                        );
                    }
                    "workspace-file-mode" => {
                        w.find("dropdown-checked");
                    }
                    "workspace-file-menu" => {
                        w.find("popup-menu");
                    }
                    "workspace-send-scope" => {
                        assert!(
                            w.find("cmd-choose").bounds().bottom()
                                < w.find("cmd-targets").bounds().top()
                        );
                    }
                    "workspace-send-selected" => {
                        w.find("cmd-remember-targets");
                    }
                    _ => {}
                }
                let terminal = w.find("terminal-area").bounds();
                let files = w.find("session-file-region").bounds();
                assert_eq!(terminal.left(), files.left());
                assert_eq!(terminal.right(), files.right());
                assert!((terminal.bottom() - files.top()).abs() <= px(1.));
                assert_eq!(
                    terminal.left(),
                    px(if name == "workspace-compact" {
                        44.
                    } else {
                        220.
                    })
                );
                if name == "workspace-ready" {
                    assert!(terminal.size.height > px(500.));
                }
                if name == "workspace-nested" {
                    let upper = w.find("pane-right").bounds();
                    let lower = w.find("pane-bottom").bounds();
                    assert_eq!(upper.left(), lower.left());
                    assert!((upper.size.height - lower.size.height).abs() <= px(1.));
                    assert!((lower.bottom() - terminal.bottom()).abs() <= px(1.));
                }
                assert_eq!(
                    w.try_find("workspace-loading").is_some(),
                    name == "workspace-connecting"
                );
                if name != "workspace-ai" {
                    shot(name, w, cx);
                    if matches!(
                        name,
                        "workspace-file-mode"
                            | "workspace-file-menu"
                            | "workspace-sftp"
                            | "workspace-send-scope"
                            | "workspace-send-selected"
                    ) {
                        w.press("escape", cx);
                        w.render_frame(cx);
                    }
                } else {
                    Workspace::preview_composer(view, cx);
                    Workspace::preview_conversation(view, false, cx);
                }
            })
            .unwrap();
    }
    let child = cx.update(|cx| {
        view.read(cx)
            .forms
            .iter()
            .find(|f| f.kind == "host-tools")
            .unwrap()
            .handle
            .unwrap()
    });
    child
        .update(cx, |_, w, _| w.resize(size(px(320.), px(808.))))
        .unwrap();
    cx.background_executor().timer(settle).await;
    for (i, module) in ["services", "containers", "processes", "tmux"]
        .iter()
        .enumerate()
    {
        child
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                w.click(("host-module", i), cx);
                w.render_frame(cx);
                assert_eq!(w.find(("host-module", i)).selected(), Some(true));
                w.find(("host-tool-row", 1usize));
                if *module == "processes" {
                    let first = w.find(("host-tool-row", 0usize)).bounds();
                    let tabs = w.find(("host-module", i)).bounds();
                    assert!(
                        first.top() - tabs.bottom() < px(110.),
                        "unexpected gap after process sort"
                    );
                }
                shot(&format!("tools-{module}"), w, cx);
                w.click(("host-tool-row", 0usize), cx);
                w.render_frame(cx);
                shot(&format!("tools-{module}-detail"), w, cx);
                if i == 1 {
                    w.click("host-logs", cx);
                    w.render_frame(cx);
                    w.find("host-detail-text");
                    shot("tools-containers-logs", w, cx);
                }
            })
            .unwrap();
        if i == 0 {
            window
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    let ai = w.find("copilot-panel").bounds();
                    assert_eq!(ai.left(), w.find("terminal-area").bounds().right());
                    assert_eq!(ai.right(), w.bounds().size.width);
                    shot("workspace-ai", w, cx);
                })
                .unwrap();
        }
    }
    window
        .update(cx, |_, w, cx| {
            w.click("app-server", cx);
            w.render_frame(cx);
            shot("copilot-chat", w, cx);
            w.click("chat-history", cx);
            Workspace::preview_conversation(view, true, cx);
            w.render_frame(cx);
            shot("copilot-history", w, cx);
            w.click("delete-chat-demo", cx);
        })
        .unwrap();
    cx.background_executor().timer(settle).await;
    window
        .update(cx, |_, w, cx| {
            assert!(w.has_active_dialog(cx));
            shot("copilot-delete", w, cx);
            w.close_all_dialogs(cx);
        })
        .unwrap();
}
