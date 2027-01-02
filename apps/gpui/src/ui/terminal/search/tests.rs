#[gpui_kit::test]
fn find_actions_and_delayed_miss(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    use std::time::Duration;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let field = cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            ws.active_terminal_mut()
                .unwrap()
                .process(b"\r\nUnique123 unique456 unique789");
            ws.terminal_find(w, cx);
            ws.active_terminal()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .input
                .clone()
        })
    });
    cx.update(|w, cx| field.update(cx, |s, cx| s.replace_all("unique", w, cx)));
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(
            view.read(cx)
                .active_terminal()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .results
                .len(),
            3
        );
        assert_eq!(
            w.find(("input", field.entity_id())).bounds().size.height,
            super::unit(22.)
        );
        for id in [
            "find-case",
            "find-regex",
            "app-arrow-up",
            "app-arrow-down",
            "find-submit",
        ] {
            assert_eq!(w.find(id).bounds().size.height, super::unit(22.));
        }
        assert_eq!(w.find("find-close").bounds().size.height, super::unit(24.));
        w.click("find-case", cx);
        w.render_frame(cx);
        assert_eq!(w.find("find-case").selected(), Some(true));
        assert_eq!(
            view.read(cx)
                .active_terminal()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .results
                .len(),
            2
        );
    });
    cx.simulate_keystrokes("enter");
    cx.update(|w, cx| {
        assert_eq!(
            view.read(cx)
                .active_terminal()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .current,
            1
        );
        field.update(cx, |s, cx| s.replace_all("unique[0-9]+", w, cx));
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(349));
    cx.update(|w, cx| {
        assert!(
            !view
                .read(cx)
                .active_terminal()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .miss
        );
        w.render_frame(cx);
        w.click("find-regex", cx);
    });
    cx.executor().advance_clock(Duration::from_millis(10));
    cx.run_until_parked();
    cx.update(|w, cx| {
        let search = view
            .read(cx)
            .active_terminal()
            .unwrap()
            .search
            .as_ref()
            .unwrap();
        assert_eq!(search.results.len(), 2);
        assert!(!search.miss);
        field.update(cx, |s, cx| s.replace_all("[", w, cx));
    });
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(351));
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .active_terminal()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .miss
        )
    });
    cx.simulate_keystrokes("escape");
    cx.update(|w, cx| {
        assert!(view.read(cx).active_terminal().unwrap().search.is_none());
        assert!(view.read(cx).sessions.focus.is_focused(w));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn explicit_find_reports_miss_and_enter_activates_focused_toggle(
    cx: &mut gpui_kit::TestAppContext,
) {
    use gpui_kit::test::TestWindowExt;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            ws.terminal_find(w, cx);
            let search = ws.active_terminal().unwrap().search.as_ref().unwrap();
            search
                .input
                .update(cx, |field, cx| field.replace_all("没有这个结果", w, cx));
        });
    });
    cx.run_until_parked();
    cx.update(|w, cx| w.render_frame(cx));
    cx.simulate_keystrokes("enter");
    cx.update(|w, cx| {
        let term = view.read(cx).active_terminal().unwrap();
        let search = term.search.as_ref().unwrap();
        assert!(search.miss && search.timer.is_none());
        assert!(!term.find_case);
        w.render_frame(cx);
        w.focus_next(cx);
        w.render_frame(cx);
        assert_eq!(w.find("find-case").focused(), Some(true));
    });
    let keystroke = gpui_kit::Keystroke::parse("enter").unwrap();
    cx.simulate_event(gpui_kit::KeyDownEvent {
        keystroke: keystroke.clone(),
        is_held: false,
        prefer_character_input: false,
    });
    cx.simulate_event(gpui_kit::KeyUpEvent { keystroke });
    cx.update(|w, cx| {
        assert!(view.read(cx).active_terminal().unwrap().find_case);
        w.render_frame(cx);
        w.click("find-close", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        assert!(view.read(cx).active_terminal().unwrap().search.is_none());
        assert!(view.read(cx).sessions.focus.is_focused(w));
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn output_updates_search_without_moving_viewport(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    use std::time::Duration;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            ws.terminal_find(w, cx);
            let term = ws.active_terminal_mut().unwrap();
            term.search
                .as_ref()
                .unwrap()
                .input
                .update(cx, |s, cx| s.set_value("needle", w, cx));
            ws.refresh_find(cx);
        });
    });
    let append = |w: &mut gpui_kit::Window, cx: &mut gpui_kit::App| {
        view.update(cx, |ws, _| {
            let t = ws.active_terminal_mut().unwrap();
            t.process(b"\r\nneedle");
            t.process(&b"\r\nnext"[..].repeat(80));
            t.scroll(45);
        });
        w.render_frame(cx);
    };
    cx.update(append);
    cx.run_until_parked();
    cx.executor().advance_clock(Duration::from_millis(150));
    cx.update(append);
    cx.run_until_parked();
    let top = cx.update(|_, cx| view.read(cx).active_terminal().unwrap().viewport());
    cx.executor().advance_clock(Duration::from_millis(100));
    cx.run_until_parked();
    cx.update(|_, cx| {
        assert!(
            view.read(cx)
                .active_terminal()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .results
                .is_empty()
        )
    });
    cx.executor().advance_clock(Duration::from_millis(110));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let t = view.read(cx).active_terminal().unwrap();
        assert_eq!(t.viewport(), top);
        let search = t.search.as_ref().unwrap();
        assert_eq!(search.results.len(), 2);
        assert_eq!(search.current, 1);
        assert!(!search.miss);
        view.update(cx, |ws, _| {
            let t = ws.active_terminal_mut().unwrap();
            // Both hits are in history. Do not paint them on unrelated live rows
            // while waiting for the next debounced search.
            t.process(b"\x1b[3J");
            let search = t.search.as_ref().unwrap();
            assert!(search.results.is_empty());
            assert_eq!(search.current, 0);
        });
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn navigation_crosses_the_highlight_limit_in_both_directions(cx: &mut gpui_kit::TestAppContext) {
    use super::HIGHLIGHT_LIMIT;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            let term = ws.active_terminal_mut().unwrap();
            term.set_history_limit(3000);
            term.process("中\r\n".repeat(HIGHLIGHT_LIMIT + 2).as_bytes());
            ws.terminal_find(w, cx);
            let search = ws.active_terminal().unwrap().search.as_ref().unwrap();
            search.input.update(cx, |s, cx| s.replace_all("中", w, cx));
        });
    });
    cx.run_until_parked();
    cx.update(|_, cx| {
        view.update(cx, |ws, cx| {
            let term = ws.active_terminal_mut().unwrap();
            let search = term.search.as_mut().unwrap();
            assert_eq!(search.results.len(), HIGHLIGHT_LIMIT);
            let first = search.results[0].anchor;
            let edge = search.results.last().unwrap().anchor;
            search.current = HIGHLIGHT_LIMIT - 1;
            let mut step = |direction| {
                ws.step_match(direction, cx);
                let term = ws.active_terminal().unwrap();
                assert!(term.search.as_ref().unwrap().results.len() <= HIGHLIGHT_LIMIT + 1);
                term.selection.unwrap().anchor
            };
            let next = step(1);
            let last = step(1);
            assert!(edge < next && next < last);
            assert_eq!(step(1), first);
            assert_eq!(step(-1), last);
            assert_eq!(step(-1), next);
            assert_eq!(step(-1), edge);
            assert_eq!(step(1), next);
            let term = ws.active_terminal_mut().unwrap();
            let history = term.screen().scrollback_len();
            let removed = first.0 + 1;
            assert!(history >= removed);
            term.set_history_limit(history - removed);
            assert_eq!(term.search.as_ref().unwrap().current, HIGHLIGHT_LIMIT - 1);
            ws.step_match(1, cx);
            let term = ws.active_terminal_mut().unwrap();
            assert_eq!(term.selection.unwrap().anchor, (last.0 - removed, last.1));
            term.process("中\r\n".as_bytes());
            ws.step_match(1, cx);
            let term = ws.active_terminal().unwrap();
            assert_eq!(term.selection.unwrap().anchor, (last.0 - removed, last.1));
            assert_eq!(term.search.as_ref().unwrap().current, HIGHLIGHT_LIMIT);
        })
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn regex_and_case_follow_soft_wraps_only() {
    let mut term = super::super::parser(50);
    term.resize(super::super::nonzero(5), super::super::nonzero(8));
    term.process("123456中Demo\r\n中文".as_bytes());
    let hits = term.find("中demo");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].anchor, (0, 6));
    assert_eq!(hits[0].head, (1, 4));
    assert!(term.find("demo中").is_empty());
    term.find_case = true;
    assert!(term.find("中demo").is_empty());
    assert!(term.find("中D.mo").is_empty());
    term.find_regex = true;
    assert_eq!(term.find("中D.mo$").len(), 1);
    assert_eq!(term.find("^中文").len(), 1);
    assert!(term.find("[").is_empty());
    assert!(term.find("^").is_empty());
}

