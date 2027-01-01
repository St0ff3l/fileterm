use super::*;
use gpui_kit::{Entity, TestAppContext, VisualTestContext, px, size, test::TestWindowExt};
use serde_json::json;
use std::{cell::RefCell, path::PathBuf, rc::Rc};

#[test]
fn runtime_tunnels_distinguish_starting_stopped_and_ipv6() {
    let row = serde_json::json!({"id":"a","kind":"local","bindHost":"::1","bindPort":2801,"status":"starting"});
    assert!(running(&row));
    assert_eq!(name(&row), "LOCAL 2801");
    assert_eq!(endpoint(&row, "bindHost", "bindPort"), "[::1]:2801");
    assert!(!running(&serde_json::json!({"status":"stopped"})));
}

#[test]
fn masked_tunnel_errors_hide_service_details_but_preserve_field_validation() {
    let message = "cannot bind [::1]:2801";
    let mut tunnels = Tunnels {
        error: Some(Failure::Service(message.into())),
        ..Default::default()
    };
    assert_eq!(tunnels.failure(false).as_deref(), Some(message));
    tunnels.mask = true;
    assert!(!tunnels.failure(true).unwrap().contains("::1"));
    assert!(!tunnels.service_error(message, false).contains("::1"));
    tunnels.error = Some(Failure::Validation("Listen Port · 1–65535".into()));
    assert!(tunnels.failure(false).unwrap().contains("1–65535"));
}

fn open(
    cx: &mut TestAppContext,
) -> (
    Entity<Workspace>,
    Entity<Panel>,
    &mut VisualTestContext,
    PathBuf,
) {
    let (ws, cx, root) = crate::visual::open_workspace(cx);
    cx.simulate_resize(size(px(1522.), px(1040.)));
    let found = Rc::new(RefCell::new(None));
    let observer = cx.update(|_, cx| {
        let found = found.clone();
        cx.observe_new::<Panel>(move |panel, _, cx| {
            if panel.id == "terminal-demo" {
                *found.borrow_mut() = Some(cx.entity())
            }
        })
    });
    cx.update(|w, cx| {
        ws.update(cx, |ws, cx| {
            let mut snapshot: Value =
                serde_json::from_str(include_str!("../../fixture.json")).unwrap();
            snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = json!("1");
            ws.sessions.apply(snapshot, cx);
            ws.sessions.active = Some("terminal-demo".into());
            cx.notify();
        });
        w.render_frame(cx);
        w.click("file-tab-tunnels", cx);
        super::super::tests::settle_panel(w, cx);
    });
    cx.run_until_parked();
    drop(observer);
    let panel = found.borrow_mut().take().unwrap();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("tunnel-status").is_some());
        assert_eq!(panel.read(cx).tunnels.pending, Some(Action::List));
    });
    (ws, panel, cx, root)
}

