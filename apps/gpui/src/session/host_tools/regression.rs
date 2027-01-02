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
            t.load = super::Load::Manual;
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
            t.load = super::Load::Manual;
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
    let (tools, prompt) = cx.update(|w, cx| {
        let tools = synthetic(&owner, w, cx);
        tools.update(cx, |t, cx| {
            t.change(Module::Containers, w, cx);
            t.load = super::Load::Manual;
            t.finish(t.request, Ok(rows("regular")), cx);
        });
        w.render_frame(cx);
        owner.update(cx, |ws, _| {
            ws.sessions.snapshot["sessions"]["terminal-demo"]["hasReusableSudoAuth"] = true.into();
            ws.store.profiles = vec![json!({"id":"id0","type":"ftp","hasSavedSudoPassword":true})];
        });
        assert!(!tools.read(cx).can_reuse(cx));
        owner.update(cx, |ws, _| ws.store.profiles[0]["type"] = "ssh".into());
        let saved = Authorize::open(&tools, true, w, cx);
        assert!(saved.read(cx).use_saved);
        owner.update(cx, |ws, _| ws.store.profiles.clear());
        saved.update(cx, |s, cx| s.authorize(w, cx));
        assert!(!saved.read(cx).busy);
        w.render_frame(cx);
        w.find("host-sudo-password");
        w.find("常规");
        w.find("认证");
        w.click("cancel", cx);
        assert!(!tools.read(cx).access.elevated());
        let prompt = Authorize::open(&tools, true, w, cx);
        w.render_frame(cx);
        assert!(!prompt.read(cx).use_saved);
        (tools, prompt)
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.press("enter", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(prompt.read(cx).busy);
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
            let sample = t.elevated_sample.unwrap();
            t.change(Module::Services, w, cx);
            t.change(Module::Containers, w, cx);
            assert_eq!(t.elevated_sample, Some(sample));
            t.change_access(Access::User, None, w, cx);
            assert!(t.elevated_sample.is_none());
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
    pub(crate) fn preview_tool_action(
        filter: Option<&'static str>,
        reply: Option<&'static str>,
        w: &mut Window,
        cx: &mut gpui_kit::Context<Self>,
    ) {
        let tools: Entity<Tools> = w.use_keyed_state(
            "host-tools-terminal-demo-region-preview".to_owned(),
            cx,
            |_, _| panic!("missing host tools"),
        );
        if let Some(query) = filter {
            tools
                .read(cx)
                .filter
                .clone()
                .update(cx, |s, cx| s.replace_all(query, w, cx));
            return;
        }
        cx.defer(move |cx| {
            tools.update(cx, |t, cx| {
                if let Some(state) = reply.and_then(|s| s.strip_prefix("list-")) {
                    match state {
                        "stats" => {
                            t.refresh(cx);
                            t.finish_stats(t.request, Err(Failure::Truncated), cx);
                        }
                        "missing" | "denied" => {
                            t.lists[t.module as usize] = None;
                            t.load = super::Load::Manual;
                            let failure = match (t.module, state) {
                                (Module::Tmux, _) => Failure::Tmux,
                                (_, "denied") => Failure::Permission,
                                _ => Failure::Docker,
                            };
                            t.finish(t.request, Err(failure), cx);
                        }
                        _ => panic!("Unexpected list scene"),
                    }
                    return;
                }
                let ticket = t.detail.pending.expect("host tool response pending");
                let result = match reply.unwrap() {
                    "failure" => Err(Failure::Query),
                    "empty" => Ok(DetailOutput::default()),
                    state @ ("ready" | "truncated") => Ok(DetailOutput {
                        text: super::query::preview_output("containerDetails"),
                        truncated: state == "truncated",
                    }),
                    other => panic!("unknown host response {other}"),
                };
                t.finish_detail(ticket, result, cx);
            })
        });
    }
}

#[gpui_kit::test]
fn container_search_ignores_samples_and_unmounts_hidden_details(cx: &mut gpui_kit::TestAppContext) {
    let (owner, cx, root) = open_workspace(cx);
    let (tools, id, ticket) = cx.update(|w, cx| {
        let tools = synthetic(&owner, w, cx);
        let (id, ticket) = tools.update(cx, |t, cx| {
            t.change(Module::Containers, w, cx);
            let list = super::query::preview_list(Module::Containers);
            let row = &list.rows[0];
            assert!(row.matches("alpine") && row.matches("up 3"));
            assert!(!row.matches("18 mib") && !row.matches("22kb"));
            let id = row.id.clone();
            t.lists[Module::Containers as usize] = Some(list);
            t.toggle_row(&id, cx);
            t.read_detail(&id, DetailAction::Details, cx);
            let ticket = t.detail.pending.unwrap();
            t.filter.update(cx, |f, cx| f.replace_all("18 MiB", w, cx));
            (id, ticket)
        });
        (tools, id, ticket)
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        tools.update(cx, |t, cx| {
            assert_eq!(t.selected.as_ref(), Some(&id));
            assert!(t.detail.pending.is_none());
            t.filter.update(cx, |f, cx| f.set_value("", w, cx));
            t.finish_detail(ticket, Err(Failure::Query), cx);
            assert!(t.detail.error.is_none());
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn service_refresh_keeps_rows_and_filter_resets_page(cx: &mut gpui_kit::TestAppContext) {
    let (owner, cx, root) = open_workspace(cx);
    let tools = cx.update(|w, cx| {
        let tools = synthetic(&owner, w, cx);
        tools.update(cx, |t, cx| {
            let snapshot = super::query::preview_list(Module::Services);
            t.load = super::Load::Manual;
            t.finish(t.request, Ok(snapshot.clone()), cx);
            t.toggle_row("sshd.service", cx);
            t.load = super::Load::Manual;
            t.finish(t.request, Err(Failure::Timeout), cx);
            let old = t.lists[Module::Services as usize].as_ref().unwrap();
            assert_eq!(old.error, Some(Failure::Timeout));
            assert!(old.rows[1].matches("openssh"));
            t.load = super::Load::Manual;
            t.finish(t.request, Ok(snapshot), cx);
            assert_eq!(t.selected.as_deref(), Some("sshd.service"));
            assert!(
                t.lists[Module::Services as usize]
                    .as_ref()
                    .unwrap()
                    .error
                    .is_none()
            );
            t.limit = 200;
            t.filter.update(cx, |f, cx| f.replace_all("OpenSSH", w, cx));
        });
        tools
    });
    cx.run_until_parked();
    cx.update(|_, cx| assert_eq!(tools.read(cx).limit, 100));
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn container_samples_are_independent_of_list_and_authorization(cx: &mut gpui_kit::TestAppContext) {
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        let tools = synthetic(&owner, w, cx);
        tools.update(cx, |t, cx| {
            let index = Module::Containers as usize;
            t.change(Module::Containers, w, cx);
            let list = super::query::preview_list(Module::Containers);
            let id = list.rows[0].id.clone();
            t.finish_stats(t.request, Ok(list.samples), cx);
            t.refresh(cx);
            let mut changed = rows(&id);
            changed.rows[0].summary = "restarted".into();
            t.finish(t.request, Ok(changed), cx);
            let summary = |t: &Tools| {
                let l = t.lists[index].as_ref().unwrap();
                l.summary(&l.rows[0])
            };
            assert_eq!(summary(t), "restarted · CPU 1.2% · RAM 18 MiB / 2 GiB");
            t.finish_stats(t.request, Err(Failure::Truncated), cx);
            assert_eq!(t.load, super::Load::Idle);
            assert_eq!(
                t.lists[index].as_ref().unwrap().stats_error,
                Some(Failure::Truncated)
            );
            assert!(summary(t).contains("1.2%"));
            t.refresh(cx);
            t.finish_stats(t.request, Ok(Default::default()), cx);
            assert_eq!(summary(t), "restarted");
            assert!(t.lists[index].as_ref().unwrap().stats_error.is_none());
            t.start_load(super::Load::Poll, cx);
            assert!(!t.load.visible());
            let poll = t.request;
            t.refresh(cx);
            t.refresh(cx);
            assert_eq!(t.load, super::Load::Queued);
            t.finish_stats(poll, Err(Failure::Timeout), cx);
            assert_eq!(t.load, super::Load::Manual);
            assert_eq!(t.request, poll + 1);
            assert!(t.lists[index].as_ref().unwrap().stats_error.is_none());
            let stale = t.request;
            t.change_access(Access::Saved, Some(rows(&id)), w, cx);
            t.finish_stats(stale, Err(Failure::Permission), cx);
            assert!(t.load.visible() && t.lists[index].as_ref().unwrap().stats_error.is_none());
            assert!(t.lists[index].as_ref().unwrap().samples.is_empty());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
pub(super) struct PreviewAuthorization(pub gpui_kit::WeakEntity<Authorize>);
#[cfg(target_os = "macos")]
impl gpui_kit::Global for PreviewAuthorization {}
#[cfg(target_os = "macos")]
impl Workspace {
    pub(crate) fn preview_authorization(w: &mut Window, cx: &mut App, fail: bool) -> bool {
        let prompt = cx.global::<PreviewAuthorization>().0.upgrade().unwrap();
        if fail {
            assert!(prompt.read(cx).busy);
            prompt.update(cx, |s, cx| {
                s.finish(Access::Saved, Err(Failure::RootDenied), w, cx)
            });
        }
        prompt.read(cx).use_saved
    }
}
