#[test]
fn only_numeric_tmux_identifiers_can_be_attached() {
    for valid in ["$1", "$0", "$123"] {
        assert!(super::query::valid_tmux(valid));
    }
    for invalid in ["", "+1", "$+1", " $1", "$1\n", "$１", "$1 name", "$"] {
        assert!(!super::query::valid_tmux(invalid));
    }
}

use super::{
    Access, DetailAction, DetailOutput, Failure, List, Module, Row, Tools, actions::Authorize,
};
use crate::{Workspace, visual::open_workspace};
use gpui_kit::{App, AppContext, Entity, Window, component::WindowExt, test::TestWindowExt};
use serde_json::json;

fn synthetic(owner: &Entity<Workspace>, w: &mut Window, cx: &mut App) -> Entity<Tools> {
    owner.update(cx, |ws, cx| {
        let mut snapshot: serde_json::Value =
            serde_json::from_str(include_str!("../fixture.json")).unwrap();
        let session = &mut snapshot["sessions"]["terminal-demo"];
        session["aiSessionRevision"] = json!("first");
        session["connected"] = json!(true);
        session["capabilities"] = json!({"shellIntegration":true});
        ws.sessions.apply(snapshot, cx);
        ws.sessions.active = Some("terminal-demo".into());
        ws.sessions.host_tools_open = true;
        let weak = cx.weak_entity();
        let cache = cx.new(|_| super::state::Cache::default());
        cx.new(|cx| Tools::new(ws, weak, cache, "terminal-demo", "first", w, cx))
    })
}
fn rows(id: &str) -> List {
    List {
        rows: vec![Row {
            id: id.to_owned(),
            name: "Example".into(),
            ..Default::default()
        }],
        ..Default::default()
    }
}
#[gpui_kit::test]
fn refresh_preserves_selection_but_switching_row_and_revision_discard_detail(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        let tools = synthetic(&owner, w, cx);
        let id = "f".repeat(64);
        tools.update(cx, |t, cx| {
            t.change(Module::Containers, w, cx);
            t.loading = true;
            let mut initial = rows(&id);
            initial.rows.push(Row {
                id: "second".into(),
                ..Default::default()
            });
            t.finish(t.request, Ok(initial.clone()), cx);
            t.toggle_row(&id, cx);
            t.read_detail(&id, DetailAction::Logs, cx);
            let first = t.detail.pending.unwrap();
            t.read_detail(&id, DetailAction::Details, cx);
            assert_eq!(t.detail.pending, Some(first));
            initial.rows.reverse();
            t.loading = true;
            t.finish(t.request, Ok(initial), cx);
            assert_eq!(t.selected.as_deref(), Some(id.as_str()));
            t.toggle_row("second", cx);
            t.finish_detail(
                first,
                Ok(DetailOutput {
                    text: "stale".into(),
                    truncated: false,
                }),
                cx,
            );
            assert!(t.detail.output.text.is_empty());
            t.toggle_row(&id, cx);
            t.read_detail(&id, DetailAction::Details, cx);
        });
        owner.update(cx, |ws, _| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                json!("replaced")
        });
        tools.update(cx, |t, cx| {
            let token = t.detail.pending.unwrap();
            t.finish_detail(token, Err(Failure::Timeout), cx);
            assert!(t.detail.error.is_none());
            assert!(!t.current(cx));
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn container_authorization_is_explicit_cancellable_and_separate_from_regular_cache(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        let tools = synthetic(&owner, w, cx);
        tools.update(cx, |t, cx| {
            t.change(Module::Containers, w, cx);
            t.loading = true;
            t.finish(t.request, Ok(rows("regular")), cx);
        });
        w.render_frame(cx);
        Authorize::open(&tools, true, w, cx);
        w.render_frame(cx);
        w.find("host-sudo-password");
        w.find("常规");
        w.find("认证");
        w.click("cancel", cx);
        assert!(!tools.read(cx).access.elevated());
        let prompt = Authorize::open(&tools, true, w, cx);
        w.render_frame(cx);
        assert!(w.try_find("host-sudo-saved").is_none());
        w.click("ok", cx);
        prompt.update(cx, |s, cx| {
            s.finish(
                Access::Entered(String::new()),
                Err(Failure::Permission),
                w,
                cx,
            )
        });
        assert!(!tools.read(cx).access.elevated());
        prompt.update(cx, |s, cx| {
            s.authorize(w, cx);
            s.finish(
                Access::Entered(String::new()),
                Ok(rows("privileged")),
                w,
                cx,
            );
        });
        tools.update(cx, |t, cx| {
            assert!(t.access.elevated());
            assert_eq!(
                t.lists[Module::Containers as usize].as_ref().unwrap().rows[0].id,
                "privileged"
            );
            t.change_access(Access::User, None, w, cx);
            assert_eq!(
                t.lists[Module::Containers as usize].as_ref().unwrap().rows[0].id,
                "regular"
            );
            assert!(!t.access.elevated());
        });
        assert!(w.active_dialog(cx).is_none());
    });
    std::fs::remove_dir_all(root).unwrap();
}

