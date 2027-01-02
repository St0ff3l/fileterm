use super::{Context, Div, Value, Window, Workspace, appearance_field, div, json, tr, unit};
use crate::ui::select::select;
use gpui_kit::{
    component::{WindowExt, notification::Notification},
    prelude::*,
};
use std::time::Duration;

#[derive(Clone, Copy)]
enum Scope {
    Files,
    VersionControl,
}

impl Scope {
    fn key(self) -> &'static str {
        match self {
            Self::Files => "fileIconTheme",
            Self::VersionControl => "versionControlFileIconTheme",
        }
    }

    fn value(self, prefs: &Value) -> &'static str {
        match prefs[self.key()].as_str() {
            Some("fileterm") => "fileterm",
            Some("jetbrains") => "jetbrains",
            _ if matches!(self, Self::VersionControl) => "jetbrains",
            _ => "fileterm",
        }
    }

    fn error(self, zh: bool) -> &'static str {
        match self {
            Self::Files => tr(
                zh,
                "无法保存文件区域图标主题。",
                "Unable to save the file panel icon theme.",
            ),
            Self::VersionControl => tr(
                zh,
                "无法保存版本控制图标主题。",
                "Unable to save the version control icon theme.",
            ),
        }
    }

    fn field(self, ws: &Workspace, w: &mut Window, cx: &mut Context<Workspace>) -> Div {
        let zh = ws.zh;
        let title = match self {
            Self::Files => tr(zh, "文件区域图标主题", "File panel icon theme"),
            Self::VersionControl => tr(zh, "版本控制图标主题", "Version control icon theme"),
        };
        let key = self.key();
        let expected = self.value(&ws.store.preferences);
        let generation = ws.settings.generation;
        // Each dropdown owns its pending value. Do not disable the other field or
        // switch the actual file palettes until the preferences command succeeds.
        let pending = w.use_keyed_state(("pending-icon-theme", self as usize), cx, |_, _| {
            None::<Value>
        });
        let saving = pending.read(cx).is_some();
        let current = pending.read(cx).clone().unwrap_or_else(|| json!(expected));
        let choices = vec![
            (
                json!("fileterm"),
                tr(zh, "FileTerm（单色）", "FileTerm (monochrome)").into(),
            ),
            (
                json!("jetbrains"),
                tr(zh, "JetBrains（彩色）", "JetBrains (color)").into(),
            ),
        ];
        let picker = select(
            key,
            current,
            choices,
            ws.palette,
            cx,
            move |ws, next, w, cx| {
                if !ws.settings_current(generation)
                    || pending.read(cx).is_some()
                    || self.value(&ws.store.preferences) != expected
                    || !matches!(next.as_str(), Some("fileterm" | "jetbrains"))
                    || next == expected
                {
                    return;
                }
                pending.update(cx, |state, _| *state = Some(next));
                cx.notify();
                let pending = pending.clone();
                let view = cx.weak_entity();
                // Finish the select's confirmation before refreshing the owning window.
                w.defer(cx, move |w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        let Some(next) = pending.update(cx, |state, _| state.take()) else {
                            return;
                        };
                        cx.notify();
                        if !ws.settings_current(generation)
                            || self.value(&ws.store.preferences) != expected
                        {
                            return;
                        }
                        if ws
                            .try_persist_preference(json!({(key): next}), w, cx)
                            .is_err()
                        {
                            w.push_notification(
                                Notification::error(self.error(ws.zh))
                                    .id1::<Scope>(key)
                                    .title(tr(ws.zh, "操作失败", "Operation failed"))
                                    .timeout(Some(Duration::from_secs(4))),
                                cx,
                            );
                        }
                    });
                });
            },
        )
        .aria_label(title)
        .theme_config()
        .disabled(saving || ws.store.locked);
        appearance_field(ws.palette, title)
            .flex_none()
            .w_full()
            .child(picker)
    }
}

impl Workspace {
    pub(super) fn icon_theme_fields(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let stacked = crate::ui::design(w.viewport_size().width) <= 560.;
        div()
            .flex()
            .flex_none()
            .min_w_0()
            .items_start()
            .gap(unit(12.))
            .when(stacked, |d| d.flex_col())
            .children([Scope::Files, Scope::VersionControl].map(|scope| {
                scope
                    .field(self, w, cx)
                    .when(!stacked, |d| d.w_auto().flex_1())
            }))
    }
}

#[cfg(all(test, target_os = "macos"))]
pub(crate) fn capture_icon_choices(
    view: &gpui_kit::Entity<Workspace>,
    w: &mut Window,
    cx: &mut gpui_kit::App,
    mut save: impl FnMut(&str, &mut Window, &mut gpui_kit::App),
) {
    use gpui_kit::{InputEvent, MouseMoveEvent, point, px, test::TestWindowExt};

    let previous = w.focused(cx);
    let reduced = cx.reduce_motion();
    cx.set_reduce_motion(true);
    let park_pointer = |w: &mut Window, cx: &mut gpui_kit::App| {
        w.dispatch_event(
            MouseMoveEvent {
                position: point(px(2.), px(2.)),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
        w.render_frame(cx);
        w.render_frame(cx);
    };
    for (scope, name) in [
        (Scope::Files, "settings-file-icons-open"),
        (Scope::VersionControl, "settings-file-icons-vcs-open"),
    ] {
        w.click(scope.key(), cx);
        park_pointer(w, cx);
        w.find("dropdown-checked");
        save(name, w, cx);
        w.click(scope.key(), cx);
        w.render_frame(cx);
        assert!(w.try_find("dropdown-checked").is_none());
    }
    w.blur(cx);
    // Keep the gallery's synthetic theme, language and button style intact.
    // The interaction tests exercise the real persistence path independently.
    let original = view.read(cx).store.preferences.clone();
    let mut swapped = original.clone();
    swapped[Scope::Files.key()] = json!("jetbrains");
    swapped[Scope::VersionControl.key()] = json!("fileterm");
    let apply = |prefs, w: &mut Window, cx: &mut gpui_kit::App| {
        view.update(cx, |ws, cx| {
            ws.apply_settings_preferences(prefs, Default::default(), w, cx);
        });
    };
    apply(swapped, w, cx);
    park_pointer(w, cx);
    save("settings-file-icons-swapped", w, cx);
    apply(original, w, cx);
    if let Some(focus) = previous {
        focus.focus(w, cx);
    }
    cx.set_reduce_motion(reduced);
}
