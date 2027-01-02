//! Provider settings own ephemeral inputs. Only the public catalog is shared
//! with Copilot. Network operations require an explicit test or refresh.
use super::{controls::*, *};
use fileterm_lib::{runtime::AppHandle, services::ai::AiProviderSummary};
use gpui_kit::component::{Disableable, WindowExt};
pub(super) use model::Form;
use model::{from_saved, payload, strings};

pub(crate) mod capabilities;
mod model;
mod models;
mod reasoning;
#[cfg(test)]
mod tests;
mod view;

pub(crate) struct ProvidersChanged;
impl EventEmitter<ProvidersChanged> for Workspace {}

#[derive(PartialEq, Eq, Clone, Copy)]
enum Action {
    Load,
    Save,
    Delete,
    Models,
    Test,
}
impl Action {
    fn id(self) -> &'static str {
        match self {
            Self::Load => "load-providers",
            Self::Save => "save-provider",
            Self::Delete => "delete-provider",
            Self::Models => "refresh-models",
            Self::Test => "test-provider",
        }
    }
}

enum Reply {
    Providers(Vec<AiProviderSummary>, Option<String>),
    Models(Vec<String>),
    Test(String),
}

async fn execute(app: AppHandle, op: Action, input: Value) -> Result<Reply, String> {
    let invalid = |_: serde_json::Error| "AI_PROVIDER_INVALID_CONFIG".to_string();
    let failed = |e: fileterm_lib::AppError| e.to_string();
    match op {
        Action::Load => commands::app_list_ai_providers(app)
            .map(|v| Reply::Providers(v, None))
            .map_err(failed),
        Action::Save => {
            let saved = commands::app_save_ai_provider(
                app.clone(),
                serde_json::from_value(input).map_err(invalid)?,
            )
            .map_err(failed)?;
            let list = commands::app_list_ai_providers(app)
                .map_err(|_| "AI_PROVIDER_SAVED_RELOAD_FAILED".to_owned())?;
            Ok(Reply::Providers(list, Some(saved.id)))
        }
        Action::Delete => {
            commands::app_delete_ai_provider(app, input.as_str().unwrap_or_default().to_owned())
                .map(|v| Reply::Providers(v, None))
                .map_err(failed)
        }
        Action::Models => {
            commands::app_list_ai_models(app, serde_json::from_value(input).map_err(invalid)?)
                .await
                .map(|rows| {
                    Reply::Models(
                        rows.into_iter()
                            .map(|v| v.id)
                            .filter(|v| {
                                !v.trim().is_empty()
                                    && v.len() <= 240
                                    && !v.chars().any(char::is_control)
                            })
                            .collect(),
                    )
                })
                .map_err(failed)
        }
        Action::Test => {
            commands::app_test_ai_provider(app, serde_json::from_value(input).map_err(invalid)?)
                .await
                .map(|result| Reply::Test(result.message))
                .map_err(failed)
        }
    }
}

fn failure(error: &str, zh: bool) -> &'static str {
    if error.contains("SAVED_RELOAD_FAILED") {
        tr(
            zh,
            "服务商已保存，但重新读取失败。请重新加载。",
            "Provider saved, but refresh failed. Reload providers.",
        )
    } else if error.contains("DUPLICATE") || error.contains("CONFLICT") {
        tr(zh, "该名称已被占用。", "This provider name is in use.")
    } else if error.contains("KEY") || error.contains("401") || error.contains("403") {
        tr(
            zh,
            "请检查 API Key 和访问权限。",
            "Check the API key and permissions.",
        )
    } else if error.contains("URL") {
        tr(zh, "服务地址无效。", "Invalid provider URL.")
    } else if error.contains("TIMEOUT") {
        tr(zh, "服务请求超时。", "Provider request timed out.")
    } else {
        tr(
            zh,
            "操作失败，请检查配置后重试。",
            "Request failed. Check the configuration and retry.",
        )
    }
}

impl Workspace {
    #[cfg(all(test, any(windows, target_os = "linux")))]
    pub(crate) fn load_empty_provider_fixture(&mut self, cx: &mut Context<Self>) {
        let ticket = self.settings.pending["ai"];
        self.provider_reply(ticket, Action::Load, Ok(Reply::Providers(vec![], None)), cx);
    }

    fn ai_current(&self, generation: u64) -> bool {
        self.settings_current(generation) && self.settings.tab == "ai" && !self.settings.pending()
    }

    fn select_provider(&mut self, id: Option<&str>, cx: &mut Context<Self>) {
        if !self.ai_current(self.settings.generation) {
            return;
        }
        let Some(list) = self.settings.providers.take() else {
            return;
        };
        let selected = id.and_then(|key| list.iter().find(|p| p.id == key));
        if id.is_some() && selected.is_none() {
            self.settings.providers = Some(list);
            return;
        }
        let (draft, form) = from_saved(selected, list.is_empty());
        self.settings.clear_secrets();
        self.settings.providers = Some(list);
        self.settings.draft = draft;
        self.settings.ai = form;
        cx.notify();
    }

    fn apply_preset(&mut self, id: &str, cx: &mut Context<Self>) {
        if !self.ai_current(self.settings.generation) {
            return;
        }
        if self.settings.ai.apply_preset(&mut self.settings.draft, id) {
            self.settings.fields.retain(|&k, _| k == "apiKey");
            self.settings.feedback = None;
            cx.notify();
        }
    }

