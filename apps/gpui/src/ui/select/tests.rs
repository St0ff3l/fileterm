use super::{Palette, select};
use gpui_kit::{Window, div, prelude::*, px, test::TestWindowExt};
use serde_json::Value;

#[gpui_kit::test]
fn form_selection_preserves_raw_ids_on_cancel_and_relabel(cx: &mut gpui_kit::TestAppContext) {
    use super::{Choice, MenuItems, Picker, form_field};
    use gpui_kit::Entity;
    struct Form(Entity<Picker>);
    impl Render for Form {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            form_field(&self.0, *cx.global::<Palette>(), "Type", "", false)
        }
    }
    let items = |label: &str| {
        MenuItems::from(vec![
            Choice("ssh".into(), "SSH".into()),
            Choice("http".into(), label.into()),
        ])
    };
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_global(Palette::new("fileterm-light")));
    let (form, cx) = cx.add_window_view(|w, cx| {
        Form(cx.new(|cx| Picker::new(items("HTTP 隧道"), Some(MenuItems::index(1)), w, cx)))
    });
    cx.update(|w, cx| {
        w.render_frame(cx);
        w.click("dropdown-chevron", cx);
        w.render_frame(cx);
    });
    cx.simulate_keystrokes("home escape");
    cx.update(|w, cx| {
        let picker = form.read(cx).0.clone();
        assert_eq!(picker.read(cx).selected_value().unwrap(), "http");
        picker.update(cx, |state, cx| {
            state.set_items(items("HTTP tunnel"), w, cx);
            state.set_selected_value(&"http".to_owned(), w, cx);
        });
        w.render_frame(cx);
        assert_eq!(picker.read(cx).selected_value().unwrap(), "http");
        w.click("dropdown-chevron", cx);
        w.render_frame(cx);
    });
    cx.simulate_keystrokes("enter");
    cx.update(|_, cx| assert_eq!(form.read(cx).0.read(cx).selected_value().unwrap(), "ssh"));
}

#[gpui_kit::test]
fn pane_value_and_chevron_share_the_trigger_center(cx: &mut gpui_kit::TestAppContext) {
    struct Pane;
    impl Render for Pane {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(92.)).child(
                select(
                    "mode",
                    false.into(),
                    vec![
                        (false.into(), "本地文件".into()),
                        (true.into(), "远程目录树".into()),
                    ],
                    Palette::new("fileterm-light"),
                    cx,
                    |_, _, _, _| {},
                )
                .pane(false),
            )
        }
    }
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_global(Palette::new("fileterm-light")));
    let (_, cx) = cx.add_window_view(|_, _| Pane);
    cx.update(|w, cx| {
        for open in [false, true] {
            if open {
                w.click("mode", cx);
            }
            w.render_frame(cx);
            let bounds = w.find("mode").bounds();
            assert_eq!(bounds.size.height, px(22.));
            for id in ["dropdown-value", "dropdown-chevron"] {
                assert!(
                    (w.find(id).bounds().center().y - bounds.center().y).abs() <= px(0.5),
                    "{id}"
                );
            }
        }
    });
}

struct Sample(Value);
impl Render for Sample {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().w(px(200.)).child(
            select(
                "sample-select",
                self.0.clone(),
                vec![
                    (0.into(), "Disabled".into()),
                    (1.into(), "One".into()),
                    (2.into(), "Two".into()),
                ],
                Palette::new("fileterm-light"),
                cx,
                |owner, value, _, cx| {
                    owner.0 = value;
                    cx.notify();
                },
            )
            .unavailable(vec![0.into()]),
        )
    }
}

#[gpui_kit::test]
fn opening_keeps_trigger_size_and_keyboard_selection(cx: &mut gpui_kit::TestAppContext) {
    cx.update(gpui_kit::init);
    cx.update(|cx| cx.set_global(Palette::new("fileterm-light")));
    let (view, cx) = cx.add_window_view(|_, _| Sample(1.into()));
    cx.update(|w, cx| {
        w.render_frame(cx);
        let bounds = w.find("sample-select").bounds();
        assert_eq!(bounds.size.height, px(36.));
        let arrow = w.find("dropdown-chevron").bounds();
        assert_eq!(arrow.size.width, px(16.));
        assert_eq!(arrow.center().y, bounds.center().y);
        assert!(
            (w.find("dropdown-value").bounds().center().y - bounds.center().y).abs() <= px(0.5)
        );
        assert_eq!(bounds.right() - arrow.right(), px(11.));
        assert!(w.try_find("dropdown-focus-inset").is_none());
        w.click("dropdown-chevron", cx);
        w.render_frame(cx);
        assert_eq!(w.find("sample-select").bounds(), bounds);
        let inset = w.find("dropdown-focus-inset").bounds();
        assert_eq!(inset.center(), bounds.center());
        assert_eq!(inset.size.width, bounds.size.width - px(2.));
        assert_eq!(inset.size.height, bounds.size.height - px(2.));
        assert_eq!(w.find("dropdown-chevron").bounds(), arrow);
        w.render_frame(cx);
        let check = w.find("dropdown-checked").bounds();
        assert_eq!(check.size.width, px(14.));
        assert!(check.right() < bounds.center().x);
        let selected = w.find(("dropdown-option", 1usize)).bounds();
        let next = w.find(("dropdown-option", 2usize)).bounds();
        assert_eq!(next.top() - selected.top(), px(28.));
    });
    cx.simulate_keystrokes("down enter");
    cx.update(|_, cx| assert_eq!(view.read(cx).0, 2));
    for (keys, expected) in [
        ("escape", 2),
        ("down up escape", 2),
        ("enter", 1),
        ("end enter", 2),
        ("home enter", 1),
        ("up enter", 2),
        ("end down enter", 1),
        ("down space", 2),
    ] {
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("sample-select", cx);
            w.render_frame(cx);
            w.render_frame(cx);
        });
        cx.simulate_keystrokes(keys);
        cx.update(|_, cx| assert_eq!(view.read(cx).0, expected, "{keys}"));
    }
}