pub(super) fn preview_services() -> List {
    List {
        rows: (0..40)
            .map(|i| {
                let name = format!("demo-worker-{i:02}.service");
                Row {
                    id: name.clone(),
                    name,
                    summary: if i % 3 == 0 {
                        "inactive · dead"
                    } else {
                        "active · running"
                    }
                    .into(),
                    ..Default::default()
                }
            })
            .collect(),
        ..Default::default()
    }
}

#[gpui_kit::test]
fn tmux_keeps_confirmation_until_success_and_rejects_stale_sessions(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (owner, cx, root) = open_workspace(cx);
    let tools = cx.update(|w, cx| {
        let tools = synthetic(&owner, w, cx);
        tools.update(cx, |t, cx| {
            t.change(Module::Tmux, w, cx);
            t.lists[Module::Tmux as usize] = Some(rows("$2"));
            t.toggle_row("$2", cx);
        });
        tools
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        Tools::confirm_attach(&tools, "$2".into(), true, w, cx);
        w.render_frame(cx);
        assert!(tools.read(cx).current(cx));
        assert!(w.has_active_dialog(cx));
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.click("ok", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        let ticket = tools.read(cx).detail.pending.unwrap();
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        assert_eq!(tools.read(cx).detail.pending, Some(ticket));
        tools.update(cx, |t, cx| t.finish_detail(ticket, Err(Failure::Query), cx));
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert!(w.has_active_dialog(cx));
        assert!(tools.read(cx).detail.error.is_some());
        w.click("ok", cx);
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        let ticket = tools.read(cx).detail.pending.unwrap();
        assert!(tools.read(cx).detail.error.is_none());
        tools.update(cx, |t, cx| {
            t.finish_detail(ticket, Ok(DetailOutput::default()), cx)
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(!w.has_active_dialog(cx));
        Tools::confirm_attach(&tools, "$2".into(), true, w, cx);
        w.render_frame(cx);
        owner.update(cx, |ws, _| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] =
                "replaced".into()
        });
        w.click("ok", cx);
        assert!(tools.read(cx).detail.pending.is_none());
        w.press("escape", cx);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
impl Workspace {
    pub(crate) fn fail_preview_attach(w: &mut Window, cx: &mut gpui_kit::Context<Self>) {
        let tools: Entity<Tools> = w.use_keyed_state(
            "host-tools-terminal-demo-region-preview".to_owned(),
            cx,
            |_, _| panic!("missing tmux panel"),
        );
        cx.defer(move |cx| {
            tools.update(cx, |t, cx| {
                let ticket = t.detail.pending.expect("tmux attach pending");
                t.finish_detail(ticket, Err(Failure::Query), cx);
            })
        });
    }
}
