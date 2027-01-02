mod credentials;
mod diagnostics;
pub(crate) use diagnostics::localize as localize_connection_error;
mod draft;
pub(crate) mod feedback;
pub(crate) mod fields;
mod forwards;
mod indicator;
pub(crate) mod interfaces;
mod jump;
pub(crate) mod key_import;
pub(crate) mod network;
mod options;
pub(crate) use options::rdp_standard_hint;
mod picker;
mod preferences;
#[cfg(all(test, target_os = "macos"))]
pub(crate) mod profile_previews;
pub(crate) mod routing;
mod segments;
pub(crate) mod shared_routes;
mod svn;
pub(crate) mod svn_cli;
mod tags;
mod terminal;
mod trust;
pub(crate) use trust::same_endpoint;
mod trust_card;
mod view;

use std::{collections::HashMap, time::Duration};

use crate::ui::select::Choice;
use draft::{forget_test_fingerprints, new_form, saved_form};
use fileterm_lib::{commands, services, storage};
use gpui_kit::{Context, FocusHandle, Window};
use serde_json::Value;

use crate::{Workspace, store::normalize_host, tr};

pub(crate) struct Editor {
    form: Value,
    defaults: Value,
    drafts: HashMap<String, Value>,
    editing: Option<(String, String)>,
    section: &'static str,
    show_low_resource_help: bool,
    pub(crate) focus: FocusHandle,
    previous_focus: Option<FocusHandle>,
    revision: String,
    feedback: Option<Result<String, String>>,
    testing: bool,
    pub(crate) test_id: Option<String>,
    pending_test_result: Option<(String, Result<String, String>)>,
    pin_clearing: bool,
    saved_rdp_pin: Option<String>,
    cooldown: bool,
    keys: Vec<Value>,
    key_notice: Option<Result<String, String>>,
    key_import: Option<key_import::KeyImport>,
    alias_revision: u64,
    svn_password_revision: u64,
    proxies: Vec<Value>,
    interfaces: interfaces::Interfaces,
    tunnels: Vec<Value>,
    has_http_tunnels: bool,
    routing: routing::State,
    endpoints: Vec<Value>,
    endpoint_version: String,
    watch: Option<String>,
    _picker_lifetime: gpui_kit::Subscription,
    endpoint_error: Option<String>,
    scan: Option<picker::Scan>,
    picker: Option<String>,
}

fn protocol(form: &Value) -> &str {
    if form["type"] == "ssh" && form["authType"] == "sshConfig" {
        "ssh-config"
    } else {
        form["type"].as_str().unwrap_or("ssh")
    }
}

impl Editor {
    pub(crate) fn busy(&self) -> bool {
        self.testing || self.pin_clearing
    }

    fn change_metric(&mut self, revision: &str, field: &'static str, value: Value) -> bool {
        if self.busy()
            || self.revision != revision
            || self.form["type"] != "ssh"
            || self.form["deviceMode"] == "network-device"
            || self.form["enableResourceMonitoring"] == false
            || !matches!(
                field,
                "resourceMonitoringMetrics" | "resourceMonitoringMetricOrder"
            )
            || !value.is_array()
        {
            return false;
        }
        self.change(field, value);
        true
    }

    pub(crate) fn accept_test_fingerprint(&mut self, request: &Value) {
        let rdp = request["protocol"] == "rdp";
        let profile = request["profileId"].as_str().unwrap_or_default();
        let port = draft::effective_port(&self.form);
        let Ok(address) = normalize_host(self.form["host"].as_str().unwrap_or_default()) else {
            return;
        };
        if !self.testing
            || request["tabId"].as_str() != self.test_id.as_deref()
            || request["kind"] != "host-verification"
            || !matches!(
                request["protocol"].as_str(),
                None | Some("ssh" | "sftp" | "rdp")
            )
            || !request["tabId"]
                .as_str()
                .is_some_and(|id| id.starts_with("connection-test-"))
            || request["authenticationTarget"] == "jump-host"
            || ((!rdp || !profile.is_empty()) && profile != self.editing_id().unwrap_or_default())
            || address.is_empty()
            || request["fingerprint"]
                .as_str()
                .is_none_or(|pin| pin.trim().is_empty())
            || normalize_host(request["host"].as_str().unwrap_or_default()).ok() != Some(address)
            || port.is_none()
            || request["port"].as_u64() != port
        {
            return;
        }
        let field = match (rdp, self.form["type"].as_str()) {
            (false, Some("ssh" | "sftp")) => "trustedHostFingerprint",
            (true, Some("rdp")) => "rdpFingerprint",
            _ => return,
        };
        self.form[field] = request["fingerprint"].clone();
        if !rdp && self.editing_id().is_some() {
            // SSH and SSH Config can hold drafts of the same stored endpoint.
            for saved in self.drafts.values_mut() {
                if same_endpoint(&self.form, saved) {
                    saved[field] = request["fingerprint"].clone();
                }
            }
        }
    }

