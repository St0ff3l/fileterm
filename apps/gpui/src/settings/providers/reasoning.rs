use super::{capabilities::*, *};
use crate::ui::{PanelButton as _, text};

fn toggle(list: &mut Value, key: &str, enabled: bool) {
    let mut values = strings(list);
    values.retain(|value| value != key);
    if enabled {
        values.push(key.to_owned());
    }
    *list = json!(values);
}

impl Workspace {
    pub(super) fn clear_budgets(&mut self) {
        for key in BUDGET {
            self.settings.fields.remove(key);
        }
    }

    fn manual_caps(&self, cx: &App) -> Option<(String, Value)> {
        let draft = self.provider_draft(cx);
        let name = draft["model"].as_str()?.to_owned();
        if name.is_empty() || !manual(draft["name"].as_str()?, draft["baseUrl"].as_str()?) {
            return None;
        }
        let caps = for_model(&draft, &name);
        Some((name, caps))
    }

    pub(super) fn commit_budgets(&mut self, cx: &mut Context<Self>) -> bool {
        let Some((name, mut caps)) = self.manual_caps(cx) else {
            return true;
        };
        if caps["reasoning"]["mode"] != "budget" {
            return true;
        }
        let before = caps.clone();
        for (effort, key) in EFFORTS[1..].iter().zip(BUDGET) {
            if !self.settings.fields.contains_key(key)
                || !strings(&caps["reasoning"]["efforts"])
                    .iter()
                    .any(|v| v == effort)
            {
                continue;
            }
            let value = self.settings.text(key, cx);
            if !set_budget(&mut caps, effort, &value) {
                self.settings.feedback = Some(
                    tr(
                        self.zh,
                        "推理预算需要填写数字或留空。",
                        "Enter a numeric reasoning budget or leave it blank.",
                    )
                    .into(),
                );
                cx.notify();
                return false;
            }
        }
        if caps != before {
            self.settings.draft["modelCapabilities"][&name] = caps;
        }
        true
    }

    fn modify_caps(
        &mut self,
        generation: u64,
        model: &str,
        cx: &mut Context<Self>,
        patch: impl FnOnce(&mut Value),
    ) {
        if !self.ai_current(generation)
            || self.settings.draft["model"] != model
            || !self.commit_budgets(cx)
        {
            return;
        }
        let Some((_, mut caps)) = self.manual_caps(cx) else {
            return;
        };
        patch(&mut caps);
        self.settings.draft["modelCapabilities"][model] = caps;
        self.clear_budgets();
        self.settings.feedback = None;
        cx.notify();
    }