#[test]
fn wide_wrap_search_skips_only_implicit_padding() {
    use super::super::{nonzero, parser};
    for (separator, matches) in [("", true), (" ", false), ("\r\n", false)] {
        let mut term = parser(100);
        term.resize(nonzero(2), nonzero(5));
        term.process(format!("x 中{separator}文").as_bytes());
        let hits = term.find("中文");
        assert_eq!(hits.len(), usize::from(matches));
        if matches {
            assert_eq!(hits[0].anchor, (0, 2));
            assert_eq!(hits[0].head, (1, 2));
        }
    }
}

#[test]
fn search_uses_grid_columns_instead_of_utf8_offsets() {
    let mut term = super::super::parser(100);
    term.flush_output();
    term.process("中文 Demo demo".as_bytes());
    let hits = term.find("DEMO");
    assert_eq!(hits.len(), 2);
    assert_eq!(hits[0].anchor, (0, 5));
    assert_eq!(hits[1].head, (0, 14));
}

#[gpui_kit::test]
fn find_shortcut_toggles_once_per_press(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    let (view, cx, _root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            ws.shortcuts.model = ws.shortcuts.model.change("find", "F7".into()).unwrap();
            ws.sessions.focus.focus(w, cx);
            let mut key = gpui_kit::KeyDownEvent {
                keystroke: gpui_kit::Keystroke::parse("f7").unwrap(),
                is_held: false,
                prefer_character_input: false,
            };
            ws.terminal_key(&key, w, cx);
            assert!(ws.active_terminal().unwrap().search.is_some());
            ws.terminal_find(w, cx);
            assert!(ws.active_terminal().unwrap().search.is_some());
            ws.sessions.focus.focus(w, cx);
            ws.terminal_key(&key, w, cx);
            assert!(ws.active_terminal().unwrap().search.is_none());
            assert!(ws.terminal_has_focus(w, cx));
            key.is_held = true;
            ws.terminal_key(&key, w, cx);
            assert!(ws.active_terminal().unwrap().search.is_none());
        });
        for open in [true, false] {
            w.render_frame(cx);
            w.click("app-search", cx);
            assert_eq!(
                view.read(cx).active_terminal().unwrap().search.is_some(),
                open
            );
        }
    });
}