    fn finish_test(
        &mut self,
        revision: &str,
        locked: bool,
        result: Result<String, String>,
    ) -> bool {
        if !self.testing || self.revision != revision {
            return false;
        }
        self.testing = false;
        self.test_id = None;
        self.cooldown = !locked;
        self.feedback = (!locked).then_some(result);
        true
    }

    // The opening indicator also belongs to the source row for Copy and edit.
    pub(crate) fn profile_id(&self) -> Option<&str> {
        self.form["id"].as_str()
    }

    fn editing_id(&self) -> Option<&str> {
        self.editing
            .as_ref()
            .filter(|(_, kind)| self.form["type"] == *kind)
            .map(|(id, _)| id.as_str())
    }

    fn change(&mut self, key: &'static str, value: Value) {
        if self.busy() {
            return;
        }
        self.feedback = None;
        if matches!(key, "authType" | "protocol" | "privateKeyId") {
            self.key_import = None;
            self.key_notice = None;
        }
        if key == "host"
            && protocol(&self.form) == "ssh-config"
            && (self.form["name"] == self.form["host"]
                || self.form["name"]
                    .as_str()
                    .is_none_or(|s| s.trim().is_empty()))
        {
            self.form["name"] = value.clone();
            self.alias_revision = self.alias_revision.wrapping_add(1);
        }
        if self.form["type"] == "svn" && matches!(key, "remotePath" | "username") {
            self.edit_svn_identity(key, value);
            return;
        }
        if self.change_network(key, &value) {
            return;
        }
        if key == "endpoint" {
            self.pick_endpoint(&value);
            return;
        }
        if key == "tunnelProfileId" {
            self.set_tunnel(&value);
            return;
        }
        if key == "privateKeyId" && value.as_str().is_some_and(|v| !v.is_empty()) {
            self.form["privateKeyPath"] = Value::Null;
        }
        if key == "deviceMode"
            && value == "network-device"
            && self.form["networkDeviceVendor"].is_null()
        {
            self.form["networkDeviceVendor"] = "auto".into();
        }
        if key == "lowResource" {
            if self.form["type"] != "ssh" || self.form["deviceMode"] == "network-device" {
                return;
            }
            let enabled = value == true;
            for name in ["enableExecChannel", "enableResourceMonitoring"] {
                self.change(name, (!enabled && self.defaults[name] != false).into());
            }
            self.form["sftpEnabled"] = (!enabled).into();
            self.form["connectTimeoutSeconds"] = if enabled {
                draft::number(&self.form["connectTimeoutSeconds"])
                    .unwrap_or(30)
                    .max(60)
            } else {
                30
            }
            .into();
            self.revision = storage::new_id("draft");
            return;
        }
        if key == "protocol" {
            self.switch_protocol(value.as_str().unwrap_or_default());
            return;
        }
        if key == "rdpMode" {
            self.form["rdpStandardSecurity"] = (value == "standard").into();
            self.form["rdpTlsOnly"] = match value.as_str() {
                Some("nla") => false.into(),
                Some("tls" | "tls-prompt") => true.into(),
                _ => Value::Null,
            };
            self.form["rdpPromptForLogin"] = (value == "tls-prompt").into();
            return;
        }
        if key == "securityMode" {
            let port = draft::number(&self.form["port"]);
            self.form["secure"] = (value != "none").into();
            if value == "none" {
                self.form["certificateFingerprint"] = "".into();
            }
            if value == "implicit" && port == Some(21) {
                self.form["port"] = 990.into();
            } else if value != "implicit" && port == Some(990) {
                self.form["port"] = 21.into();
            }
            self.revision = storage::new_id("draft");
        }
        if key == "devicePath" {
            // Rebuild just the picker. A manual edit clears any previous USB identity.
            if self.form[key] != value {
                self.endpoint_version = storage::new_id("endpoints");
            }
            self.form["deviceSerialNumber"] = "".into();
            for field in ["deviceVendorId", "deviceProductId", "devicePortType"] {
                self.form[field] = Value::Null;
            }
        }
        if draft::endpoint_changed(&self.form, key, &value) {
            forget_test_fingerprints(&mut self.form);
        }
        if key == "useEmptyPassword" && value == true {
            self.change("password", "".into());
            self.revision = storage::new_id("draft");
        }
        if key == "password"
            && value.as_str().is_some_and(|s| !s.is_empty())
            && self.form["useEmptyPassword"] == true
        {
            self.change("useEmptyPassword", false.into());
        }
        if key == "password" && value.is_null() {
            self.revision = storage::new_id("draft");
        }
        if let Some(overrides) = self
            .form
            .get_mut("connectionOverrides")
            .and_then(Value::as_object_mut)
        {
            overrides.remove(key);
        }
        self.form[key] = value;
    }
}