fn fixture(runtime: bool, status: &str) -> Value {
    json!({"id":if runtime {"test"} else {"saved"},"name":"Demo","kind":"dynamic","bindHost":"::1",
    "bindPort":8001,"runtimeOnly":runtime,"status":status})
}
fn reply(panel: &Entity<Panel>, result: Result<Vec<Value>, String>, w: &mut Window, cx: &mut App) {
    panel.update(cx, |p, cx| {
        p.finish_tunnel(p.tunnels.generation, result, w, cx)
    });
}
fn cleanup(root: PathBuf) {
    fileterm_lib::services::logging::flush();
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn tunnel_create_validates_ports_and_retries_one_draft_without_calling_a_worker(
    cx: &mut TestAppContext,
) {
    let (_ws, panel, cx, root) = open(cx);
    cx.update(|w, cx| {
        reply(&panel, Ok(vec![]), w, cx);
        w.render_frame(cx);
        assert!(w.try_find("tunnel-empty").is_some());
        w.click("add-tunnel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        assert!(w.try_find(("tunnel-field", 3usize)).is_some());
        w.click("submit-add-tunnel", cx);
        w.render_frame(cx);
        assert!(w.try_find("tunnel-draft-error").is_some());
        assert!(panel.read(cx).tunnels.pending.is_none());
        w.click(("tunnel-field", 0usize), cx);
        w.input(" demo ", cx);
        w.click(("tunnel-field", 2usize), cx);
        w.input("8123", cx);
        w.click(("tunnel-field", 4usize), cx);
        w.input("443", cx);
        w.press("escape", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        w.click("add-tunnel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("submit-add-tunnel", cx);
        let first = panel.read(cx).tunnels.generation;
        let Some(Action::Create(rule)) = &panel.read(cx).tunnels.pending else {
            panic!("no create action")
        };
        assert_eq!(rule["bindPort"], 8123);
        assert_eq!(rule["targetPort"], 443);
        assert_eq!(rule["bindHost"], "127.0.0.1");
        assert_eq!(rule["name"], "demo");
        assert_eq!(rule["autoStart"], false);
        let original = rule.clone();
        w.render_frame(cx);
        w.press("escape", cx);
        assert!(w.has_active_dialog(cx));
        panel.update(cx, |p, cx| p.begin_tunnel(Action::List, w, cx));
        assert_eq!(panel.read(cx).tunnels.generation, first);
        reply(&panel, Err("fixture".into()), w, cx);
        w.render_frame(cx);
        assert!(w.try_find("tunnel-draft-error").is_some());
        w.click("submit-add-tunnel", cx);
        assert_eq!(
            panel.read(cx).tunnels.pending,
            Some(Action::Create(original))
        );
        panel.update(cx, |p, cx| p.finish_tunnel(first, Ok(vec![]), w, cx));
        assert!(w.has_active_dialog(cx));
        assert!(panel.read(cx).tunnels.pending.is_some());
        reply(&panel, Ok(vec![fixture(true, "running")]), w, cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert!(panel.read(cx).tunnels.draft.is_none());
        assert!(w.try_find(("delete-tunnel", 0usize)).is_some());
    });
    cleanup(root);
}

#[gpui_kit::test]
fn remote_tunnel_rejects_zero_and_abandoned_requests_cannot_close_a_new_dialog(
    cx: &mut TestAppContext,
) {
    let (_ws, panel, cx, root) = open(cx);
    cx.update(|w, cx| {
        reply(&panel, Ok(vec![]), w, cx);
        w.render_frame(cx);
        w.click("add-tunnel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("new-tunnel-kind", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.press("down", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    let abandoned = cx.update(|w, cx| {
        w.render_frame(cx);
        w.click(("tunnel-field", 2usize), cx);
        w.input("8081", cx);
        w.click(("tunnel-field", 4usize), cx);
        w.input("0", cx);
        w.click("submit-add-tunnel", cx);
        w.render_frame(cx);
        assert!(panel.read(cx).tunnels.pending.is_none());
        assert!(w.try_find("tunnel-draft-error").is_some());
        w.click(("tunnel-field", 4usize), cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        w.input("1", cx);
        w.click("submit-add-tunnel", cx);
        let Some(Action::Create(rule)) = &panel.read(cx).tunnels.pending else {
            panic!("no remote rule")
        };
        assert_eq!(rule["kind"], "remote");
        assert_eq!(rule["targetPort"], 1);
        let ticket = panel.read(cx).tunnels.generation;
        panel.update(cx, |p, cx| p.switch(View::Files, w, cx));
        ticket
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        w.click("file-tab-tunnels", cx);
        super::super::tests::settle_panel(w, cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        reply(&panel, Ok(vec![]), w, cx);
        w.render_frame(cx);
        w.click("add-tunnel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let id = w.active_dialog(cx).unwrap();
        panel.update(cx, |p, cx| {
            p.finish_tunnel(abandoned, Ok(vec![fixture(true, "running")]), w, cx)
        });
        assert_eq!(w.active_dialog(cx), Some(id));
        assert!(panel.read(cx).tunnels.rows.is_empty());
        w.click("cancel-add-tunnel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| assert!(!w.has_active_dialog(cx)));
    cleanup(root);
}

#[gpui_kit::test]
fn tunnel_kind_picker_and_enter_omit_dynamic_targets_and_enforce_port_limits(
    cx: &mut TestAppContext,
) {
    let (_ws, panel, cx, root) = open(cx);
    cx.update(|w, cx| {
        reply(&panel, Ok(vec![]), w, cx);
        w.render_frame(cx);
        w.click("create-first-tunnel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("new-tunnel-kind", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.press("down", cx);
        w.press("down", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find(("tunnel-field", 3usize)).is_none());
        assert!(w.try_find(("tunnel-field", 4usize)).is_none());
        w.click(("tunnel-field", 2usize), cx);
        w.input("65536", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(
            panel
                .read(cx)
                .tunnels
                .failure(false)
                .is_some_and(|e| e.contains("1–65535")),
            "{:?}",
            panel.read(cx).tunnels.error
        );
        assert!(panel.read(cx).tunnels.pending.is_none());
        assert!(w.try_find("tunnel-draft-error").is_some());
        w.click(("tunnel-field", 2usize), cx);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-a"
            } else {
                "ctrl-a"
            },
            cx,
        );
        w.input("65535", cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let Some(Action::Create(rule)) = &panel.read(cx).tunnels.pending else {
            panic!("no dynamic request")
        };
        assert_eq!(rule["kind"], "dynamic");
        assert_eq!(rule["bindPort"], 65535);
        assert!(rule.get("targetHost").is_none() && rule.get("targetPort").is_none());
        reply(&panel, Ok(vec![fixture(true, "running")]), w, cx);
    });
    cx.run_until_parked();
    cleanup(root);
}

#[gpui_kit::test]
fn tunnel_row_actions_require_unique_current_runtime_identity_and_confirm_removal(
    cx: &mut TestAppContext,
) {
    let (ws, panel, cx, root) = open(cx);
    cx.update(|w, cx| {
        let saved = fixture(false, "stopped");
        let row = fixture(true, "starting");
        reply(&panel, Ok(vec![row.clone(), saved.clone()]), w, cx);
        w.render_frame(cx);
        assert!(w.try_find(("delete-tunnel", 1usize)).is_none());
        assert!(
            w.find(("runtime-endpoint", 0usize))
                .label()
                .unwrap()
                .contains("SOCKS5")
        );
        panel.update(cx, |p, cx| {
            p.delete_tunnel(&saved, w, cx);
            p.begin_tunnel(Action::Delete(saved.clone()), w, cx);
            p.begin_tunnel(Action::Start(row.clone()), w, cx);
            assert!(p.tunnels.pending.is_none());
        });
        assert!(!w.has_active_dialog(cx));
        w.click(("file-tunnel", 0usize), cx);
        assert_eq!(
            panel.read(cx).tunnels.pending,
            Some(Action::Stop(row.clone()))
        );
        reply(&panel, Err("synthetic stop error".into()), w, cx);
        w.render_frame(cx);
        assert!(w.try_find("tunnel-error").is_some());
        w.click(("file-tunnel", 1usize), cx);
        assert_eq!(
            panel.read(cx).tunnels.pending,
            Some(Action::Start(saved.clone()))
        );
        reply(&panel, Ok(vec![row.clone(), row.clone()]), w, cx);
        panel.update(cx, |p, cx| {
            p.begin_tunnel(Action::Stop(row.clone()), w, cx);
            assert!(p.tunnels.pending.is_none());
        });
        w.render_frame(cx);
        w.click("reload-tunnels", cx);
        reply(&panel, Ok(vec![row, saved]), w, cx);
        ws.update(cx, |ws, cx| {
            ws.store.preferences["maskConnectionAddresses"] = true.into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(
            !w.find(("runtime-endpoint", 0usize))
                .label()
                .unwrap()
                .contains("::1")
        );
        w.click(("delete-tunnel", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("confirm-delete-tunnel").is_some());
        w.click("cancel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(panel.read(cx).tunnels.pending.is_none());
        assert_eq!(panel.read(cx).tunnels.rows.len(), 2);
        assert!(!w.has_active_dialog(cx));
        w.click(("delete-tunnel", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("ok", cx);
        assert!(matches!(
            panel.read(cx).tunnels.pending,
            Some(Action::Delete(_))
        ));
        w.render_frame(cx);
        w.press("escape", cx);
        assert!(w.has_active_dialog(cx));
        reply(&panel, Err("retry".to_owned()), w, cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        w.find("tunnel-delete-error");
        w.find("tunnel-error");
        w.click("cancel", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.find("tunnel-error");
        w.click(("delete-tunnel", 0usize), cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.try_find("tunnel-delete-error").is_none());
        w.find("tunnel-error");
        w.click("ok", cx);
        reply(&panel, Ok(vec![fixture(false, "running")]), w, cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(!w.has_active_dialog(cx));
        assert!(w.try_find(("delete-tunnel", 0usize)).is_none());
        assert_eq!(panel.read(cx).tunnels.rows.len(), 1);
    });
    cleanup(root);
}

#[gpui_kit::test]
fn tunnel_generation_expires_on_switch_reconnect_capability_loss_and_lock(cx: &mut TestAppContext) {
    let (ws, panel, cx, root) = open(cx);
    let first = cx.update(|w, cx| {
        let ticket = panel.read(cx).tunnels.generation;
        w.click("file-tab-files", cx);
        w.render_frame(cx);
        assert!(panel.read(cx).tunnels.pending.is_none());
        w.click("file-tab-tunnels", cx);
        super::super::tests::settle_panel(w, cx);
        ticket
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        panel.update(cx, |p, cx| {
            p.finish_tunnel(first, Err("gone".to_owned()), w, cx)
        });
        assert!(panel.read(cx).tunnels.error.is_none());
        assert_eq!(panel.read(cx).tunnels.pending, Some(Action::List));
        ws.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["connected"] = false.into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(!panel.read(cx).tunnels.scope_active());
        ws.update(cx, |ws, cx| {
            let session = &mut ws.sessions.snapshot["sessions"]["terminal-demo"];
            session["connected"] = true.into();
            session["aiSessionRevision"] = "2".into();
            cx.notify();
        });
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert_eq!(panel.read(cx).tunnels.pending, Some(Action::List));
        reply(&panel, Ok(vec![fixture(true, "running")]), w, cx);
        w.render_frame(cx);
        w.click("add-tunnel", cx);
        w.render_frame(cx);
        ws.update(cx, |ws, cx| {
            ws.store.locked = true;
            cx.notify();
        });
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let state = &panel.read(cx).tunnels;
        assert!(state.rows.is_empty() && state.pending.is_none() && state.draft.is_none());
        assert!(!w.has_active_dialog(cx));
        ws.update(cx, |ws, cx| {
            ws.store.locked = false;
            ws.sessions.snapshot["sessions"]["terminal-demo"]["capabilities"]["tunnels"] =
                false.into();
            cx.notify();
        });
        w.render_frame(cx);
        assert!(w.try_find("file-tab-tunnels").is_none());
    });
    cleanup(root);
}

#[cfg(target_os = "macos")]
#[test]
#[ignore = "renders runtime tunnel deletion with Metal"]
fn mac_region_previews_tunnels() {
    use crate::visual::region_previews::{capture, park_mouse, render_regions};
    render_regions(Some(|app, ws, dir| {
        let main = app.update(|cx| ws.read(cx).main_window);
        app.update_window(main, |_, w, _| w.resize(size(px(1280.), px(1000.))))
            .unwrap();
        app.simulate_window_scale_factor_change(main, 1.25);
        let found = Rc::new(RefCell::new(None));
        let observed = found.clone();
        let _watch = app.update(|cx| {
            cx.observe_new::<Panel>(move |p, _, cx| {
                if p.id == "terminal-demo" {
                    *observed.borrow_mut() = Some(cx.entity());
                }
            })
        });
        app.update_window(main, |_, w, cx| {
            ws.update(cx, |ws, cx| {
                let mut snapshot: Value =
                    serde_json::from_str(include_str!("../../fixture.json")).unwrap();
                snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = json!("1");
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some("terminal-demo".into());
                cx.notify();
            });
            w.render_frame(cx);
            w.click("file-tab-tunnels", cx);
            w.render_frame(cx);
        })
        .unwrap();
        app.advance_clock(std::time::Duration::from_millis(500));
        app.run_until_parked();
        let panel = found.borrow().clone().unwrap();
        app.update_window(main, |_, w, cx| {
            let data: Value =
                serde_json::from_str(include_str!("../../../visual/session_regions.json")).unwrap();
            reply(&panel, Ok(vec![data["tunnels"][0].clone()]), w, cx);
            w.render_frame(cx);
            w.click(("delete-tunnel", 0usize), cx);
            park_mouse(w, cx);
        })
        .unwrap();
        for state in ["confirm", "busy", "failure"] {
            app.run_until_parked();
            app.update_window(main, |_, w, cx| {
                assert_eq!(panel.read(cx).tunnels.pending.is_some(), state == "busy");
                capture(dir, &format!("session-tunnel-delete-{state}"), w, cx);
                assert_eq!(
                    w.try_find("tunnel-delete-error").is_some(),
                    state == "failure"
                );
                if state == "confirm" {
                    w.click("ok", cx);
                    park_mouse(w, cx);
                }
                if state == "busy" {
                    reply(&panel, Err("删除隧道失败，请重试。".into()), w, cx);
                }
            })
            .unwrap();
        }
    }));
}
