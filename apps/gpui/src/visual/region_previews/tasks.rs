use super::*;
use crate::tabs::Tab;
use serde_json::json;

#[test]
#[ignore = "renders transfer and tool states with Metal"]
fn mac_region_previews_transfer_tools() {
    super::render_regions(Some(super::tools::capture_tools));
}

pub(super) fn capture_popovers(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    let cases: Value = serde_json::from_str(include_str!("../transfer_regions.json")).unwrap();
    for name in [
        "active",
        "busy",
        "recovery",
        "resuming",
        "history",
        "clearing",
        "warning",
        "finalizing",
        "discarding",
        "force",
    ] {
        let rows = &cases[cases[name].as_str().unwrap_or(name)];
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| ws.preview_transfer_tasks(rows.clone(), cx));
            w.render_frame(cx);
            if w.try_find("transfer-center").is_none() {
                w.click("session-transfers", cx);
                w.render_frame(cx);
            }
            w.find("transfer-center");
            match name {
                "busy" => {
                    w.click("queue-Pause-up", cx);
                    w.render_frame(cx);
                    w.click("queue-Discard-stream", cx);
                    w.render_frame(cx);
                    w.click("close-transfer-center", cx);
                    w.click("session-transfers", cx);
                }
                "resuming" => {
                    w.click("queue-Resume-resume", cx);
                    w.render_frame(cx);
                    w.click("queue-Discard-old", cx);
                }
                "history" | "clearing" => {
                    w.click("tasks-completed", cx);
                    w.render_frame(cx);
                    if name == "clearing" {
                        w.click("clear-transfer-history", cx);
                    }
                }
                "force" | "discarding" => {
                    w.click("queue-ForceDiscard-stale", cx);
                    w.render_frame(cx);
                    assert!(w.has_active_dialog(cx));
                }
                _ => {}
            }
            park_mouse(w, cx);
        })
        .unwrap();
        app.run_until_parked();
        if name == "discarding" {
            app.update_window(main, |_, w, cx| {
                w.render_frame(cx);
                w.click("ok", cx);
                park_mouse(w, cx);
            })
            .unwrap();
            app.run_until_parked();
        }
        app.advance_clock(Duration::from_millis(360));
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            let pending: &[&str] = match name {
                "busy" => &["queue-Pause-up", "queue-Discard-stream"],
                "resuming" => &[
                    "queue-Resume-resume",
                    "queue-Discard-resume",
                    "queue-Discard-old",
                ],
                "discarding" => &["queue-ForceDiscard-stale"],
                _ => &[],
            };
            if !pending.is_empty() {
                view.update(cx, |ws, cx| {
                    let mut snapshot = ws.sessions.snapshot.clone();
                    snapshot["workspaceRevision"] =
                        json!(snapshot["workspaceRevision"].as_u64().unwrap_or(0) + 1);
                    ws.sessions.apply(snapshot, cx);
                });
                w.render_frame(cx);
                for &id in pending {
                    assert_eq!(w.find(id).disabled(), Some(true), "{id}");
                }
            }
            assert_eq!(w.has_active_dialog(cx), name == "force", "{name}");
            capture(dir, &format!("tasks-{name}"), w, cx);
            if name == "force" {
                w.close_all_dialogs(cx);
            }
        })
        .unwrap();
    }
    app.update_window(main, |_, w, cx| {
        view.update(cx, |ws, cx| ws.preview_transfer_tasks(json!([]), cx));
        w.render_frame(cx);
    })
    .unwrap();
    app.run_until_parked();
}

pub(super) fn capture_strips(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let main = app.update(|cx| view.read(cx).main_window);
    for source in ["mcp", "cli"] {
        let cli = source == "cli";
        app.update_window(main, |_, w, cx| {
            view.update(cx, |ws, cx| {
                let id = "terminal-demo";
                let mut snapshot: Value =
                    serde_json::from_str(include_str!("../../session/fixture.json")).unwrap();
                snapshot["tabs"][0]["source"] = source.into();
                snapshot["tabs"][0]["status"] = if cli { "connecting" } else { "connected" }.into();
                if !cli {
                    snapshot["profiles"][0]["jumpProfileIds"] = json!(["jump"]);
                    let jump = json!({
                        "id": "jump", "name": "堡垒机", "host": "jump.example.test",
                        "port": 22, "type": "ssh"
                    });
                    snapshot["profiles"].as_array_mut().unwrap().push(jump);
                }
                ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
                ws.sessions.active = Some(id.into());
                ws.sessions.tabs = snapshot["tabs"].as_array().unwrap().clone();
                ws.sessions.order = vec![Tab::Session(id.into())];
                ws.sessions.snapshot = snapshot;
                ws.sessions.pending_opens = usize::from(cli);
                cx.notify();
            });
            w.render_frame(cx);
            if cli {
                w.hover("hide-session", cx);
                w.render_frame(cx);
            } else {
                w.find("transfer-session-jump");
                park_mouse(w, cx);
            }
        })
        .unwrap();
        if cli {
            app.advance_clock(Duration::from_millis(200));
        }
        app.update_window(main, |_, w, cx| {
            w.render_frame(cx);
            w.find("transfer-session-source");
            let b = w.find("transfer-strip").bounds();
            let image = w.render_to_image().unwrap();
            let scaled = |v| (f32::from(v) * 1.25).round() as u32;
            image::imageops::crop_imm(
                &image,
                scaled(b.left()),
                scaled(b.top()),
                scaled(b.size.width),
                scaled(b.size.height),
            )
            .to_image()
            .save(dir.join(format!("tasks-{source}.png")))
            .unwrap();
        })
        .unwrap();
    }
}

#[test]
#[ignore = "renders transfer and tool previews with Metal"]
fn mac_region_previews_transfers() {
    render_regions(Some(super::tools::capture_tools));
}