impl Workspace {
    pub(crate) fn edit_profile(
        &mut self,
        id: Option<String>,
        copy: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.store.locked || self.active_prompt(window.window_handle()).is_some() {
            return;
        }
        if self.editor.is_some() {
            if let Some(child) = self.editor_window {
                let _ = child.update(cx, |_, w, _| w.activate_window());
            }
            return;
        }
        let defaults = self.store.preferences["connectionDefaults"].clone();
        let mut form = if let Some(id) = &id {
            let Some(profile) = self.store.profiles.iter().find(|p| p["id"] == *id) else {
                return self
                    .show_error(tr(self.zh, "连接不存在", "Connection not found").into(), cx);
            };
            saved_form(profile, &defaults)
        } else {
            let mut form = new_form("ssh", &defaults);
            form["group"] = tr(self.zh, "默认", "Default").into();
            form
        };
        if copy {
            draft::prepare_copy(&mut form, self.zh);
        }
        let app = &self.store.app;
        let mut feedback = None;
        let mut load = |result: Result<Vec<Value>, fileterm_lib::AppError>| {
            result.unwrap_or_else(|error| {
                feedback = Some(Err(error.to_string()));
                vec![]
            })
        };
        let (keys, key_notice) = key_import::library(commands::app_list_ssh_keys(app.clone()));
        let proxies = load(services::proxies::list(app));
        let tunnels = load(services::tunnels::list(app));
        let has_http_tunnels = tunnels.iter().any(|t| t["type"] == "http");
        let tunnels = tunnels.into_iter().filter(|t| t["type"] == "ssh").collect();
        let saved_rdp_pin = id
            .as_ref()
            .filter(|_| !copy && form["type"] == "rdp")
            .and_then(|id| self.store.profiles.iter().find(|p| p["id"] == *id))
            .and_then(trust::rdp_pin)
            .map(str::to_owned);
        self.editor = Some(Editor {
            editing: id
                .filter(|_| !copy)
                .map(|id| (id, form["type"].as_str().unwrap_or_default().to_owned())),
            form,
            defaults,
            drafts: HashMap::new(),
            section: "general",
            show_low_resource_help: false,
            focus: cx.focus_handle(),
            previous_focus: window.focused(cx),
            revision: storage::new_id("draft"),
            feedback,
            testing: false,
            test_id: None,
            pending_test_result: None,
            pin_clearing: false,
            saved_rdp_pin,
            cooldown: false,
            keys,
            key_notice,
            key_import: None,
            alias_revision: 0,
            svn_password_revision: 0,
            proxies,
            interfaces: Default::default(),
            tunnels,
            has_http_tunnels,
            routing: Default::default(),
            endpoints: Vec::new(),
            endpoint_version: String::new(),
            watch: None,
            _picker_lifetime: Self::observe_picker_lock(cx),
            endpoint_error: None,
            scan: None,
            picker: None,
        });
        if let Some(editor) = &mut self.editor {
            editor.refresh_forwards();
        }
        self.watch_endpoints(cx);
        self.open_editor_window(window, cx);
        if !self.editor_opening
            && self.editor_window.is_none()
            && let Some(editor) = &self.editor
        {
            window.focus(&editor.focus, cx);
        }
        cx.notify();
    }