    pub(super) fn model_capabilities(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Div> {
        let draft = self.provider_draft(cx);
        if !manual(draft["name"].as_str()?, draft["baseUrl"].as_str()?) {
            return Some(
                div().child(div().id("model-auto").test_support().child(hint(
                    self.palette,
                    tr(
                        self.zh,
                        "思考档位和图片能力按 Provider / 模型自动判断。",
                        "Reasoning levels and image input are detected from the Provider/model.",
                    ),
                ))),
            );
        }
        let name = draft["model"].as_str()?.to_owned();
        if name.is_empty() {
            return None;
        }
        let caps = for_model(&draft, &name);
        let (p, zh, busy) = (self.palette, self.zh, self.settings.pending());
        let generation = self.settings.generation;
        let reasoning = &caps["reasoning"];
        let active = name.clone();
        let mode = select(
            "model-reasoning",
            reasoning["mode"].clone(),
            vec![
                (
                    json!("none"),
                    tr(zh, "不支持（不发送）", "Not supported (omit)").into(),
                ),
                (
                    json!("effort"),
                    tr(zh, "Effort 档位", "Effort levels").into(),
                ),
                (json!("budget"), tr(zh, "Token 预算", "Token budget").into()),
                (json!("toggle"), tr(zh, "仅开关", "Toggle only").into()),
            ],
            p,
            cx,
            move |ws, v, _, cx| {
                ws.modify_caps(generation, &active, cx, |c| {
                    set_mode(c, v.as_str().unwrap_or_default())
                })
            },
        );
        let active = name.clone();
        let param = select(
            "model-parameter",
            reasoning["parameter"].clone(),
            PARAMETERS
                .into_iter()
                .map(|(k, label)| (json!(k), label.into()))
                .collect(),
            p,
            cx,
            move |ws, v, _, cx| {
                ws.modify_caps(generation, &active, cx, |c| {
                    if c["reasoning"]["mode"] != "none" && PARAMETERS.iter().any(|(k, _)| v == *k) {
                        c["reasoning"]["parameter"] = v
                    }
                })
            },
        );
        let off = reasoning["mode"] == "none";
        let help = |label| hint(p, label).text_size(text(10.)).line_height(text(14.5));
        let narrow = crate::ui::design(w.viewport_size().width) <= 720.;
        let mapping = tr(zh, "请求参数映射", "Request parameter mapping");
        let support = tr(zh, "思考能力", "Reasoning support");
        let mut result = panel().flex_none().p(unit(13.)).gap(unit(12.)).bg(p.card)
            .border_1().border_color(p.border.blend(p.outline.opacity(0.3))).rounded(unit(10.))
            .child(line().items_start().when(narrow,|d|d.flex_col())
                .child(panel().gap(unit(4.)).when(!narrow,|d|d.flex_1()).text_size(text(12.))
                    .child(tr(zh,"模型能力配置","Model capabilities"))
                    .child(div().truncate().text_size(text(11.)).text_color(p.muted).child(name.clone())))
                .child(line().flex_none().gap(unit(4.)).px(unit(7.)).py(unit(3.)).rounded_full()
                    .border_1().border_color(p.outline.opacity(0.5)).text_color(p.outline)
                    .text_size(text(10.)).font_weight(FontWeight::SEMIBOLD).child(icon("app-edit",13.,p.outline))
                    .child(tr(zh,"手动声明","Manual declaration"))))
            .child(help(tr(zh,"参考 OpenCode 的 capabilities/variants：能力按当前模型保存，思考参数映射和图片输入可在这里手动声明。","Modeled after OpenCode capabilities/variants: settings are saved per model, and you can declare the reasoning mapping and image input here.")))
            .child(line().gap(unit(10.)).when(narrow,|d|d.flex_col().items_stretch())
                .child(field_label(p,support).when(narrow,|d|d.flex_none()).child(mode.aria_label(support).disabled(busy)))
                .child(field_label(p,mapping).when(narrow,|d|d.flex_none()).child(param.aria_label(mapping).disabled(off||busy))));
        if !off {
            let mut efforts = line().gap(unit(6.)).flex_wrap();
            let selected = strings(&reasoning["efforts"]);
            for (i, effort) in EFFORTS.into_iter().enumerate() {
                let active = name.clone();
                let checked = selected.iter().any(|s| s == effort);
                efforts = efforts.child(
                    p.action_button(("model-effort", i))
                        .aria_selected(checked)
                        .disabled(busy)
                        .toolbar_label(effort)
                        .h(unit(29.))
                        .min_w(unit(48.))
                        .px(unit(10.))
                        .rounded(unit(7.))
                        .border_1()
                        .border_color(if checked { p.outline } else { p.border })
                        .when(checked, |b| {
                            b.bg(p.outline.opacity(0.12)).text_color(p.outline)
                        })
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            ws.modify_caps(generation, &active, cx, |c| {
                                toggle(&mut c["reasoning"]["efforts"], effort, !checked)
                            })
                        })),
                );
            }
            result = result.child(
                field_label(p, tr(zh, "可用思考档位", "Available reasoning levels"))
                    .flex_none()
                    .child(help(tr(
                        zh,
                        "只显示你勾选的值；“自动”始终由客户端保留。",
                        "Only checked values are exposed; Auto is always kept by the client.",
                    )))
                    .child(efforts),
            );
            if reasoning["mode"] == "budget" {
                let mut fields = line().gap(unit(7.)).flex_wrap();
                for (effort, key) in EFFORTS[1..].iter().zip(BUDGET) {
                    if selected.iter().any(|s| s == effort) {
                        let initial = reasoning["budgets"][*effort]
                            .as_u64()
                            .map(|n| n.to_string())
                            .unwrap_or_default();
                        fields = fields.child(
                            field_label(p, effort)
                                .gap(unit(4.))
                                .min_w(unit(92.))
                                .child(self.settings_input(key, effort, &initial, false, w, cx)),
                        );
                    }
                }
                result=result.child(field_label(p,tr(zh,"思考预算（tokens）","Reasoning budgets (tokens)")).flex_none()
                    .child(help(tr(zh,"仅预算模式使用；留空时使用对应档位的默认预算。","Used only in budget mode; blank values use the default budget for that level."))).child(fields));
            }
        }
        Some(
            div().flex_none().child(result.id("model-manual").test_support().child(
                crate::ui::selection::SelectionControl::new("model-image")
                    .checked(
                        strings(&caps["inputModalities"])
                            .iter()
                            .any(|s| s == "image"),
                    )
                    .disabled(busy)
                    .label(tr(zh, "支持图片输入（视觉 / 多模态）", "Accepts image input (vision / multimodal)"))
                    .on_change(cx.listener(move |ws, flag: &bool, _, cx| {
                        ws.modify_caps(generation, &name, cx, |c| {
                            toggle(&mut c["inputModalities"], "image", *flag)
                        })
                    })),
            ).child(help(tr(zh,"声明该模型能接收图片内容，作为后续图片消息和模型选择的能力依据；当前 Copilot 输入仍为文本。","Declare that the model accepts image content for future image messages and model selection; Copilot input is currently text-only.")).ml(unit(22.)))),
        )
    }
}
