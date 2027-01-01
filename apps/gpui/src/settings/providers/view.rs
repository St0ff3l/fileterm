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
        let loading = self
            .settings
            .pending
            .get("ai")
            .is_some_and(|t| t.action == op.id());
        let zh = self.zh;
        let title = if loading {
            match op {
                Action::Save => tr(zh, "保存中…", "Saving…"),
                Action::Delete => tr(zh, "删除中…", "Deleting…"),
                Action::Test => tr(zh, "测试中…", "Testing…"),
                Action::Models => tr(zh, "刷新中…", "Refreshing…"),
                Action::Load => title,
            }
        } else {
            title
        };
        let p = self.palette;
        p.action_button(op.id())
            .when(op == Action::Test, |b| {
                b.child(icon("app-flash", 14., p.text))
            })
            .when(op == Action::Save, |b| {
                b.child(icon("app-save", 14., p.on_accent))
            })
            .when(op == Action::Delete, |b| {
                b.ghost()
                    .text_color(p.danger)
                    .border_1()
                    .border_color(p.danger.opacity(0.3))
                    .child(icon("app-trash", 14., p.danger))
            })
            .when(op == Action::Models, |b| {
                b.h(unit(28.))
                    .px(unit(10.))
                    .gap(unit(6.))
                    .child(icon("app-refresh", 14., self.palette.text))
                    .child(crate::ui::button::Size::Small.label(title).strong())
            })
            .when(op != Action::Models, |b| b.panel_label(title))
            .disabled(busy)
            .when(
                matches!(op, Action::Delete | Action::Test | Action::Save),
                |b| b.min_w(unit(82.)),
            )
            .loading(op == Action::Load && loading)
            .when(op == Action::Save, |b| b.primary())
            .on_click(cx.listener(move |ws, _, w, cx| {
                if !ws.ai_current(generation) {
                    return;
                }
                if op == Action::Delete {
                    ws.confirm_provider_delete(w, cx);
                } else {
                    ws.provider_action(op, cx)
                }
            }))
    }

    fn confirm_provider_delete(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(id) = self.settings.draft["id"].as_str().map(str::to_owned) else {
            return;
        };
        let name = self.settings.text("name", cx);
        let name = if name.is_empty() { &id } else { &name };
        let description = format!("确定要删除 Provider \"{name}\" 吗？删除后不可恢复。");
        let generation = self.settings.generation;
        let owner = cx.weak_entity();
        let zh = self.zh;
        let dialog = w.open_alert_dialog(cx, move |dialog, w, cx| {
            let owner = owner.clone();
            let id = id.clone();
            let busy = owner
                .upgrade()
                .is_some_and(|v| v.read(cx).settings.pending());
            crate::ui::confirm::action(dialog, cx, "删除 Provider 确认", Some(description.clone()))
                .in_window(w)
                .ok_text(tr(zh, "删除", "Delete"))
                .ok_variant(gpui_kit::component::button::ButtonVariant::Danger)
                .cancel_text(tr(zh, "取消", "Cancel"))
                .submitting(busy)
                .on_cancel(move |_, _, _| !busy)
                .on_ok(move |_, _, cx| {
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.ai_current(generation) && ws.settings.draft["id"] == id {
                            ws.provider_action(Action::Delete, cx);
                        }
                    });
                    false
                })
        });
        self.settings.ai.delete_dialog = Some((w.window_handle(), dialog));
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
                .child(p.action_button("new-provider").disabled(busy).panel_label(tr(zh,"+ 新建 Provider","+ New provider"))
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
        let clear = self.settings.ai.clear_key;
        let mut header = line().justify_between().child("API Key");
        if self.settings.ai.has_key {
            let button = p
                .action_button("clear-provider-key")
                .ghost()
                .disabled(busy)
                .h(unit(22.))
                .px(unit(8.))
                .gap(unit(4.))
                .when(!clear, |b| {
                    b.border_1()
                        .border_color(p.danger.opacity(0.3))
                        .text_color(p.danger)
                        .child(icon("app-trash", 13., p.danger))
                        .tooltip(tr(
                            zh,
                            "保存后会从本机凭据文件中移除该 Key。",
                            "Saving removes this key from the local credential file.",
                        ))
                })
                .sized_label(
                    crate::ui::button::Size::Small,
                    if clear {
                        "撤销"
                    } else {
                        tr(zh, "清除已保存的 API Key", "Clear saved API key")
                    },
                )
                .on_click(cx.listener(move |ws, _, _, cx| {
                    if ws.ai_current(generation) {
                        ws.settings.ai.clear_key = !clear;
                        ws.settings.fields.remove("apiKey");
                        cx.notify();
                    }
                }));
            header = header.child(
                line()
                    .gap(unit(4.))
                    .when(clear, |d| d.text_color(p.danger).child("保存时将清除 Key"))
                    .child(button),
            );
        }
        let key = panel()
            .flex_none()
            .gap(unit(6.))
            .child(header)
            .child(self.field_control("apiKey", "API Key", "", true, clear || busy, w, cx));
        let stacked = crate::ui::design(w.viewport_size().width) <= 780.;
        let mut toggles = panel().flex_none().gap(unit(8.));
        for pair in [
            (
                "enabled",
                tr(zh, "启用此 Provider", "Enable this Provider"),
                tr(
                    zh,
                    "禁用后不会成为默认 Provider，也不会被后续对话使用。",
                    "A disabled Provider cannot become the default or serve future chats.",
                ),
            ),
            (
                "isDefault",
                tr(zh, "设为默认 Provider", "Make default Provider"),
                tr(
                    zh,
                    "默认项必须处于已启用且可用状态。",
                    "The default must be enabled and usable.",
                ),
            ),
            (
                "allowNoAuth",
                tr(zh, "允许无 API Key", "Allow no API key"),
                tr(
                    zh,
                    "仅允许 localhost、127.0.0.0/8 或 ::1。",
                    "Only localhost, 127.0.0.0/8, or ::1 are allowed.",
                ),
            ),
            (
                "allowInsecureHttp",
                tr(zh, "允许 HTTP 连接", "Allow HTTP connection"),
                tr(
                    zh,
                    "必须单独确认；HTTP 不会自动启用。",
                    "This needs separate confirmation; HTTP is never enabled automatically.",
                ),
            ),
        ]
        .chunks(2)
        {
            let mut row = line()
                .gap(unit(8.))
                .items_stretch()
                .when(stacked, |d| d.flex_col());
            for &(field, label, detail) in pair {
                let change = cx.listener(move |ws, v: &bool, _, cx| {
                    if ws.ai_current(generation) {
                        ws.settings.draft[field] = json!(*v);
                        cx.notify();
                    }
                });
                let checkbox = crate::ui::selection::SelectionControl::new(field)
                    .label(label)
                    .disabled(busy)
                    .checked(self.settings.draft[field] == true)
                    .into_checkbox(w, cx, change)
                    .when(!stacked, |b| b.flex_1())
                    .min_w_0()
                    .items_start()
                    .gap(unit(9.))
                    .px(unit(11.))
                    .py(unit(10.))
                    .border_1()
                    .border_color(p.border)
                    .rounded(unit(9.))
                    .bg(p.card)
                    .child(
                        panel()
                            .flex_1()
                            .gap(unit(3.))
                            .text_size(crate::ui::text(12.))
                            .child(label)
                            .child(
                                hint(p, detail)
                                    .text_size(crate::ui::text(10.))
                                    .line_height(crate::ui::text(14.)),
                            ),
                    );
                row = row.child(checkbox);
            }
            toggles = toggles.child(row);
        }
        panel().flex_none().gap(unit(14.)).child(url).child(key).child(toggles)
            .when(self.settings.draft["allowInsecureHttp"]==true,|d|d.child(
                hint(p,tr(zh,"HTTP 传输可能被窃听或篡改。仅在你明确确认风险时使用。","HTTP traffic can be intercepted or altered. Use it only when you explicitly accept the risk."))
                .id("ai-http-warning").test_support().role(Role::Alert)
                .px(unit(11.)).py(unit(9.)).border_1().border_color(p.warning.opacity(0.55))
                .rounded(unit(9.)).bg(p.warning.opacity(0.1)).text_color(p.muted)
            ))
            .child(line().border_1().border_color(p.border).rounded(unit(12.)).p(unit(14.)).bg(p.card)
                .child(icon("app-key",16.,p.text))
                .child(panel().flex_1().gap(unit(4.)).child(tr(zh,"隐私与执行边界","Privacy and execution boundaries"))
                    .child(hint(p,tr(zh,"API Key 保存在本机应用数据目录并依赖用户目录权限隔离；测试不发送对话历史或终端内容。","API keys stay in local app data and rely on per-user filesystem access; tests send neither history nor terminal content.")))))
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
        let setup = self.provider_setup(w, cx);
        let caps = self.model_capabilities(w, cx);
        let credentials = self.provider_credentials(w, cx);
        let actions = line()
            .flex_none()
            .gap(unit(8.))
            .min_h(unit(36.))
            .justify_end()
            .when(self.settings.draft["id"].is_string(), |d| {
                d.child(self.provider_button(Action::Delete, tr(zh, "删除", "Delete"), cx))
            })
            .child(self.provider_button(Action::Test, tr(zh, "测试连接", "Test connection"), cx))
            .child(self.provider_button(
                Action::Save,
                tr(zh, "保存 Provider", "Save Provider"),
                cx,
            ));
        let stacked = crate::ui::design(w.viewport_size().width) <= 780.;
        let hint=hint(p,tr(zh,"测试只发送固定小请求（最多 8 tokens），不含历史或终端内容，可能产生少量费用。","The test sends one fixed small request (at most 8 tokens), without history or terminal content. It may incur a small charge."))
            .text_size(crate::ui::text(11.)).line_height(crate::ui::text(16.5)).min_h(unit(33.)).min_w_0()
            .when(!stacked,|d|d.flex_1());
        panel()
            .gap(unit(14.))
            .child(setup)
            .children(caps)
            .child(credentials)
            .child(
                line()
                    .flex_none()
                    .pt(unit(2.))
                    .when(stacked, |d| d.flex_col().items_stretch())
                    .child(hint)
                    .child(actions),
            )
    }
}