    pub(crate) fn close_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.active_prompt(window.window_handle()).is_some()
            || self.editor.as_ref().is_some_and(Editor::busy)
        {
            return;
        }
        let previous = self.editor.take().and_then(|editor| editor.previous_focus);
        if self.editor_window.take().is_some() {
            window.remove_window();
        } else if let Some(focus) = previous {
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    fn submit_editor(&mut self, test: bool, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if self.store.locked
            || editor.busy()
            || editor.key_import.is_some()
            || editor.routing.busy()
            || (test && editor.cooldown)
        {
            return;
        }
        let zh = self.zh;
        // The modal checks the jump route before starting a test. Only
        // failures after that point count towards the retry delay.
        if let Some(error) = editor.jump_error(&self.store.profiles, zh) {
            editor.section = "network";
            editor.feedback = Some(Err(error));
            cx.notify();
            return;
        }
        let id = editor
            .editing_id()
            .filter(|_| !test || !editor.svn_credentials_changed(&self.store.profiles))
            .map(str::to_owned);
        let payload = editor.submission(&self.store.profiles, test, zh);
        if !test {
            match payload.and_then(|input| {
                editor.check_rdp_pin(&mut self.store, zh)?;
                self.store.save_profile(id.as_deref(), input)
            }) {
                Err(error) => editor.feedback = Some(Err(error)),
                Ok(id) => {
                    if let Some(profile) = self.store.profiles.iter().find(|p| p["id"] == id) {
                        if editor.editing_id() != Some(id.as_str()) {
                            editor.routing = Default::default();
                        }
                        editor.form = saved_form(profile, &editor.defaults);
                        editor.saved_rdp_pin = trust::rdp_pin(profile).map(str::to_owned);
                        editor.editing =
                            Some((id, profile["type"].as_str().unwrap_or_default().into()));
                        editor.drafts.clear();
                        editor.scan = None;
                        editor.picker = None;
                        editor.revision = storage::new_id("draft");
                        editor.feedback = Some(Ok(tr(zh, "连接已保存", "Connection saved").into()));
                        let revision = editor.revision.clone();
                        cx.spawn(async move|ws,cx|{
                            cx.background_executor().timer(Duration::from_millis(2500)).await;
                            let _=ws.update(cx,|ws,cx|{
                                if let Some(e)=&mut ws.editor && e.revision==revision && !e.testing && matches!(&e.feedback,Some(Ok(message)) if message==tr(zh,"连接已保存","Connection saved")) {
                                    e.feedback=None;cx.notify();
                                }
                            });
                        }).detach();
                        if editor.section == "network" && !editor.routing_ready() {
                            self.run_route(routing::Action::Read, cx);
                        }
                    } else {
                        editor.feedback = Some(Err(tr(
                            zh,
                            "找不到刚保存的连接",
                            "Saved connection not found",
                        )
                        .into()));
                    }
                }
            }
            cx.notify();
            return;
        }
        let input = match payload.and_then(|input| self.store.profile_input(id.as_deref(), input)) {
            Ok(input) => input,
            Err(error) => {
                editor.feedback = Some(Err(error));
                editor.cooldown = true;
                Self::reset_test_cooldown(editor.focus.clone(), cx);
                cx.notify();
                return;
            }
        };
        editor.testing = true;
        let test_id = storage::new_id("connection-test");
        editor.test_id = Some(test_id.clone());
        editor.feedback = None;
        let revision = editor.revision.clone();
        // The test harness drives the same busy, completion and retry paths
        // without scheduling a connection on the service runtime.
        let serial = editor.form["type"] == "serial";
        let svn = editor.form["type"] == "svn";
        let task = (!cfg!(test)).then(|| {
            let app = self.store.app.clone();
            self.store.runtime.spawn(async move {
                commands::app_test_connection_with_id(app, "main".into(), id, input, Some(test_id))
                    .await
                    .map_err(|error| error.to_string())
            })
        });
        let success = if matches!(editor.form["type"].as_str(), Some("rdp" | "vnc")) {
            tr(
                zh,
                "已通过连接检查。打开会话时将验证账号密码。",
                "Connection check passed. Credentials are verified when you open the session.",
            )
        } else if editor.form["type"] == "ssh" {
            tr(
                zh,
                "SSH 认证成功。终端将在打开连接时验证。",
                "SSH authentication succeeded. The terminal is checked when you connect.",
            )
        } else {
            tr(
                zh,
                "连接测试成功，可以保存。",
                "Connection test succeeded. You can save it.",
            )
        };
        cx.spawn(async move |view, cx| {
            let result = match task {
                Some(task) => task.await.unwrap_or_else(|error| Err(error.to_string())),
                None => Ok(()),
            };
            let _ = view.update(cx, |view, cx| {
                let result = result.map(|_| success.to_owned()).map_err(|error| {
                    if serial {
                        draft::serial::test_failure(
                            &error,
                            zh,
                            view.store.preferences["maskConnectionAddresses"] == true,
                        )
                    } else {
                        diagnostics::test_failure(&error, zh, svn)
                    }
                });
                view.finish_editor_test(revision, result, cx);
            });
        })
        .detach();
        cx.notify();
    }

    pub(crate) fn editor_test_finishing(&self, test_id: &str) -> bool {
        self.editor.as_ref().is_some_and(|editor| {
            editor.test_id.as_deref() == Some(test_id) && editor.pending_test_result.is_some()
        })
    }

    pub(crate) fn finish_pending_editor_test(&mut self, cx: &mut Context<Self>) {
        if let Some((revision, result)) = self
            .editor
            .as_mut()
            .and_then(|e| e.pending_test_result.take())
        {
            self.finish_editor_test(revision, result, cx);
        }
    }

    fn finish_editor_test(
        &mut self,
        revision: String,
        result: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor.as_ref() else {
            return;
        };
        if !editor.testing || editor.revision != revision {
            return;
        }
        let test_id = editor.test_id.clone();
        if test_id
            .as_deref()
            .is_some_and(|id| self.interactions.iter().any(|item| item.busy_for_test(id)))
        {
            self.editor.as_mut().unwrap().pending_test_result = Some((revision, result));
            let id = test_id.expect("a busy test has an identifier");
            let owner = self.editor_window.unwrap_or(self.main_window);
            cx.spawn(async move |view, cx| {
                cx.background_executor()
                    .timer(Duration::from_secs(30))
                    .await;
                let _ = view.update(cx, |ws, cx| {
                    if !ws.editor_test_finishing(&id) {
                        return;
                    }
                    if let Some((_, result)) = ws
                        .editor
                        .as_mut()
                        .and_then(|editor| editor.pending_test_result.as_mut())
                    {
                        *result = Err(tr(
                            ws.zh,
                            "连接确认未能及时完成，请重试。",
                            "Connection confirmation did not complete in time. Please try again.",
                        )
                        .into());
                    }
                    let weak = cx.weak_entity();
                    cx.defer(move |cx| {
                        let _ = owner.update(cx, |_, w, cx| {
                            let _ = weak.update(cx, |ws, cx| ws.end_test_interactions(&id, w, cx));
                        });
                    });
                });
            })
            .detach();
            return;
        }
        let editor = self.editor.as_mut().unwrap();
        if !editor.finish_test(&revision, self.store.locked, result) {
            return;
        }
        // The worker may save trust for an existing profile before authentication fails.
        if !self.store.locked
            && editor.editing_id().is_some()
            && matches!(editor.form["type"].as_str(), Some("ssh" | "sftp"))
            && editor.form["trustedHostFingerprint"]
                .as_str()
                .is_some_and(|pin| !pin.is_empty())
            && self.store.reload().is_err()
            && matches!(editor.feedback, Some(Ok(_)))
        {
            editor.feedback = Some(Err(tr(
                self.zh,
                "无法刷新主机指纹，请重新打开连接配置。",
                "Could not refresh the host fingerprint. Reopen the connection settings.",
            )
            .into()));
        }
        if editor.cooldown {
            Self::reset_test_cooldown(editor.focus.clone(), cx);
        }
        if let Some(test_id) = test_id {
            let owner = self.editor_window.unwrap_or(self.main_window);
            let weak = cx.weak_entity();
            cx.defer(move |cx| {
                let _ = owner.update(cx, |_, w, cx| {
                    let _ = weak.update(cx, |ws, cx| {
                        ws.end_test_interactions(&test_id, w, cx);
                    });
                });
            });
        }
        cx.notify();
    }

    fn reset_test_cooldown(focus: FocusHandle, cx: &mut Context<Self>) {
        cx.spawn(async move |view, cx| {
            cx.background_executor().timer(Duration::from_secs(5)).await;
            let _ = view.update(cx, |view, cx| {
                if let Some(editor) = &mut view.editor
                    && editor.focus == focus
                {
                    editor.cooldown = false;
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

#[cfg(test)]
mod tests;

impl Workspace {
    pub(crate) fn create_svn(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.editor.is_some() {
            return;
        }
        self.edit_profile(None, false, w, cx);
        if let Some(e) = &mut self.editor {
            e.switch_protocol("svn");
            cx.notify();
        }
    }
}
