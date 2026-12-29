use super::{controls::*, *};
use gpui_kit::component::{Disableable, WindowExt, button::ButtonVariant, checkbox::Checkbox};

impl Workspace {
    pub(super) fn draft_checkbox(
        &self,
        key: &'static str,
        label: &'static str,
        cx: &Context<Self>,
    ) -> Checkbox {
        let generation = self.settings.generation;
        Checkbox::new(key)
            .disabled(self.settings.pending())
            .checked(self.settings.draft[key] == true)
            .label(label)
            .on_click(cx.listener(move |ws, v: &bool, _, cx| {
                if !ws.settings_current(generation) || ws.settings.pending() {
                    return;
                }
                ws.settings.draft[key] = json!(v);
                cx.notify();
            }))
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
        description: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
        action: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let generation = self.settings.generation;
        let view = cx.weak_entity();
        let zh = self.zh;
        let action = std::rc::Rc::new(action);
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let view = view.clone();
            let action = action.clone();
            crate::ui::confirm::action(dialog, cx, title, Some(description))
                .ok_text(title)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        if !ws.store.locked
                            && ws.page == Page::Settings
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
