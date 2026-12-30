use super::*;
use std::cell::Cell;

struct Drag {
    owner: EntityId,
    generation: u64,
    order: Vec<String>,
    name: String,
    after: Cell<bool>,
}
struct Preview(String, Palette);
impl Render for Preview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .text_color(self.1.text)
            .bg(self.1.card)
            .px(unit(9.))
            .py(unit(6.))
            .rounded(unit(4.))
            .child(self.0.clone())
    }
}

impl Workspace {
    fn end_custom_model(&mut self, cx: &mut Context<Self>) {
        self.settings.fields.remove("model-custom");
        self.settings.ai.custom = false;
        self.settings.ai.candidate = None;
        cx.notify();
    }
    fn add_model(&mut self, cx: &mut Context<Self>) {
        if !self.ai_current(self.settings.generation) || !self.commit_budgets(cx) {
            return;
        }
        let value = if self.settings.ai.custom {
            self.settings.text("model-custom", cx)
        } else {
            self.settings.ai.candidate.clone().unwrap_or_default()
        };
        if !self.settings.ai.add(&mut self.settings.draft, &value) {
            self.settings.feedback = Some(
                tr(
                    self.zh,
                    "模型 ID 不能为空或超过 240 字节。",
                    "Enter a valid model ID up to 240 bytes.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        self.clear_budgets();
        self.settings.feedback = None;
        self.end_custom_model(cx);
    }

    fn change_model(&mut self, model: &str, delete: bool, cx: &mut Context<Self>) {
        if !self.ai_current(self.settings.generation)
            || !strings(&self.settings.draft["models"])
                .iter()
                .any(|v| v == model)
        {
            return;
        }
        if (!delete || self.settings.draft["model"] != model) && !self.commit_budgets(cx) {
            return;
        }
        self.clear_budgets();
        if delete {
            model::remove(&mut self.settings.draft, model)
        } else {
            self.settings.draft["model"] = model.into()
        }
        self.settings.feedback = None;
        cx.notify();
    }

    fn reorder_models(
        &mut self,
        generation: u64,
        order: &[String],
        source: &str,
        target: &str,
        after: bool,
        cx: &mut Context<Self>,
    ) {
        if self.ai_current(generation)
            && self.settings.draft["models"] == json!(order)
            && let Some(next) = model::reordered(order, source, target, after)
        {
            self.settings.draft["models"] = json!(next);
            cx.notify();
        }
    }

    fn configured_models(&self, cx: &Context<Self>) -> Div {
        let (p, zh, busy) = (self.palette, self.zh, self.settings.pending());
        let generation = self.settings.generation;
        let order = strings(&self.settings.draft["models"]);
        let mut group = line().flex_wrap().gap(unit(6.));
        for (index, model) in order.iter().enumerate() {
            let active = self.settings.draft["model"] == *model;
            let (title, key, selected, removed, target) = (
                model.clone(),
                model.clone(),
                model.clone(),
                model.clone(),
                model.clone(),
            );
            let keys = order.clone();
            let body = div()
                .id(format!("provider-model-{model}"))
                .role(Role::Button)
                .aria_label(model.clone())
                .aria_selected(active)
                .flex()
                .min_w_0()
                .max_w_full()
                .items_center()
                .rounded(unit(6.))
                .border_1()
                .border_color(if active { p.accent } else { p.border })
                .bg(if active { p.selected } else { p.card })
                .pl(unit(8.))
                .gap(unit(4.))
                .child(div().min_w_0().truncate().child(model.clone()))
                .child(
                    p.icon_button(("remove-model", index))
                        .ghost()
                        .size(unit(22.))
                        .p_0()
                        .accessibility_label(format!(
                            "{} {model}",
                            tr(zh, "移除模型", "Remove model")
                        ))
                        .disabled(busy)
                        .child(icon("material-close", 13., p.muted))
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            cx.stop_propagation();
                            if ws.ai_current(generation) {
                                ws.change_model(&removed, true, cx)
                            }
                        })),
                );
            let drag = Drag {
                owner: cx.entity().entity_id(),
                generation,
                order: order.clone(),
                name: model.clone(),
                after: Cell::new(false),
            };
            let body = body.when(!busy, |body| {
                body.focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .focus_visible(move |d| d.border_color(p.focus_ring))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.ai_current(generation) {
                            ws.change_model(&selected, false, cx)
                        }
                    }))
                    .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, _, cx| {
                        if e.prefer_character_input
                            || e.keystroke.modifiers != Modifiers::default()
                            || !ws.ai_current(generation)
                        {
                            return;
                        }
                        match e.keystroke.key.as_str() {
                            "left" if index > 0 => ws.reorder_models(
                                generation,
                                &keys,
                                &key,
                                &keys[index - 1],
                                false,
                                cx,
                            ),
                            "right" if index + 1 < keys.len() => ws.reorder_models(
                                generation,
                                &keys,
                                &key,
                                &keys[index + 1],
                                true,
                                cx,
                            ),
                            "space" | "enter" => ws.change_model(&key, false, cx),
                            _ => return,
                        }
                        cx.stop_propagation();
                    }))
                    .on_drag(drag, move |_, _, _, cx| {
                        cx.new(|_| Preview(title.clone(), p))
                    })
                    .on_drag_move(|event: &DragMoveEvent<Drag>, _, cx| {
                        if event.bounds.contains(&event.event.position) {
                            event.drag(cx).after.set(
                                event.event.position.x - event.bounds.origin.x
                                    > event.bounds.size.width * 0.5,
                            );
                        }
                    })
                    .drag_over::<Drag>(move |s, d, _, _| {
                        if d.after.get() {
                            s.border_r_2().border_color(p.highlight)
                        } else {
                            s.border_l_2().border_color(p.highlight)
                        }
                    })
                    .on_drop(cx.listener(move |ws, d: &Drag, _, cx| {
                        if d.owner == cx.entity().entity_id() {
                            ws.reorder_models(
                                d.generation,
                                &d.order,
                                &d.name,
                                &target,
                                d.after.get(),
                                cx,
                            )
                        }
                    }))
            });
            group = group.child(body.test_support());
        }
        if order.is_empty() {
            group = group.child(hint(
                p,
                tr(
                    zh,
                    "暂无已加入的模型，请手动输入模型 ID，或从列表填充后点击 [+] 添加。",
                    "No models added. Enter an ID or select a model, then click [+].",
                ),
            ))
        }
        group
    }

    pub(super) fn model_editor(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (p, zh, busy) = (self.palette, self.zh, self.settings.pending());
        let generation = self.settings.generation;
        let custom = self.settings.ai.custom;
        let selected = self.settings.ai.candidate.clone();
        let mut picker = line().gap(unit(8.)).flex_wrap();
        if custom {
            let input = self.settings_input(
                "model-custom",
                tr(zh, "模型 ID", "Model ID"),
                "",
                false,
                w,
                cx,
            );
            picker = picker.child(
                div()
                    .flex_1()
                    .min_w(unit(100.))
                    .child(input)
                    .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, _, cx| {
                        if e.prefer_character_input
                            || !ws.ai_current(generation)
                            || !ws.settings.ai.custom
                        {
                            return;
                        }
                        match e.keystroke.key.as_str() {
                            "enter" => ws.add_model(cx),
                            "escape" => ws.end_custom_model(cx),
                            _ => return,
                        }
                        cx.stop_propagation();
                    })),
            );
        } else {
            let mut options = vec![
                (
                    json!(""),
                    tr(zh, "选择模型以添加…", "Select a model to add…").into(),
                ),
                (
                    Value::Null,
                    tr(zh, "+ 手动输入模型 ID…", "+ Enter model ID manually…").into(),
                ),
            ];
            options.extend(
                self.settings
                    .ai
                    .choices
                    .iter()
                    .map(|m| (json!(m), m.clone())),
            );
            let candidate = select(
                "model-candidate",
                json!(selected.clone().unwrap_or_default()),
                options,
                p,
                cx,
                move |ws, v, w, cx| {
                    if ws.ai_current(generation) {
                        if v.is_null() {
                            ws.settings.ai.custom = true;
                            let _ = ws.settings_input(
                                "model-custom",
                                tr(zh, "模型 ID", "Model ID"),
                                "",
                                false,
                                w,
                                cx,
                            );
                            ws.settings.fields["model-custom"].update(cx, |s, cx| s.focus(w, cx));
                            cx.notify();
                            return;
                        }
                        ws.settings.ai.candidate =
                            v.as_str().filter(|s| !s.is_empty()).map(str::to_owned);
                        cx.notify();
                    }
                },
            );
            picker = picker.child(
                div()
                    .flex_1()
                    .min_w(unit(100.))
                    .child(candidate.disabled(busy)),
            );
        }
        let can_add = if custom {
            !self.settings.text("model-custom", cx).trim().is_empty()
        } else {
            selected.is_some()
        };
        picker = picker
            .child(
                p.action_button("model-add")
                    .w(unit(42.))
                    .h(unit(36.))
                    .rounded(unit(4.))
                    .tooltip(tr(zh, "添加模型", "Add model"))
                    .child(icon(
                        "app-plus",
                        14.,
                        if busy || !can_add {
                            p.disabled_text
                        } else {
                            p.text
                        },
                    ))
                    .disabled(busy || !can_add)
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.ai_current(generation) {
                            ws.add_model(cx)
                        }
                    })),
            )
            .when(custom, |row| {
                row.child(
                    p.action_button("model-entry")
                        .label(tr(zh, "取消", "Cancel"))
                        .disabled(busy)
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            if ws.ai_current(generation) {
                                ws.end_custom_model(cx);
                            }
                        })),
                )
            })
            .when(!custom, |row| {
                row.child(
                    self.provider_button(Action::Models, tr(zh, "刷新列表", "Refresh list"), cx)
                        .h(unit(36.))
                        .rounded(unit(4.)),
                )
            });
        let mut group = div().flex().flex_col().flex_none().min_w_0().gap(unit(8.));
        group = group
            .child(
                field_label(
                    p,
                    tr(
                        zh,
                        "模型 在下拉框选择或手动输入模型 ID 后，点击右侧 [+] 按钮添加到列表。",
                        "Model · Select or enter a model ID, then click [+] to add it.",
                    ),
                )
                .flex_none()
                .child(picker),
            )
            .child(
                field_label(
                    p,
                    tr(zh, "已加入 Provider 的模型:", "Models added to Provider:"),
                )
                .flex_none()
                .gap(unit(4.))
                .child(self.configured_models(cx)),
            );
        if self.settings.draft["models"]
            .as_array()
            .is_some_and(|a| !a.is_empty())
        {
            group = group.child(hint(
                p,
                tr(
                    zh,
                    "单击设为当前模型，拖动或按左右方向键排序。",
                    "Select a model to use it. Drag or press Left or Right to reorder.",
                ),
            ));
        }
        group
    }
}
