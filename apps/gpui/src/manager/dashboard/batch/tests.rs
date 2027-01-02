use super::{Dialog, Mode};
use crate::{Page, visual::open_workspace};
use gpui_kit::{App, Entity, Window, component::WindowExt, test::TestWindowExt};
use serde_json::json;

fn dashboard(owner: &Entity<crate::Workspace>, w: &mut Window, cx: &mut App) {
    owner.update(cx,|ws,cx|{
        ws.set_preference(json!({"workspaceMode":"server-management"}),w,cx);
        ws.store.folders.clear();
        ws.store.profiles=vec![json!({"id":"a","name":"Host","type":"ssh","host":"host.example.test","username":"tester"})];
        ws.sessions.tabs=vec![json!({"id":"t","sessionType":"ssh","profileId":"a","status":"connected"})];
        ws.sessions.snapshot["sessions"]=json!({"t":{"profileId":"a","connected":true,"capabilities":{"shellIntegration":true},"aiSessionRevision":"before"}});
        ws.commands.templates=vec![json!({"id":"one","name":"Alpha","command":"demo [p#12] [p#2] [p#0] [p#2]"})];
        ws.page=Page::Overview;
        cx.notify();
    });
    w.render_frame(cx);
}
fn review(owner: &Entity<crate::Workspace>, w: &mut Window, cx: &mut App) -> Entity<Dialog> {
    owner.update(cx, |ws, cx| {
        let s = &mut ws.dashboard.batch;
        s.toggle("a", true);
        let host = super::targets::Host {
            target: s.available["a"].clone(),
            name: "Host".into(),
            address: "masked".into(),
        };
        ws.open_batch(Mode::Run(vec![host]), w, cx).unwrap()
    })
}