    fn provider_draft(&self, cx: &App) -> Value {
        let mut draft = self.settings.draft.clone();
        for key in ["name", "baseUrl"] {
            if self.settings.fields.contains_key(key) {
                draft[key] = self.settings.text(key, cx).into();
            }
        }
        draft
    }

    fn provider_action(&mut self, op: Action, cx: &mut Context<Self>) {
        if !self.ai_current(self.settings.generation) {
            return;
        }
        let input = match op {
            Action::Load => Value::Null,
            Action::Delete => {
                let id = self.settings.draft["id"].clone();
                if !self
                    .settings
                    .providers
                    .as_ref()
                    .is_some_and(|list| list.iter().any(|p| id == p.id))
                {
                    return;
                }
                id
            }
            _ => {
                if self.settings.providers.is_none() || !self.commit_budgets(cx) {
                    return;
                }
                let list = self.settings.providers.as_deref().unwrap();
                match payload(
                    self.provider_draft(cx),
                    self.settings.text("apiKey", cx),
                    self.settings.ai.clear_key,
                    list,
                    op,
                    self.zh,
                ) {
                    Ok(body) => body,
                    Err(reason) => {
                        self.settings.feedback = Some(reason.into());
                        cx.notify();
                        return;
                    }
                }
            }
        };
        let previous = self.settings.feedback.take();
        let Some(ticket) = self.settings.begin(op.id()) else {
            return;
        };
        cx.notify();
        if op != Action::Load {
            self.settings.feedback = previous;
        }
        if cfg!(test) {
            return;
        }
        let started = std::time::Instant::now();
        let app = self.store.app.clone();
        let job = self.store.runtime.spawn(execute(app, op, input));
        cx.spawn(async move |view, cx| {
            let result = job.await.unwrap_or_else(|_| Err(String::new()));
            if op != Action::Load
                && let Some(wait) =
                    std::time::Duration::from_millis(360).checked_sub(started.elapsed())
            {
                cx.background_executor().timer(wait).await;
            }
            let _ = view.update(cx, |ws, cx| ws.provider_reply(ticket, op, result, cx));
        })
        .detach();
    }

    fn provider_reply(
        &mut self,
        ticket: Ticket,
        op: Action,
        reply: Result<Reply, String>,
        cx: &mut Context<Self>,
    ) {
        if self.settings.pending.get("ai") != Some(&ticket) || ticket.action != op.id() {
            return;
        }
        let current = self.settings.release(ticket);
        cx.notify();
        if self.store.locked {
            return;
        }
        if matches!(op, Action::Save | Action::Delete)
            && (reply.is_ok()
                || reply
                    .as_ref()
                    .is_err_and(|e| e == "AI_PROVIDER_SAVED_RELOAD_FAILED"))
        {
            cx.emit(ProvidersChanged);
        }
        if !current || !self.ai_current(ticket.generation) {
            return;
        }
        if op == Action::Delete
            && reply.is_ok()
            && let Some((handle, dialog)) = self.settings.ai.delete_dialog.take()
        {
            cx.defer(move |cx| {
                let _ = handle.update(cx, |_, w, cx| w.close_dialog_by_id(dialog, cx));
            });
        }
        if op == Action::Save {
            self.settings.ai.clear_key = false;
            self.settings.fields.remove("apiKey");
        }
        let zh = self.zh;
        let feedback = match reply {
            Ok(Reply::Providers(list, id)) => {
                let selected = id
                    .filter(|id| list.iter().any(|p| p.id == *id))
                    .or_else(|| {
                        list.iter()
                            .find(|p| p.is_default)
                            .or(list.first())
                            .map(|p| p.id.clone())
                    });
                self.settings.providers = Some(list);
                self.select_provider(selected.as_deref(), cx);
                match op {
                    Action::Save => tr(
                        zh,
                        "Provider 已保存；API Key 不会再次显示。",
                        "Provider saved. The API key will not be shown again.",
                    ),
                    Action::Delete => tr(zh, "AI Provider 已删除。", "AI Provider deleted."),
                    _ => return,
                }
                .to_owned()
            }
            Ok(Reply::Models(choices)) => {
                let n = choices.len();
                self.settings.ai.suggest(choices);
                if n == 0 {
                    tr(
                        zh,
                        "Provider 没有返回可用模型；仍可手动输入模型 ID。",
                        "The Provider returned no models; you can still enter a model ID manually.",
                    )
                    .into()
                } else {
                    format!(
                        "{} ({n})",
                        tr(zh, "已获取最新模型列表", "Latest model list loaded")
                    )
                }
            }
            Ok(Reply::Test(message)) => message,
            Err(error) => {
                if op == Action::Load || error == "AI_PROVIDER_SAVED_RELOAD_FAILED" {
                    self.settings.providers = None;
                    self.settings.draft = json!({"loadFailed":true});
                    self.settings.fields.clear();
                }
                failure(&error, zh).into()
            }
        };
        self.settings.feedback = Some(feedback);
    }
}

impl Workspace {
    /// Setup and the sidebar header open the same provider form. Navigation
    /// keeps the chat entity alive so a settled draft can be resumed.
    pub(crate) fn open_provider_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        self.open_settings_window(w, cx);
        self.settings
            .search
            .update(cx, |s, cx| s.set_value("", w, cx));
        self.settings.select("ai");
        cx.notify();
    }
}
