use super::{controls::*, *};
use gpui_kit::component::{Disableable, WindowExt, button::ButtonVariant, checkbox::Checkbox};

fn new_provider() -> Value {
    json!({"name":"","kind":"openai-compatible-chat","baseUrl":"","model":"","enabled":true,"isDefault":false,"allowNoAuth":false,"allowInsecureHttp":false})
}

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

    fn save_provider(&mut self, cx: &mut Context<Self>) {
        let mut provider = self.settings.draft.clone();
        for key in ["name", "baseUrl", "model"] {
            provider[key] = self.settings.text(key, cx).trim().into();
        }
        let mut payload = json!({"provider":provider});
        let secret = self.settings.text("apiKey", cx);
        if !secret.is_empty() {
            payload["secrets"] = json!({"apiKey":secret});
        }
        let result = serde_json::from_value(payload)
            .map_err(|e| e.to_string())
            .and_then(|input| {
                commands::app_save_ai_provider(self.store.app.clone(), input)
                    .map_err(|e| e.to_string())
            });
        match result {
            Ok(provider) => {
                self.settings.clear_secrets();
                self.settings.draft = json!(provider);
                self.settings.feedback = Some(tr(self.zh, "已保存服务商", "Provider saved").into());
                cx.notify();
            }
            Err(e) => self.show_error(e, cx),
        }
    }

    pub(super) fn ai_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        if self.settings.providers.is_none() {
            self.settings.providers = Some(
                match commands::app_list_ai_providers(self.store.app.clone()) {
                    Ok(list) => list,
                    Err(e) => return panel().child(hint(p, e.to_string())),
                },
            );
        }
        let providers = self.settings.providers.as_deref().unwrap_or_default();
        if self.settings.draft.is_null() {
            self.settings.draft = providers
                .iter()
                .find(|v| v.is_default)
                .or_else(|| providers.first())
                .map(|v| json!(v))
                .unwrap_or_else(new_provider);
        }
        let mut list = section(p, tr(zh, "AI 服务商", "AI providers"));
        for (i, provider) in providers.iter().enumerate() {
            let active = self.settings.draft["id"] == provider.id;
            let id = provider.id.clone();
            let draft = json!(provider);
            list = list.child(
                row(p, provider.name.clone(), provider.model.clone())
                    .child(
                        Button::new(("select-provider", i))
                            .small()
                            .label(tr(zh, "编辑", "Edit"))
                            .when(active, |b| b.primary())
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                ws.settings.clear_secrets();
                                ws.settings.draft = draft.clone();
                                cx.notify();
                            })),
                    )
                    .child(
                        Button::new(("remove-provider", i))
                            .small()
                            .label(tr(zh, "删除", "Delete"))
                            .on_click(cx.listener(move |ws, _, w, cx| {
                                let id = id.clone();
                                ws.confirm_settings(
                                    tr(zh, "删除服务商", "Delete provider"),
                                    tr(
                                        zh,
                                        "将一并移除服务商的凭据。",
                                        "The provider credentials will also be removed.",
                                    ),
                                    w,
                                    cx,
                                    move |ws, _, cx| match commands::app_delete_ai_provider(
                                        ws.store.app.clone(),
                                        id.clone(),
                                    ) {
                                        Ok(_) => {
                                            ws.settings.clear_secrets();
                                            cx.notify();
                                        }
                                        Err(e) => ws.show_error(e.to_string(), cx),
                                    },
                                );
                            })),
                    ),
            );
        }
        let editor = section(p, tr(zh, "服务商配置", "Provider configuration"))
            .child(self.draft_field("name", tr(zh, "名称", "Name"), false, w, cx))
            .child(row(p, tr(zh, "类型", "Type"), "").child(select(
                "provider-kind",
                self.settings.draft["kind"].clone(),
                vec![
                    (json!("openai-compatible-chat"), "OpenAI Chat".into()),
                    (json!("openai-responses"), "OpenAI Responses".into()),
                    (json!("anthropic-messages"), "Anthropic Messages".into()),
                ],
                p,
                cx,
                |ws, v, _, cx| {
                    ws.settings.draft["kind"] = v;
                    cx.notify();
                },
            )))
            .child(self.draft_field("baseUrl", "Base URL", false, w, cx))
            .child(self.draft_field("model", tr(zh, "模型", "Model"), false, w, cx))
            .child(self.draft_field(
                "apiKey",
                tr(
                    zh,
                    "API Key（留空保留已存密钥）",
                    "API Key (blank keeps the saved key)",
                ),
                true,
                w,
                cx,
            ))
            .child(
                line()
                    .flex_wrap()
                    .child(self.draft_checkbox("enabled", tr(zh, "启用", "Enabled"), cx))
                    .child(self.draft_checkbox(
                        "isDefault",
                        tr(zh, "设为默认", "Default provider"),
                        cx,
                    )),
            )
            .child(
                line()
                    .child(
                        p.action_button("new-ai-provider")
                            .label(tr(zh, "新建服务商", "New provider"))
                            .on_click(cx.listener(|ws, _, _, cx| {
                                ws.settings.clear_secrets();
                                ws.settings.draft = new_provider();
                                cx.notify();
                            })),
                    )
                    .child(
                        p.action_button("save-ai-provider")
                            .primary()
                            .label(tr(zh, "保存", "Save"))
                            .on_click(cx.listener(|ws, _, _, cx| ws.save_provider(cx))),
                    ),
            );
        panel().child(list).child(editor)
    }
    pub(super) fn update_settings(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        panel().child(section(p,tr(zh,"应用更新","App updates"))
            .child(row(p,tr(zh,"当前版本","Current version"),"").child(format!("v{}",self.store.version())))
            .child(self.pref_check("autoCheckUpdates",tr(zh,"启动时自动检查","Automatically check on startup"),tr(zh,"适用于支持自动更新的发行版。GPUI 开发版请手动查看发布页。","Applies to builds with the updater. Check releases manually on GPUI development builds."),cx))
            .child(self.pref_select("updateChannel",tr(zh,"更新通道","Update channel"),"",vec![(json!("stable"),tr(zh,"稳定版","Stable").into()),(json!("beta"),tr(zh,"最新版本（含测试版）","Latest including beta").into())],cx))
            .child(line().child(p.action_button("release-page").primary().label(tr(zh,"查看发布页","View releases")).on_click(|_,_,cx|cx.open_url("https://github.com/St0ff3l/fileterm/releases")))))
    }
    pub(super) fn log_settings(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let mut categories = section(p, tr(zh, "诊断日志", "Diagnostic logging"));
        if let Some(items) = self.store.preferences["diagnosticLogCategories"].as_object() {
            for (i, (key, val)) in items.iter().enumerate() {
                let key = key.clone();
                categories = categories.child(
                    row(p, key.clone(), "").child(
                        Checkbox::new(("log-category", i))
                            .checked(val == true)
                            .on_click(cx.listener(move |ws, value: &bool, w, cx| {
                                ws.set_preference(
                                    json!({"diagnosticLogCategories":{(key.clone()):value}}),
                                    w,
                                    cx,
                                )
                            })),
                    ),
                );
            }
        }
        panel()
            .child(
                section(p, tr(zh, "日志", "Logs"))
                    .child(self.pref_check(
                        "basicLoggingEnabled",
                        tr(zh, "基础日志", "Basic logging"),
                        "",
                        cx,
                    ))
                    .child(
                        line().child(
                            p.action_button("open-log-folder")
                                .label(tr(zh, "打开日志目录", "Open logs folder"))
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    match fileterm_lib::storage::state_path(&ws.store.app) {
                                        Ok(file) => {
                                            let path = file.with_file_name("logs");
                                            if let Err(e) = std::fs::create_dir_all(&path) {
                                                ws.show_error(e.to_string(), cx);
                                            } else {
                                                cx.open_with_system(&path);
                                            }
                                        }
                                        Err(e) => ws.show_error(e.to_string(), cx),
                                    }
                                })),
                        ),
                    ),
            )
            .child(categories)
    }
}
