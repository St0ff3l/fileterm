use super::*;
use crate::ui::unit;
use gpui_kit::component::checkbox::Checkbox;

pub(super) fn panel() -> Div {
    div().flex().flex_col().gap(unit(20.)).w_full().min_w_0()
}
pub(super) fn section(p: Palette, title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_shrink_0()
        .min_w_0()
        .gap(unit(16.))
        .child(
            div()
                .border_b_1()
                .border_color(p.border)
                .pb(unit(8.))
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(15.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
}
pub(super) fn hint(p: Palette, text: impl Into<SharedString>) -> Div {
    div()
        .text_size(crate::ui::text(12.))
        .line_height(crate::ui::text(19.2))
        .text_color(p.faint)
        .child(text.into())
}
pub(super) fn row(
    p: Palette,
    label: impl Into<SharedString>,
    detail: impl Into<SharedString>,
) -> Div {
    let detail = detail.into();
    div()
        .flex()
        .items_center()
        .min_w_0()
        .gap(unit(12.))
        .min_h(unit(36.))
        .child(
            div()
                .flex()
                .flex_col()
                .flex_1()
                .min_w_0()
                .gap(unit(4.))
                .child(
                    div()
                        .text_size(crate::ui::text(13.))
                        .font_weight(FontWeight::MEDIUM)
                        .child(label.into()),
                )
                .when(!detail.is_empty(), |d| d.child(hint(p, detail))),
        )
}
pub(super) fn field_label(p: Palette, title: &'static str) -> Div {
    div()
        .min_w_0()
        .flex_1()
        .flex()
        .flex_col()
        .gap(unit(6.))
        .child(
            div()
                .text_color(p.muted)
                .text_size(crate::ui::text(11.))
                .child(title),
        )
}
pub(super) fn line() -> Div {
    div().flex().items_center().min_w_0().gap(unit(12.))
}

pub(super) use crate::ui::select::select;

pub(super) fn pref<'a>(prefs: &'a Value, path: &str) -> &'a Value {
    path.split('.').fold(prefs, |v, key| &v[key])
}
pub(super) fn patch(prefs: &Value, path: &str, value: Value) -> Value {
    let Some((root, key)) = path.split_once('.') else {
        return json!({(path):value});
    };
    let mut object = if root == "terminalInteraction" {
        prefs[root].clone()
    } else {
        json!({})
    };
    object[key] = value;
    json!({(root):object})
}

impl Workspace {
    pub(super) fn settings_input(
        &mut self,
        key: &'static str,
        title: &'static str,
        initial: &str,
        masked: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        self.field_control(key, title, initial, masked, self.settings.pending(), w, cx)
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn field_control(
        &mut self,
        key: &'static str,
        title: &'static str,
        initial: &str,
        masked: bool,
        disabled: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let generation = self.settings.generation;
        let input = self.settings.fields.entry(key).or_insert_with(|| {
            let input = cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(initial.to_owned())
                    .masked(masked)
            });
            cx.subscribe_in(&input, w, move |ws, field, event: &InputEvent, w, cx| {
                if !ws.settings_current(generation) || ws.settings.fields.get(key) != Some(field) {
                    return;
                }
                if matches!(event, InputEvent::Change) {
                    ws.settings.feedback = None;
                    cx.notify();
                }
                if matches!(event, InputEvent::Blur | InputEvent::PressEnter { .. }) {
                    match key {
                        "history-limit" => ws.commit_history_limit(w, cx),
                        "agent-socket" => ws.commit_agent_socket(w, cx),
                        _ => {}
                    }
                }
            })
            .detach();
            input
        });
        div()
            .min_w_0()
            .h(unit(36.))
            .flex()
            .items_center()
            .bg(self.palette.input)
            .border_1()
            .border_color(self.palette.border)
            .px(unit(10.))
            .rounded(unit(4.))
            .child(
                Input::new(input)
                    .disabled(disabled)
                    .aria_label(title)
                    .appearance(false)
                    .px_0()
                    .text_size(crate::ui::text(13.))
                    .id(key)
                    .accessibility_id(key),
            )
    }

    pub(super) fn pref_check(
        &self,
        path: &'static str,
        label: &'static str,
        detail: &'static str,
        cx: &Context<Self>,
    ) -> Div {
        let active = pref(&self.store.preferences, path) == true;
        row(self.palette, label, detail).child(Checkbox::new(path).checked(active).on_click(
            cx.listener(move |ws, enabled: &bool, w, cx| {
                ws.set_preference(patch(&ws.store.preferences, path, json!(enabled)), w, cx);
            }),
        ))
    }

    pub(super) fn pref_select(
        &self,
        path: &'static str,
        label: &'static str,
        detail: &'static str,
        choices: Vec<(Value, String)>,
        cx: &Context<Self>,
    ) -> Div {
        row(self.palette, label, detail).child(div().w(unit(168.)).min_w(unit(95.)).child(select(
            path,
            pref(&self.store.preferences, path).clone(),
            choices,
            self.palette,
            cx,
            move |ws, v, w, cx| {
                ws.set_preference(patch(&ws.store.preferences, path, v), w, cx);
            },
        )))
    }
}
