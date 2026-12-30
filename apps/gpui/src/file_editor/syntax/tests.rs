use super::*;
use gpui_kit::AppContext;

struct Comments;
impl HighlightStyleResolver for Comments {
    fn style(&self, name: &str) -> Option<HighlightStyle> {
        Some(HighlightStyle {
            fade_out: (name == "comment").then_some(0.5),
            ..Default::default()
        })
    }
}

#[gpui_kit::test]
fn visible_line_inside_an_offscreen_comment_keeps_the_same_style(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (_view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let state = cx.new(|cx| EditorState::new(w, cx));
        let mut lexer = factory(Rc::new(Cell::new(*cx.global::<Palette>())))("rust").unwrap();
        let src =
            "fn main() {\n    /* 注释\n    let hidden = 2; }\n    */\n    let value = 1;\n}\n";
        let input = Rope::from_str(src);
        state.update(cx, |_, cx| lexer.update(None, &input, true, w, cx));
        let hidden = src.find("let hidden").unwrap();
        let visible = hidden..hidden + 3;
        let styles = lexer.styles(&visible, &Comments);
        assert_eq!(styles.len(), 1);
        assert_eq!(styles[0].0, visible);
        assert_eq!(styles[0].1.fade_out, Some(0.5));
        assert_eq!(lexer.fold_ranges(&input), [FoldRange::new(0, 5)]);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn language_specific_tokens_have_utf8_ranges() {
    for (language, code, word, kind) in [
        ("rust", "// fn 注释\npub fn 名字()", "pub", "keyword"),
        ("python", r##"s = "# 中文" # 注释"##, "# 注释", "comment"),
        ("shell", "echo $USER", "$USER", "variable"),
        ("json", r#"{"名": true}"#, "\"名\"", "field"),
        ("html", "<p id='a'>文</p>", "<p", "keyword"),
        ("sql", "SELECT 1 -- 说明", "SELECT", "keyword"),
        ("yaml", "名字: 10", "名字:", "field"),
        ("yaml", "host: 0.0.0.0", "0.0.0.0", "string"),
        ("yaml", "level: info", "info", "string"),
        ("yaml", "port: 8080", "8080", "number"),
        ("markdown", "# 标题\n正文", "# 标题", "keyword"),
    ] {
        let items: Vec<_> = runs(language, code).collect();
        assert!(
            items
                .iter()
                .any(|(range, name)| &code[range.clone()] == word && *name == kind),
            "{language}: {items:?}"
        );
        assert!(items.windows(2).all(|w| w[0].0.end <= w[1].0.start));
    }
}

#[test]
fn multiline_tokens_mask_delimiters_and_end_at_the_closing_marker() {
    for (lang, sample, kind) in [
        ("rust", "r##\"one\n} 名\n\"##", "string"),
        ("typescript", "`one\n} 名\n`", "string"),
        ("python", "'''one\n} 名\n'''", "string"),
        ("python", "\"\"\"one\n} 名\n\"\"\"", "string"),
        ("powershell", "<#one\n} 名\n#>", "comment"),
        ("lua", "--[[one\n} 名\n]]", "comment"),
        ("markdown", "```rs\n} 名\n```", "string"),
        ("html", "<!--one\n} 名\n-->", "comment"),
        ("json", "/*one\n} 名\n*/", "comment"),
        ("sql", "/*one\n} 名\n*/", "comment"),
    ] {
        let src = format!("{{\n{sample}\n}}\n");
        let mid = src.find('名').unwrap();
        let index = Index::parse(lang, &src, true, || true).unwrap();
        assert_eq!(index.folds, [FoldRange::new(0, 4)], "{lang}");
        assert_eq!(
            index.intersecting(mid..mid + 3),
            &[(2..sample.len() + 2, kind)],
            "{lang}"
        );
        assert!(
            index.intersecting(sample.len() + 2..src.len()).is_empty(),
            "{lang}"
        );
    }
    let unclosed = "/* line\nlet a = 1;";
    assert_eq!(
        runs("rust", unclosed).next(),
        Some((0..unclosed.len(), "comment"))
    );
    assert!(Index::parse("json", "true", true, || false).is_none());
}

#[gpui_kit::test]
fn clipped_utf8_contexts_and_styles_cover_the_entire_visible_interval(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (_view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let state = cx.new(|cx| EditorState::new(w, cx));
        let create = factory(Rc::new(Cell::new(*cx.global::<Palette>())));
        assert!(create("plaintext").is_none());
        let mut lexer = create("json").unwrap();
        let src = "{\n  \"名称\": \"テスト한글\", /* 多行\n备注 */\n  \"ok\": true\n}\n";
        let input = Rope::from_str(src);
        state.update(cx, |_, cx| lexer.update(None, &input, true, w, cx));
        let start = src.find("名称").unwrap();
        let value = src.find("\"テスト한글\"").unwrap();
        let comment = src.find("/*").unwrap();
        let end = src.find(" */").unwrap();
        let range = start..end;
        assert_eq!(
            lexer.syntax_contexts(&range).unwrap(),
            [
                (start..start + "名称\"".len(), SyntaxContext::String),
                (value..value + "\"テスト한글\"".len(), SyntaxContext::String),
                (comment..end, SyntaxContext::Comment)
            ]
        );
        let parts = lexer.styles(&range, &Comments);
        assert_eq!(parts[0].0.start, start);
        assert_eq!(parts.last().unwrap().0.end, end);
        for (span, _) in &parts {
            assert!(!span.is_empty() && src.get(span.clone()).is_some());
        }
        assert!(
            parts
                .windows(2)
                .all(|pair| pair[0].0.end == pair[1].0.start)
        );
        assert!(lexer.styles(&(0..0), &Comments).is_empty());
        let late = 0..src.len() + 1;
        assert_eq!(lexer.styles(&late, &Comments)[0].0, late);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn background_blocks_survive_scrolling_and_stale_edits_cannot_restore_folds(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (_view, cx, root) = crate::visual::open_workspace(cx);
    let src = format!(
        "/*\n{}let hidden = 2;\n*/ let after = 3;\n",
        "line\n".repeat(105_000)
    );
    let hidden = src.find("let hidden").unwrap();
    let visible = hidden..hidden + 3;
    let large = Rope::from_str(&src);
    let (state, mut lexer) = cx.update(|w, cx| {
        let state = cx.new(|cx| EditorState::new(w, cx));
        let mut lexer = factory(Rc::new(Cell::new(*cx.global::<Palette>())))("rust").unwrap();
        state.update(cx, |_, cx| lexer.update(None, &large, true, w, cx));
        (state, lexer)
    });
    cx.run_until_parked();
    let styles = lexer.styles(&visible, &Comments);
    assert_eq!(styles[0].1.fade_out, Some(0.5));
    let after = src.find("let after").unwrap();
    assert_eq!(
        lexer.styles(&(after..after + 3), &Comments)[0].1.fade_out,
        None
    );
    assert!(lexer.fold_ranges(&large).is_empty());
    assert!(lexer.syntax_contexts(&visible).is_none());

    let medium = Rope::from_str(&format!("{{\n{} }}\n", " // row\n".repeat(9_000)));
    let small = Rope::from_str("fn open() {\n   let b = 0;\n}\n");
    cx.update(|w, cx| {
        state.update(cx, |_, cx| {
            lexer.update(None, &medium, true, w, cx);
            lexer.update(None, &small, true, w, cx);
        })
    });
    cx.run_until_parked();
    cx.executor().advance_clock(EDIT_DELAY);
    cx.run_until_parked();
    assert_eq!(lexer.fold_ranges(&small), [FoldRange::new(0, 2)]);
    // Rebuild after the edit delay, then retire a subsequent in-flight change.
    cx.update(|w, cx| {
        state.update(cx, |_, cx| lexer.update(None, &medium, true, w, cx));
    });
    cx.run_until_parked();
    assert!(lexer.fold_ranges(&medium).is_empty());
    cx.executor().advance_clock(EDIT_DELAY);
    cx.run_until_parked();
    assert_eq!(lexer.fold_ranges(&medium), [FoldRange::new(0, 9001)]);
    let notifications = Rc::new(Cell::new(0));
    let _observe = cx.update(|w, cx| {
        state.update(cx, |_, cx| lexer.update(None, &large, true, w, cx));
        let count = notifications.clone();
        cx.observe(&state, move |_, _| count.set(count.get() + 1))
    });
    cx.run_until_parked();
    let before = notifications.get();
    drop(lexer);
    cx.executor().advance_clock(EDIT_DELAY);
    cx.run_until_parked();
    assert_eq!(notifications.get(), before);
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn theme_change_needs_no_edit_and_a_following_long_line_cannot_hide_a_comment(
    cx: &mut gpui_kit::TestAppContext,
) {
    struct Fallback;
    impl HighlightStyleResolver for Fallback {
        fn style(&self, _: &str) -> Option<HighlightStyle> {
            None
        }
    }
    let (_view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        let state = cx.new(|cx| EditorState::new(w, cx));
        let palette = Rc::new(Cell::new(*cx.global::<Palette>()));
        let create = factory(palette.clone());
        let src = "let test = 1;";
        let mut lexer = create("rust").unwrap();
        state.update(cx, |_, cx| {
            lexer.update(None, &Rope::from_str(src), true, w, cx)
        });
        let mut p = palette.get();
        let before = lexer.styles(&(0..3), &Fallback)[0].1.color;
        assert_eq!(before, Some(token_color(p.dark, "rust", "keyword")));
        p.dark = !p.dark;
        palette.set(p);
        let after = lexer.styles(&(0..3), &Fallback)[0].1.color;
        assert_eq!(after, Some(token_color(p.dark, "rust", "keyword")));
        assert_ne!(after, before);

        let prefix = "// visible\n";
        let large = Rope::from_str(&format!("{prefix}{}", "x".repeat(SYNC_LIMIT + 1)));
        state.update(cx, |_, cx| lexer.update(None, &large, true, w, cx));
        let styles = lexer.styles(&(0..prefix.len()), &Comments);
        assert_eq!(styles[0].1.fade_out, Some(0.5));
        assert_eq!(styles[0].0, 0..prefix.len() - 1);
    });
    std::fs::remove_dir_all(root).unwrap();
}