#[gpui_kit::test]
fn filtering_preserves_batch_selection_until_a_visible_change(cx: &mut gpui_kit::TestAppContext) {
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        dashboard(&owner, w, cx);
        owner.update(cx, |ws, cx| {
            ws.store.profiles[0]["name"] = json!("Alpha");
            ws.store.profiles[0]["tags"] = json!(["alpha"]);
            ws.store.profiles.push(json!({"id":"b","name":"Beta","type":"ssh","tags":["beta"]}));
            ws.sessions.tabs.push(json!({"id":"u","sessionType":"ssh","profileId":"b","status":"connected"}));
            ws.sessions.snapshot["sessions"]["u"] = json!({"profileId":"b","connected":true,"capabilities":{"shellIntegration":true},"aiSessionRevision":"1"});
            cx.notify();
        });
        w.render_frame(cx);
        w.click("dashboard-check-a", cx);
        w.click("dashboard-tag-card-b-0", cx);
        w.render_frame(cx);
        assert!(w.try_find("dashboard-check-a").is_none());
        assert!(owner.read(cx).dashboard.batch.checked.contains("a"));
        w.click("dashboard-tag-card-b-0", cx);
        w.render_frame(cx);
        assert_eq!(w.find("dashboard-check-a").checked(), Some(true));
        w.click("dashboard-tag-card-b-0", cx);
        w.render_frame(cx);
        w.click("dashboard-check-b", cx);
        w.click("dashboard-tag-card-b-0", cx);
        w.render_frame(cx);
        assert_eq!(w.find("dashboard-check-a").checked(), Some(false));
        assert_eq!(w.find("dashboard-check-b").checked(), Some(true));
        w.click("dashboard-check-a", cx);
        w.click("dashboard-list", cx);
        w.render_frame(cx);
        assert!(w.find("dashboard-check-a").bounds().left() < w.find(("dashboard-sort", 0usize)).bounds().left());
        w.click(("dashboard-sort", 0usize), cx);
        w.click(("dashboard-sort", 0usize), cx);
        w.render_frame(cx);
        assert!(w.find("dashboard-b").bounds().top() < w.find("dashboard-a").bounds().top());
        w.click("dashboard-batch-run", cx);
        w.render_frame(cx);
        assert!(w.find("batch-host-a").bounds().top() < w.find("batch-host-b").bounds().top());
        w.close_dialog(cx);
        owner.update(cx, |ws, cx| {
            ws.sessions.snapshot["sessions"]["u"]["connected"] = json!(false);
            cx.notify();
        });
        w.render_frame(cx);
        assert!(!owner.read(cx).dashboard.batch.checked.contains("b"));
        owner.update(cx, |ws, cx| {
            ws.store.profiles[0]["type"] = json!("ftp");
            cx.notify();
        });
        w.render_frame(cx);
        assert!(!owner.read(cx).dashboard.batch.checked.contains("a"));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn run_requires_explicit_submit_and_rechecks_selection_template_and_revision(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (owner, cx, root) = open_workspace(cx);
    let panel = cx.update(|w, cx| {
        dashboard(&owner, w, cx);
        w.click("dashboard-batch-run", cx);
        w.render_frame(cx);
        assert!(w.try_find("batch-prepare").is_some());
        w.press("escape", cx);
        w.render_frame(cx);
        assert!(w.try_find("selection-square").is_some());
        w.click("dashboard-check-a", cx);
        assert!(owner.read(cx).dashboard.batch.checked.contains("a"));
        w.render_frame(cx);
        w.click("dashboard-batch-run", cx);
        w.render_frame(cx);
        assert!(w.try_find("batch-arg-2").is_some());
        assert!(w.try_find("batch-arg-0").is_none());
        w.click("batch-cancel", cx);
        w.render_frame(cx);
        let panel = review(&owner, w, cx);
        w.render_frame(cx);
        panel.update(cx, |d, cx| {
            assert_eq!(d.params.len(), 2);
            d.params[&2].update(cx, |input, cx| input.replace_all("sample", w, cx));
        });
        panel
    });
    cx.run_until_parked();
    cx.update(|w,cx|{
        assert_eq!(panel.read(cx).args(cx)[&2],"sample");
        assert_eq!(panel.read(cx).preview(cx),"demo  sample  sample");
        assert!(panel.read(cx).pending.is_none());
        owner.update(cx,|ws,_|ws.sessions.snapshot["sessions"]["t"]["aiSessionRevision"]=json!("after"));
        panel.update(cx,|d,cx|d.start(w,cx));
        assert!(panel.read(cx).error.is_some());
        assert!(panel.read(cx).pending.is_none());
        owner.update(cx,|ws,_|{
            ws.sessions.snapshot["sessions"]["t"]["aiSessionRevision"]=json!("before");
            ws.commands.templates[0]["command"]=json!("changed");
        });
        panel.update(cx,|d,cx|d.start(w,cx));
        assert!(panel.read(cx).pending.is_none());
        owner.update(cx,|ws,_|{
            ws.commands.templates[0]["command"]=json!("demo [p#12] [p#2] [p#0] [p#2]");
            ws.dashboard.batch.toggle("a",false);
        });
        panel.update(cx,|d,cx|d.start(w,cx));
        assert!(panel.read(cx).pending.is_none());
        owner.update(cx,|ws,_|ws.dashboard.batch.toggle("a",true));
        w.render_frame(cx);
        w.click("batch-submit",cx);
        w.render_frame(cx);
        assert!(w.try_find("batch-running").is_some());
        w.press("escape",cx);
        w.render_frame(cx);
        assert!(w.try_find("batch-running").is_some());
        panel.update(cx,|d,cx|{
            let token=d.pending.unwrap();
            d.start(w,cx);
            assert_eq!(d.pending,Some(token));
            d.finish(token+1,Err("late".into()),cx);
            assert_eq!(d.pending,Some(token));
            d.finish(token,Err("fixture error".into()),cx);
            assert_eq!(d.error.as_deref(),Some("fixture error"));
            d.start(w,cx);
            d.finish(token,Err("late".into()),cx);
            d.finish(token+1,Ok(json!({"historyError":"storage","results":[{"profileId":"a","status":"timedOut","output":"partial","outputTruncated":true}]})),cx);
            assert!(d.params.is_empty() && d.run.is_some());
        });
        w.render_frame(cx);
        assert!(w.try_find("batch-submit").is_none());
        w.click(("batch-output",0usize),cx);
        w.render_frame(cx);
        assert!(w.try_find(("batch-output-body",0usize)).is_some());
        w.close_dialog(cx);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn batch_history_omits_output_checks_shape_and_discards_locked_callbacks(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|w,cx|{
        dashboard(&owner,w,cx);
        owner.update(cx,|ws,_|ws.commands.templates.clear());
        w.click("dashboard-batch-run",cx);
        w.render_frame(cx);
        assert!(w.try_find("batch-prepare").is_some());
        w.close_dialog(cx);
        let history=owner.update(cx,|ws,cx|ws.open_batch(Mode::History,w,cx).unwrap());
        w.render_frame(cx);
        assert!(w.try_find("batch-empty").is_some());
        history.update(cx,|d,cx|{
            d.finish(1,Ok(json!([])),cx);
            assert!(d.history.is_empty());
            let token=d.begin();
            d.finish(token,Ok(json!([42])),cx);
            assert!(d.error.is_some());
            let token=d.begin();
            d.finish(token,Ok(json!([{"id":"entry","templateName":"test","results":[{"name":"test","status":"error","output":"text","error":"detail"}]}])),cx);
            let row=&d.history[0]["results"][0];
            assert!(row.get("output").is_none()&&row.get("error").is_none());
        });
        w.render_frame(cx);
        assert!(w.try_find(("batch-result",0usize)).is_some());
        assert!(w.try_find(("batch-output",0usize)).is_none());
        w.close_dialog(cx);
        let late=owner.update(cx,|ws,cx|ws.open_batch(Mode::History,w,cx).unwrap());
        owner.update(cx,|ws,cx|{
            ws.store.has_lock_password=true;
            ws.lock(w,cx);
            assert!(ws.store.locked);
        });
        late.update(cx,|d,cx|{
            d.finish(1,Ok(json!([{"id":"late","results":[]}])),cx);
            assert!(d.history.is_empty()&&d.run.is_none());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(windows)]
impl crate::Workspace {
    pub(crate) fn preview_batch(owner: &Entity<Self>, name: &str, w: &mut Window, cx: &mut App) {
        if name == "batch-command" {
            owner.update(cx, |ws, _| ws.sessions.active = None);
            dashboard(owner, w, cx);
            owner.update(cx, |ws, cx| {
                ws.open_batch(
                    Mode::Prepare(
                        "连接支持命令执行的 SSH 主机后，即可勾选。",
                        Some(("a".into(), "开发主机".into())),
                    ),
                    w,
                    cx,
                )
                .unwrap()
            });
        } else {
            let dialog = owner.update(cx, |ws, cx| ws.open_batch(Mode::History, w, cx).unwrap());
            dialog.update(cx,|d,cx|{let token=d.begin();d.finish(token,Ok(json!([{"id":"demo","templateName":"docker ps","startedAt":1795228026000i64,"results":[{"name":"开发主机","status":"error","exitCode":1}]}])),cx);});
        }
    }
}

#[gpui_kit::test]
fn batch_preview_and_submit_use_the_resolved_command(cx: &mut gpui_kit::TestAppContext) {
    let (owner, cx, root) = open_workspace(cx);
    let panel = cx.update(|w, cx| {
        dashboard(&owner, w, cx);
        owner.update(cx, |ws, _| {
            ws.commands.templates[0]["command"] = json!("[p#3]")
        });
        let panel = review(&owner, w, cx);
        w.render_frame(cx);
        panel.update(cx, |dialog, cx| {
            assert_eq!(dialog.preview(cx), "");
            dialog.start(w, cx);
            assert!(dialog.pending.is_none());
            dialog.params[&3].update(cx, |input, cx| input.replace_all("$1 [p#1]", w, cx));
        });
        panel
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        panel.update(cx, |dialog, cx| {
            assert_eq!(dialog.preview(cx), "$1 [p#1]");
            assert_eq!(dialog.preview_code.read(cx).value(), "$1 [p#1]");
            dialog.start(w, cx);
            assert!(dialog.pending.is_some());
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(target_os = "macos")]
impl crate::Workspace {
    pub(crate) fn preview_batch_resolved(owner: &Entity<Self>, w: &mut Window, cx: &mut App) {
        owner.update(cx, |ws, cx| {
            ws.store.preferences["workspaceMode"] = json!("server-management");
            ws.store.folders.clear();
            ws.store.profiles = vec![json!({"id":"a","name":"Host","type":"ssh","host":"host.example.test","username":"tester"})];
            ws.sessions.tabs = vec![json!({"id":"t","sessionType":"ssh","profileId":"a","status":"connected"})];
            ws.sessions.snapshot["sessions"] = json!({"t":{"profileId":"a","connected":true,"capabilities":{"shellIntegration":true},"aiSessionRevision":"before"}});
            ws.commands.templates = vec![json!({"id":"one","name":"Example","command":"echo [p#3]|[p#1]|[p#0]|[p#3]"})];
            ws.page = Page::Overview;
            cx.notify();
        });
        w.render_frame(cx);
        let panel = review(owner, w, cx);
        panel.update(cx, |dialog, cx| {
            dialog.params[&1].update(cx, |input, cx| input.replace_all("$1 [p#3]", w, cx));
            dialog.params[&3].update(cx, |input, cx| input.replace_all("three", w, cx));
        });
    }
}

#[gpui_kit::test]
fn template_library_switches_folders_and_templates_without_losing_safety(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (owner, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        dashboard(&owner, w, cx);
        owner.update(cx, |ws, _| {
            ws.commands.folders = vec![
                json!({"id":"ops","name":"Operations","order":1}),
                json!({"id":"empty","name":"Empty","order":2}),
            ];
            ws.commands.templates = vec![
                json!({"id":"one","name":"Alpha","command":"alpha [p#1]","parentId":"ops"}),
                json!({"id":"two","name":"Beta","command":"beta [p#2]"}),
            ];
        });
        let panel = review(&owner, w, cx);
        w.render_frame(cx);
        let list = w.find("batch-library").bounds();
        let preview = w.find("batch-preview-pane").bounds();
        assert!(preview.left() >= list.right());
        assert!(w.try_find("batch-folder-all").is_some());
        assert!(w.try_find("batch-folder-ops").is_some());
        assert!(w.try_find("batch-folder-ungrouped").is_some());
        assert!(w.try_find("batch-template-one").is_some());
        assert!(w.try_find("batch-template-two").is_some());
        w.click("batch-template-two", cx);
        w.render_frame(cx);
        assert_eq!(panel.read(cx).selected, "two");
        assert!(w.try_find("batch-arg-2").is_some());
        w.click("batch-folder-ops", cx);
        w.render_frame(cx);
        assert_eq!(panel.read(cx).selected, "one");
        assert!(w.try_find("batch-template-two").is_none());
        assert!(w.try_find("batch-arg-1").is_some());
        w.click("batch-folder-empty", cx);
        w.render_frame(cx);
        assert!(panel.read(cx).selected.is_empty());
        assert!(w.try_find("batch-library-empty").is_some());
        assert_eq!(w.find("batch-submit").disabled(), Some(true));
    });
    std::fs::remove_dir_all(root).unwrap();
}