#[gpui_kit::test]
fn clear_screen_keeps_query_and_reindexes_the_retained_prompt(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::test::TestWindowExt;
    let (view, cx, root) = crate::visual::open_workspace(cx);
    let field = cx.update(|w, cx| {
        crate::visual::connected_workspace(&view, w, cx);
        view.update(cx, |ws, cx| {
            ws.active_terminal_mut()
                .unwrap()
                .process(b"\r\nMarker\r\nMarker> ");
            ws.terminal_find(w, cx);
            let term = ws.active_terminal_mut().unwrap();
            term.find_case = true;
            term.find_regex = true;
            term.search.as_ref().unwrap().input.clone()
        })
    });
    cx.update(|w, cx| field.update(cx, |s, cx| s.replace_all("Mark.r", w, cx)));
    cx.run_until_parked();
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            let term = ws.active_terminal_mut().unwrap();
            assert_eq!(term.search.as_ref().unwrap().results.len(), 2);
            term.clear_display();
            assert!(term.selection.is_none());
            assert!(term.search.as_ref().unwrap().results.is_empty());
            cx.notify();
        });
        w.render_frame(cx);
    });
    cx.run_until_parked();
    cx.executor()
        .advance_clock(std::time::Duration::from_millis(250));
    cx.run_until_parked();
    cx.update(|_, cx| {
        let term = view.read(cx).active_terminal().unwrap();
        let search = term.search.as_ref().unwrap();
        assert!(term.find_case && term.find_regex);
        assert_eq!(search.input.read(cx).value(), "Mark.r");
        assert_eq!(search.results.len(), 1);
        assert_eq!(search.results[0].anchor.0, 0);
    });
    std::fs::remove_dir_all(root).unwrap();
}
