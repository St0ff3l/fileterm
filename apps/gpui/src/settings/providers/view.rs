use super::*;
use crate::ui::PanelButton as _;

impl Workspace {
    pub(super) fn provider_button(
        &self,
        op: Action,
        title: &'static str,
        cx: &Context<Self>,
    ) -> Button {
        let generation = self.settings.generation;
        let busy = self.settings.pending();
        self.palette
            .action_button(op.id())
            .when(op == Action::Models, |b| {
                b.px(unit(10.))
                    .gap(unit(6.))
                    .child(icon("app-refresh", 14., self.palette.text))
                    .child(
                        div()
                            .text_size(crate::ui::text(11.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(title),
                    )
            })
            .when(op != Action::Models, |b| b.panel_label(title))
            .disabled(busy)
            .loading(
                self.settings
                    .pending
                    .get("ai")
                    .is_some_and(|t| t.action == op.id()),
            )
            .when(op == Action::Save, |b| b.primary())
            .on_click(cx.listener(move |ws, _, w, cx| {
                if !ws.ai_current(generation) {
                    return;
                }
                if op == Action::Delete {
                    let id = ws.settings.draft["id"].clone();
                    ws.confirm_settings(
                        title,
                        tr(
                            ws.zh,
                            "将一并移除服务商凭据，请确认删除。",
                            "Delete this provider and its saved credentials?",
                        ),
                        w,
                        cx,
                        move |ws, _, cx| {
                            if ws.settings.draft["id"] == id {
                                ws.provider_action(op, cx)
                            }
                        },
                    );
                } else {
                    ws.provider_action(op, cx)
                }
            }))
    }

    fn provider_setup(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (zh, p, busy) = (self.zh, self.palette, self.settings.pending());
        let generation = self.settings.generation;
        let mut providers = vec![(json!(""), tr(zh, "新建 Provider", "New provider").into())];
        providers.extend(self.settings.providers.iter().flatten().map(|saved| {
            let label = if saved.is_default {
                format!("{} · {}", saved.name, tr(zh, "默认", "Default"))
            } else if !saved.enabled {
                format!("{} · {}", saved.name, tr(zh, "停用", "Disabled"))
            } else {
                saved.name.clone()
            };
            (json!(saved.id), label)
        }));
        let choose = select(
            "ai-provider",
            json!(self.settings.draft["id"].as_str().unwrap_or_default()),
            providers,
            p,
            cx,
            move |ws, v, _, cx| {
                if ws.ai_current(generation) {
                    ws.select_provider(v.as_str().filter(|s| !s.is_empty()), cx)
                }
            },
        );
        let mut suggestions = vec![(
            json!(""),
            tr(zh, "自定义配置", "Custom configuration").into(),
        )];
        suggestions.extend(capabilities::presets().iter().map(|preset| {
            let label = match preset["id"].as_str() {
                Some("ollama-local") => tr(zh, "Ollama（本地）", "Ollama (local)"),
                Some("lm-studio-local") => tr(zh, "LM Studio（本地）", "LM Studio (local)"),
                _ => preset["name"].as_str().unwrap_or_default(),
            };
            (preset["id"].clone(), label.to_owned())
        }));
        let preset = select(
            "ai-preset",
            json!(self.settings.ai.preset.as_deref().unwrap_or_default()),
            suggestions,
            p,
            cx,
            move |ws, v, _, cx| {
                if ws.ai_current(generation)
                    && let Some(id) = v.as_str()
                {
                    ws.apply_preset(id, cx)
                }
            },
        );
        let kind = select(
            "ai-kind",
            self.settings.draft["kind"].clone(),
            model::KINDS
                .map(|(k, v)| {
                    let label = match k {
                        "openai-compatible-chat" if zh => {
                            "OpenAI-compatible Chat (OpenAI 兼容对话协议)"
                        }
                        "openai-responses" if zh => "OpenAI Responses (OpenAI 官方结构化响应协议)",
                        "anthropic-messages" if zh => "Anthropic Messages (Claude 官方消息协议)",
                        _ => v,
                    };
                    (json!(k), label.into())
                })
                .to_vec(),
            p,
            cx,
            move |ws, v, _, cx| {
                if ws.ai_current(generation) && model::KINDS.iter().any(|(k, _)| v == *k) {
                    ws.settings.draft["kind"] = v;
                    ws.settings.ai.preset = None;
                    ws.clear_budgets();
                    cx.notify();
                }
            },
        );
        let saved = self
            .settings
            .providers
            .iter()
            .flatten()
            .find(|item| self.settings.draft["id"] == item.id);
        let status = match saved {
            Some(provider) if provider.usable => tr(zh, "Provider 已就绪", "Provider ready"),
            Some(_) => tr(zh, "Provider 需要补全配置", "Provider needs configuration"),
            None => tr(zh, "尚未配置 Provider", "No provider configured"),
        };
        let preview = model::preview(&self.settings.text("baseUrl", cx), self.settings.draft["kind"].as_str().unwrap_or_default())
            .map(|url| format!("{} · {url}", tr(zh,"请求地址预览","Request URL")))
            .unwrap_or_else(|| tr(zh,"支持 OpenAI-compatible Chat、OpenAI Responses 和 Anthropic Messages 的配置与连通性测试。","Configure and test OpenAI-compatible Chat, OpenAI Responses and Anthropic Messages.").to_owned());
        let keyed = self.settings.ai.has_key;
        let summary = line()
            .p(unit(14.))
            .rounded(unit(12.))
            .border_1()
            .border_color(p.border)
            .bg(p.card)
            .child(
                div()
                    .size(unit(32.))
                    .rounded(unit(10.))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .bg(p.accent_muted)
                    .child(icon("material-auto_awesome", 18., p.highlight)),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(unit(4.))
                    .child(
                        div()
                            .text_size(crate::ui::text(12.))
                            .line_height(crate::ui::text(14.))
                            .font_weight(FontWeight::BOLD)
                            .child(status),
                    )
                    .child(
                        hint(p, preview)
                            .line_height(crate::ui::text(16.5))
                            .text_size(crate::ui::text(11.)),
                    ),
            )
            .child(
                div()
                    .text_size(crate::ui::text(11.))
                    .text_color(if keyed { p.success } else { p.muted })
                    .child(if keyed {
                        tr(zh, "Key 已保存", "Key saved")
                    } else {
                        tr(zh, "界面预览", "UI preview")
                    }),
            );
        let stacked = crate::ui::design(w.viewport_size().width) <= 780.;
        // The first track takes 9/20 of the space after the 16px column gap.
        let first_column = || {
            div().min_w_0().flex_none().w_full().when(!stacked, |d| {
                d.w(gpui_kit::relative(0.45)).pr(unit(16. * 0.45))
            })
        };
        let fields = line()
            .gap(unit(0.))
            .when(stacked, |row| row.flex_col().gap(unit(14.)))
            .child(first_column().child(self.draft_field(
                "name",
                tr(zh, "Provider 名称", "Provider name"),
                false,
                w,
                cx,
            )))
            .child(
                field_label(p, tr(zh, "Provider 类型", "Provider type"))
                    .when(stacked, |d| d.flex_none().w_full())
                    .when(!stacked, |d| d.pl(unit(16. * 0.55)))
                    .child(kind.disabled(busy)),
            );
        let models = first_column().child(self.model_editor(w, cx));
        section(p,"AI Provider")
            .child(tools_hint(w,p,tr(zh,"Provider 配置和连接测试由本机服务处理；API Key 不会返回给界面。","Provider configuration and connection tests run in the local service. API keys never return to the renderer.")))
            .child(summary)
            .child(field_label(p,tr(zh,"已配置的 Provider","Configured providers")).flex_none().child(line()
                .child(div().flex_1().min_w_0().child(if busy{choose.compact(true)}else{choose}))
                .child(p.action_button("new-provider").disabled(busy).label(tr(zh,"+ 新建 Provider","+ New provider"))
                    .on_click(cx.listener(move|ws,_,_,cx|if ws.ai_current(generation){ws.select_provider(None,cx)})))))
            .child(div().flex().flex_col().gap(unit(16.)).mt(unit(8.))
                .child(field_label(p,tr(zh,"快速预设","Preset")).flex_none()
                    .child(if busy{preset.compact(true)}else{preset})
                    .child(hint(p,tr(zh,"选择常用模板后会填入名称、类型、Endpoint 与推荐模型，替换已选模型。API Key 仍需手动填写。","A preset resets the model list and keeps the pending key and enabled state."))))
                .child(fields).child(models))
    }

    fn provider_credentials(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let (zh, p, busy) = (self.zh, self.palette, self.settings.pending());
        let generation = self.settings.generation;
        let url = self.draft_field("baseUrl", "API Endpoint", false, w, cx);
        let preview = model::preview(
            &self.settings.text("baseUrl", cx),
            self.settings.draft["kind"].as_str().unwrap_or_default(),
        );
        let clear = self.settings.ai.clear_key;
        let title = if clear {
            tr(
                zh,
                "保存时将清除 API Key",
                "The saved API key will be cleared on save",
            )
        } else if self.settings.ai.has_key {
            tr(
                zh,
                "API Key（留空保留原密钥）",
                "API key (blank keeps saved key)",
            )
        } else {
            "API Key"
        };
        let mut key_row = line().child(field_label(p, title).child(self.field_control(
            "apiKey",
            title,
            "",
            true,
            clear || busy,
            w,
            cx,
        )));
        if self.settings.ai.has_key {
            key_row = key_row.child(
                p.action_button("clear-provider-key")
                    .disabled(busy)
                    .label(if clear {
                        tr(zh, "撤销", "Undo")
                    } else {
                        tr(zh, "清除密钥", "Clear key")
                    })
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.ai_current(generation) {
                            ws.settings.ai.clear_key = !clear;
                            ws.settings.fields.remove("apiKey");
                            cx.notify();
                        }
                    })),
            );
        }
        panel().flex_none().gap(unit(14.)).child(url)
            .when_some(preview,|d,v|d.child(hint(p,v)))
            .child(key_row)
            .child(line().flex_wrap()
                .child(self.draft_checkbox("enabled",tr(zh,"启用","Enabled"),cx))
                .child(self.draft_checkbox("isDefault",tr(zh,"默认服务商","Default provider"),cx))
                .child(self.draft_checkbox("allowNoAuth",tr(zh,"允许本机免认证","Allow local no-auth"),cx))
                .child(self.draft_checkbox("allowInsecureHttp",tr(zh,"允许不安全的 HTTP","Allow insecure HTTP"),cx)))
            .when(self.settings.draft["allowInsecureHttp"]==true,|d|d.child(hint(p,tr(zh,"HTTP 可能泄露密钥和请求内容。","HTTP can expose keys and request content."))))
            .child(hint(p,tr(zh,"测试会向当前地址发送测试请求。请先确认服务和模型。","Testing sends a request to the configured endpoint. Verify the provider and model first.")))
    }

    pub(in crate::settings) fn ai_settings(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let (zh, p) = (self.zh, self.palette);
        if self.settings.providers.is_none() {
            if self.settings.draft["loadFailed"] != true && !self.settings.pending() {
                self.provider_action(Action::Load, cx)
            }
            let body = section(p, tr(zh, "AI 服务商", "AI providers"));
            return body.child(self.provider_button(
                Action::Load,
                if self.settings.pending() {
                    tr(zh, "正在加载…", "Loading…")
                } else {
                    tr(zh, "重新加载", "Reload")
                },
                cx,
            ));
        }
        let generation = self.settings.generation;
        let id = self.settings.draft["id"].as_str().map(str::to_owned);
        let setup = self.provider_setup(w, cx);
        let caps = self.model_capabilities(w, cx);
        let credentials = self.provider_credentials(w, cx);
        let mut actions = line().flex_wrap();
        if id.is_some() {
            actions = actions.child(self.provider_button(
                Action::Delete,
                tr(zh, "删除服务商", "Delete provider"),
                cx,
            ));
        }
        panel()
            .gap(unit(14.))
            .child(setup)
            .children(caps)
            .child(credentials)
            .child(
                actions
                    .child(self.provider_button(
                        Action::Test,
                        tr(zh, "测试服务", "Test provider"),
                        cx,
                    ))
                    .child(self.provider_button(Action::Save, tr(zh, "保存", "Save"), cx))
                    .child(
                        p.action_button("cancel-provider")
                            .panel_label(tr(zh, "取消更改", "Cancel changes"))
                            .disabled(self.settings.pending())
                            .on_click(cx.listener(move |ws, _, _, cx| {
                                if ws.ai_current(generation) {
                                    ws.select_provider(id.as_deref(), cx)
                                }
                            })),
                    ),
            )
    }
}
