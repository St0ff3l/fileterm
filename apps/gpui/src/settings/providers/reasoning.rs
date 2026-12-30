use super::{capabilities::*, *};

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
        let (name, caps) = self.manual_caps(cx)?;
        let (p, zh, busy) = (self.palette, self.zh, self.settings.pending());
        let generation = self.settings.generation;
        let reasoning = &caps["reasoning"];
        let active = name.clone();
        let mode = select(
            "model-reasoning",
            reasoning["mode"].clone(),
            vec![
                (json!("none"), tr(zh, "不支持", "None").into()),
                (json!("effort"), tr(zh, "推理强度", "Effort").into()),
                (json!("budget"), tr(zh, "推理预算", "Budget").into()),
                (json!("toggle"), tr(zh, "开关", "Toggle").into()),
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
        let mut result = section(p, tr(zh, "当前模型能力", "Active model capabilities"))
            .child(hint(p, name.clone()))
            .child(
                row(p, tr(zh, "推理方式", "Reasoning mode"), "").child(if busy {
                    mode.compact(true)
                } else {
                    mode
                }),
            )
            .child(
                row(p, tr(zh, "请求参数", "Request parameter"), "").child(if off || busy {
                    param.compact(true)
                } else {
                    param
                }),
            );
        if !off {
            let mut efforts = line().flex_wrap();
            let selected = strings(&reasoning["efforts"]);
            for (i, effort) in EFFORTS.into_iter().enumerate() {
                let active = name.clone();
                efforts = efforts.child(
                    crate::ui::selection::SelectionControl::new(("model-effort", i))
                        .checked(selected.iter().any(|s| s == effort))
                        .disabled(busy)
                        .label(effort)
                        .on_change(cx.listener(move |ws, flag: &bool, _, cx| {
                            ws.modify_caps(generation, &active, cx, |c| {
                                toggle(&mut c["reasoning"]["efforts"], effort, *flag)
                            })
                        })),
                );
            }
            result = result.child(efforts);
            if reasoning["mode"] == "budget" {
                let mut fields = line().flex_wrap();
                for (effort, key) in EFFORTS[1..].iter().zip(BUDGET) {
                    if selected.iter().any(|s| s == effort) {
                        let initial = reasoning["budgets"][*effort]
                            .as_u64()
                            .map(|n| n.to_string())
                            .unwrap_or_default();
                        fields = fields.child(
                            field_label(p, effort)
                                .min_w(unit(112.))
                                .child(self.settings_input(key, effort, &initial, false, w, cx)),
                        );
                    }
                }
                result=result.child(hint(p,tr(zh,"每档预算范围 1–1,000,000，留空使用服务默认值。","Budgets range from 1 to 1,000,000. Leave blank to use provider defaults."))).child(fields);
            }
        }
        Some(
            result.child(
                crate::ui::selection::SelectionControl::new("model-image")
                    .checked(
                        strings(&caps["inputModalities"])
                            .iter()
                            .any(|s| s == "image"),
                    )
                    .disabled(busy)
                    .label(tr(zh, "支持图像输入", "Image input"))
                    .on_change(cx.listener(move |ws, flag: &bool, _, cx| {
                        ws.modify_caps(generation, &name, cx, |c| {
                            toggle(&mut c["inputModalities"], "image", *flag)
                        })
                    })),
            ),
        )
    }
}
