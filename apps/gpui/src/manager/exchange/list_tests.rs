use super::{Palette, Preview, item_label};
use gpui_kit::{px, size, test::TestWindowExt};
use serde_json::json;

fn sample() -> Preview {
    Preview {
        plan_id: Some("sample".into()),
        items: vec![
            json!({"id":"a","status":"ready","name":"Operations","host":"server.example","username":"deploy","type":"ssh","port":22,"unsupportedFields":["compression","forwardagent"]}),
            json!({"id":"b","status":"ready","name":"Duplicate","type":"rdp","sourceLabel":"desktop.json","conflictProfileId":"existing"}),
            json!({"id":"c","status":"invalid","name":"Bad port","type":"ssh","reason":"Invalid port","sourceLabel":"servers.json"}),
        ],
        selected: ["a".to_string(), "b".to_string()].into_iter().collect(),
        strategy: "skip",
        zh: false,
        masked: false,
        submitting: false,
        error: None,
    }
}

#[test]
fn import_labels_match_both_locales_and_do_not_fall_back_to_secrets() {
    let mut inputs = sample().items;
    let first = &mut inputs[0];
    first["password"] = json!("do-not-show");
    first["privateKey"] = json!("do-not-show");
    first["proxyPassword"] = json!("do-not-show");
    let normal = item_label(first, false, false);
    assert_eq!(normal.detail, "SSH · server.example:22 · deploy");
    assert_eq!(normal.status, "Ready to import");
    assert_eq!(
        normal.ignored.as_deref(),
        Some("Ignored fields: compression, forwardagent")
    );
    assert!(!normal.accessible().contains("do-not-show"));
    let hidden = item_label(first, true, true);
    assert_eq!(hidden.detail, "SSH · ••••:22");
    assert_eq!(hidden.status, "可导入");
    assert_eq!(
        hidden.ignored.as_deref(),
        Some("忽略字段：compression, forwardagent")
    );
    assert!(!hidden.accessible().contains("server.example"));
    assert!(!hidden.accessible().contains("deploy"));

    let duplicate = item_label(&inputs[1], false, true);
    assert_eq!(duplicate.detail, "RDP · desktop.json");
    assert_eq!(duplicate.status, "检测到重复项");
    assert!(duplicate.ignored.is_none());
    let hidden = item_label(&inputs[1], true, false);
    assert_eq!(hidden.status, "Duplicate detected");
    assert!(!hidden.accessible().contains("desktop.json"));
    let invalid = item_label(&inputs[2], true, false);
    assert_eq!(invalid.status, "Invalid port");
    assert!(!invalid.accessible().contains("servers.json"));
    let empty = json!({"status":"ready","id":"   ","type":"ssh","port":0});
    let missing = item_label(&empty, false, false);
    assert_eq!(missing.detail, "SSH · —");
    assert_eq!(missing.status, "Invalid configuration");
}

#[gpui_kit::test]
fn import_rows_wrap_at_six_hundred_and_lock_while_submitting(cx: &mut gpui_kit::TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_global(Palette::new("fileterm-light")));
    let (view, cx) = cx.add_window_view(|_, _| sample());
    let row = ("connection-import-item", 0usize);
    let status = ("import-status", 0usize);
    for width in [760., 600., 601.] {
        cx.simulate_resize(size(px(width), px(640.)));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let strategy = w.find("import-strategy-row").bounds();
            let field = w.find("import-strategy").bounds();
            let list = w.find("import-list").bounds();
            assert_eq!(list.top() - strategy.bottom(), px(12.));
            assert_eq!(strategy.left() - list.left(), px(20.));
            assert_eq!(list.right() - field.right(), px(20.));
            if width <= 600. {
                assert!(w.try_find(status).is_none());
                assert!(strategy.top() < field.top());
                assert_eq!(strategy.left(), field.left());
            } else {
                assert_eq!(strategy.top(), field.top());
                let state = w.find(status).bounds();
                let name = w.find(("import-name", 0usize)).bounds();
                assert_eq!(state.left() - name.right(), px(11.));
                assert!((state.size.width - name.size.width * 0.6).abs() <= px(1.));
            }
            w.find(("import-ignored", 0usize));
            assert!(w.try_find(("import-ignored", 1usize)).is_none());
            assert_eq!(w.find(row).checked(), Some(true));
            assert_eq!(
                w.find(("connection-import-item", 2usize)).disabled(),
                Some(true)
            );
            assert_eq!(
                w.find(("connection-import-item", 2usize)).checked(),
                Some(false)
            );
        });
    }
    cx.update(|w, cx| {
        w.click(("import-detail", 0usize), cx);
        w.render_frame(cx);
        assert!(!view.read(cx).selected.contains("a"));
        w.press("space", cx);
        w.render_frame(cx);
        assert!(view.read(cx).selected.contains("a"));
    });
    for (index, expected) in [(2usize, "create"), (0, "skip"), (1, "overwrite")] {
        cx.update(|w, cx| {
            w.click("import-strategy", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            w.click(("dropdown-option", index), cx);
        });
        // SelectEvent::Confirm is delivered to the subscription after update_window returns.
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(view.read(cx).strategy, expected);
            assert_eq!(view.read(cx).selected.len(), 2);
        });
    }
    cx.update(|w, cx| {
        w.render_frame(cx);
        let row_bounds = w.find(("import-row", 0usize)).bounds();
        view.update(cx, |state, cx| {
            state.submitting = true;
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find(("import-row", 0usize)).bounds(), row_bounds);
        assert_eq!(w.find(row).disabled(), Some(true));
        assert_eq!(w.find(row).checked(), Some(true));
        w.click(row, cx);
        w.click("import-strategy", cx);
        w.render_frame(cx);
        assert!(w.try_find(("dropdown-option", 0usize)).is_none());
        assert_eq!(view.read(cx).selected.len(), 2);
        assert_eq!(view.read(cx).strategy, "overwrite");
    });
}

#[gpui_kit::test]
fn long_import_plans_scroll_without_moving_the_strategy(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{ScrollDelta, div, point, prelude::*};
    struct Plan(gpui_kit::Entity<Preview>);
    impl Render for Plan {
        fn render(
            &mut self,
            _: &mut gpui_kit::Window,
            _: &mut gpui_kit::Context<Self>,
        ) -> impl IntoElement {
            div()
                .flex()
                .flex_col()
                .w_full()
                .max_h(px(360.))
                .child(self.0.clone())
        }
    }
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_global(Palette::new("fileterm-dark")));
    let (_,cx)=cx.add_window_view(|_,cx|Plan(cx.new(|_| {
        let mut plan=sample();
        plan.zh=true;
        for index in 0..32 {
            plan.items.push(json!({"id":format!("row-{index}"),"name":format!("服务器 {index}"),"host":"server.example","status":"ready","type":"ssh"}));
        }
        plan
    })));
    cx.simulate_resize(size(px(760.), px(600.)));
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.render_frame(cx);
        let strategy = w.find("import-strategy").bounds();
        let list = w.find("import-list").bounds();
        assert!(list.bottom() <= px(360.));
        assert!(list.size.height > px(120.));
        let first = w.find(("import-row", 0usize)).bounds();
        w.scroll(
            "import-list",
            ScrollDelta::Pixels(point(px(0.), px(-180.))),
            cx,
        );
        w.render_frame(cx);
        assert!(w.find(("import-row", 0usize)).bounds().top() < first.top());
        assert_eq!(w.find("import-strategy").bounds(), strategy);
    });
}
