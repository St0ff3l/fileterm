use super::{controls::*, *};
use gpui_kit::component::{WindowExt, button::ButtonVariant};

impl Workspace {
    pub(super) fn draft_checkbox(
        &self,
        key: &'static str,
        label: &'static str,
        cx: &Context<Self>,
    ) -> AnyElement {
        self.draft_checkbox_disabled(key, label, false, cx)
    }

    pub(super) fn draft_checkbox_disabled(
        &self,
        key: &'static str,
        label: &'static str,
        disabled: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let generation = self.settings.generation;
        crate::ui::selection::SelectionControl::new(key)
            .disabled(disabled || self.settings.pending())
            .checked(self.settings.draft[key] == true)
            .label(label)
            .on_change(cx.listener(move |ws, v: &bool, _, cx| {
                if disabled || !ws.settings_current(generation) || ws.settings.pending() {
                    return;
                }
                ws.settings.draft[key] = json!(v);
                cx.notify();
            }))
            .into_any_element()
    }
    pub(super) fn draft_field(
        &mut self,
        key: &'static str,
        label: &'static str,
        masked: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let value = if masked {
            String::new()
        } else {
            self.settings.draft[key]
                .as_str()
                .unwrap_or_default()
                .to_string()
        };
        field_label(self.palette, label)
            .flex_none()
            .child(self.settings_input(key, label, &value, masked, w, cx))
    }
    pub(super) fn confirm_settings(
        &self,
        title: &'static str,
        description: impl Into<gpui_kit::SharedString>,
        w: &mut Window,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let generation = self.settings.generation;
        let view = cx.weak_entity();
        let zh = self.zh;
        let description = description.into();
        let action = std::rc::Rc::new(action);
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            let action = action.clone();
            crate::ui::confirm::action(dialog, cx, title, Some(description.clone()))
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if !ws.store.locked
                            && ws.settings_visible()
                            && ws.settings.generation == generation
                        {
                            action(ws, w, cx);
                        }
                    });
                    true
                })
        });
    }
}
