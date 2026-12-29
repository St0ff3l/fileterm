mod credentials;
mod fields;
mod indicator;
mod network;
mod options;
mod picker;
mod preferences;
mod segments;
mod tags;
mod terminal;
mod view;

use std::{collections::HashMap, time::Duration};

use crate::ui::select::Choice;
use fileterm_lib::{commands, services, storage};
use gpui_kit::{Context, FocusHandle, Window};
use serde_json::{Value, json};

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
    cooldown: bool,
    keys: Vec<Value>,
    proxies: Vec<Value>,
    tunnels: Vec<Value>,
    endpoints: Vec<Value>,
    scanning: bool,
}

fn protocol(form: &Value) -> &str {
    if form["type"] == "ssh" && form["authType"] == "sshConfig" {
        "ssh-config"
    } else {
        form["type"].as_str().unwrap_or("ssh")
    }
}

fn new_form(kind: &str, defaults: &Value) -> Value {
    let (kind, auth) = match kind {
        "ssh-config" => ("ssh", "sshConfig"),
        _ => (kind, "password"),
    };
    let port = match kind {
        "ftp" => 21,
        "telnet" => 23,
        "serial" => 0,
        "rdp" => 3389,
        "vnc" => 5900,
        _ => 22,
    };
    let mut form = json!({
        "type": kind, "group":"默认", "name":"", "host":"", "port":port,
        "deviceRole":"server", "username":"", "encoding":"UTF-8", "tags":[],
        "remotePath":match kind {"ssh" | "sftp" => ".", "ftp" => "/", _ => "" },
        "filePaneMode":"local", "localPath":"", "note":""
    });
    if matches!(kind, "ssh" | "sftp" | "ftp" | "telnet") {
        form["reconnectMode"] = "none".into();
        form["connectTimeoutSeconds"] = 30.into();
        form["operationTimeoutSeconds"] = 60.into();
        form["keepaliveEnabled"] = true.into();
        form["keepaliveIntervalSeconds"] = 30.into();
        form["keepaliveMaxMisses"] = 3.into();
    }
    match kind {
        "ssh" | "sftp" => {
            form["authType"] = auth.into();
            form["sftpEnabled"] = true.into();
            if kind == "ssh" {
                form["deviceMode"] = "server".into();
                form["followShellCwd"] = true.into();
                for field in [
                    "terminalCommandCompletion",
                    "resourceMonitoringMetrics",
                    "resourceMonitoringMetricOrder",
                    "enableExecChannel",
                    "enableResourceMonitoring",
                    "useEmptyPassword",
                    "reconnectMode",
                    "legacyAlgorithms",
                    "resourceMonitoringIntervalSeconds",
                ] {
                    if let Some(value) = defaults.get(field) {
                        form[field] = value.clone();
                    }
                }
            } else {
                form["enableExecChannel"] = false.into();
                form["enableResourceMonitoring"] = false.into();
            }
        }
        "ftp" => {
            form["secure"] = false.into();
            form["securityMode"] = "none".into();
            form["transferMode"] = "passive".into();
        }
        "telnet" => {
            form["terminalType"] = "xterm-256color".into();
            form["crNul"] = true.into();
            form["newlineMode"] = "crlf".into();
        }
        "serial" => {
            form["baudRate"] = 115200.into();
            form["dataBits"] = 8.into();
            form["stopBits"] = 1.into();
            form["parity"] = "none".into();
            form["flowControl"] = "none".into();
        }
        _ => {}
    }
    form
}

fn saved_form(profile: &Value, defaults: &Value) -> Value {
    let mut form = profile.clone();
    if let Some(overrides) = profile["connectionOverrides"].as_object() {
        for (key, value) in overrides {
            form[key] = value.clone();
        }
    }
    if form["type"] == "ftp" && form["securityMode"].is_null() {
        form["securityMode"] = if form["secure"] == true {
            "explicit"
        } else {
            "none"
        }
        .into();
    }
    if form["type"] == "ssh" && form["followShellCwd"].is_null() {
        form["followShellCwd"] =
            matches!(form["remotePath"].as_str(), None | Some("" | "." | "/")).into();
    }
    if let Value::Object(fallback) = new_form(protocol(profile), defaults) {
        for (key, value) in fallback {
            // Existing hosts inherit metrics until those are explicitly configured.
            if !matches!(
                key.as_str(),
                "resourceMonitoringMetrics" | "resourceMonitoringMetricOrder"
            ) && form.get(&key).is_none()
            {
                form[key] = value;
            }
        }
    }
    // A creation default must never discard a saved password on a legacy profile.
    if profile["hasSavedPassword"] == true && profile["useEmptyPassword"].is_null() {
        form["useEmptyPassword"] = false.into();
    }
    // Stored keys come from the current library at submit time. A key in the
    // draft must come from an explicit trust decision for that draft.
    forget_test_fingerprints(&mut form);
    form
}

fn forget_test_fingerprints(form: &mut Value) {
    if let Some(form) = form.as_object_mut() {
        form.remove("trustedHostFingerprint");
        form.remove("rdpFingerprint");
    }
}

impl Editor {
    pub(crate) fn accept_test_fingerprint(&mut self, request: &Value) {
        let rdp = request["protocol"] == "rdp";
        let profile = request["profileId"].as_str().unwrap_or_default();
        let port = self.form["port"]
            .as_u64()
            .or_else(|| self.form["port"].as_str()?.trim().parse().ok());
        let Ok(address) = normalize_host(self.form["host"].as_str().unwrap_or_default()) else {
            return;
        };
        if request["kind"] != "host-verification"
            || !request["tabId"]
                .as_str()
                .is_some_and(|id| id.starts_with("connection-test-"))
            || request["authenticationTarget"] == "jump-host"
            || ((!rdp || !profile.is_empty()) && profile != self.editing_id().unwrap_or_default())
            || request["fingerprint"].as_str().is_none_or(str::is_empty)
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
    }

    fn editing_id(&self) -> Option<&str> {
        self.editing
            .as_ref()
            .filter(|(_, kind)| self.form["type"] == *kind)
            .map(|(id, _)| id.as_str())
    }

    fn change(&mut self, key: &'static str, value: Value) {
        self.feedback = None;
        if self.change_network(key, &value) {
            return;
        }
        if key == "endpoint" {
            self.pick_endpoint(&value);
            return;
        }
        if key == "lowResource" {
            let enabled = value == true;
            for name in ["enableExecChannel", "enableResourceMonitoring"] {
                self.change(name, (!enabled && self.defaults[name] != false).into());
            }
            self.form["sftpEnabled"] = (!enabled).into();
            self.form["connectTimeoutSeconds"] = if enabled {
                self.form["connectTimeoutSeconds"]
                    .as_u64()
                    .unwrap_or(30)
                    .max(60)
            } else {
                30
            }
            .into();
            return;
        }
        if key == "protocol" {
            let kind = value.as_str().unwrap_or("ssh");
            if protocol(&self.form) == kind {
                return;
            }
            self.endpoints.clear();
            self.scanning = false;
            let mut next = self.drafts.remove(kind).unwrap_or_else(|| {
                let mut form = new_form(kind, &self.defaults);
                for field in ["name", "group", "deviceRole", "tags", "note"] {
                    form[field] = self.form[field].clone();
                }
                if let Some((_, original)) = &self.editing
                    && form["type"] != *original
                {
                    let source = self
                        .drafts
                        .get(original)
                        .or_else(|| self.drafts.get("ssh-config"))
                        .unwrap_or(&self.form);
                    let name = source["name"].as_str().unwrap_or_default();
                    form["name"] =
                        format!("{name} · {}", form["type"].as_str().unwrap().to_uppercase())
                            .into();
                }
                form
            });
            if next["host"] != self.form["host"] {
                forget_test_fingerprints(&mut next);
                next["host"] = self.form["host"].clone();
            }
            self.drafts.insert(
                protocol(&self.form).into(),
                std::mem::replace(&mut self.form, next),
            );
            self.revision = storage::new_id("draft");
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
            self.form["secure"] = (value != "none").into();
            if value == "implicit" && self.form["port"] == 21 {
                self.form["port"] = 990.into();
            } else if value != "implicit" && self.form["port"] == 990 {
                self.form["port"] = 21.into();
            }
            self.revision = storage::new_id("draft");
        }
        if key == "devicePath" {
            for field in [
                "deviceSerialNumber",
                "deviceVendorId",
                "deviceProductId",
                "devicePortType",
            ] {
                self.form[field] = Value::Null;
            }
        }
        if matches!(key, "host" | "port" | "jumpProfileId" | "jumpProfileIds")
            && value != self.form[key]
        {
            forget_test_fingerprints(&mut self.form);
        }
        if key == "useEmptyPassword" && value == true {
            self.change("password", Value::Null);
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

    fn payload(&self, zh: bool) -> Result<Value, String> {
        let mut form = self.form.clone();
        network::normalize_proxy(&mut form, zh)?;
        if form["authType"] == "privateKey"
            && form["privateKeyId"].as_str().is_none_or(str::is_empty)
        {
            return Err(tr(zh, "请选择 SSH 私钥", "Select an SSH key").into());
        }
        if form["securityMode"] == "implicit"
            && (form["proxyProfileId"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
                || form["proxy"]["type"]
                    .as_str()
                    .is_some_and(|kind| kind != "none"))
        {
            return Err(tr(
                zh,
                "隐式 FTPS 不支持代理",
                "Implicit FTPS does not support proxies",
            )
            .into());
        }
        for (key, min, max) in [
            ("port", 0, 65535),
            ("baudRate", 1, u64::from(u32::MAX)),
            ("connectTimeoutSeconds", 5, 300),
            ("operationTimeoutSeconds", 5, 3600),
            ("keepaliveIntervalSeconds", 5, 3600),
            ("keepaliveMaxMisses", 1, 32),
            ("reconnectMaxAttempts", 0, u64::from(u32::MAX)),
            ("dataBits", 5, 8),
            ("stopBits", 1, 2),
            ("resourceMonitoringIntervalSeconds", 1, 60),
            ("serialCharDelayMs", 0, 60_000),
            ("serialLineDelayMs", 0, 60_000),
            ("serialReceiveIdleTimeoutMs", 250, 600_000),
            ("serialWriteTimeoutMs", 250, 600_000),
            ("serialTransferMaxFileBytes", 1 << 20, 64 << 30),
            ("serialTransferMaxBatchBytes", 1 << 20, 256 << 30),
            ("serialTransferMaxFiles", 1, 4096),
        ] {
            if let Some(s) = form[key].as_str() {
                let number = s
                    .trim()
                    .parse::<u64>()
                    .ok()
                    .filter(|n| (min..=max).contains(n))
                    .ok_or_else(|| format!("{key} · {min}–{max}"))?;
                form[key] = number.into();
            }
        }
        if let Some(name) = form["name"].as_str() {
            form["name"] = name.trim().into();
        }
        if form["type"] == "ssh"
            && form["followShellCwd"] == true
            && form["remotePath"]
                .as_str()
                .is_none_or(|path| path.trim().is_empty())
        {
            form["remotePath"] = ".".into();
        }
        if form["type"] == "serial" {
            form["host"] = "".into();
            form["port"] = 0.into();
            if form["serialTransferMaxFileBytes"]
                .as_u64()
                .unwrap_or(4 << 30)
                > form["serialTransferMaxBatchBytes"]
                    .as_u64()
                    .unwrap_or(16 << 30)
            {
                return Err(tr(
                    zh,
                    "批量传输上限应不小于单文件上限",
                    "Batch limit must cover at least one file",
                )
                .into());
            }
            if matches!(form["parity"].as_str(), Some("mark" | "space"))
                && !(cfg!(any(windows, target_os = "linux"))
                    || (cfg!(target_os = "macos") && form["dataBits"] == 7))
            {
                return Err(tr(
                    zh,
                    "当前平台与数据位不支持所选校验方式",
                    "Unsupported parity for this platform and data width",
                )
                .into());
            }
            if form["rs485Mode"] == "half-duplex"
                && (form["flowControl"] == "hardware"
                    || !cfg!(any(target_os = "linux", target_os = "macos")))
            {
                return Err(tr(
                    zh,
                    "当前平台或流控设置不支持半双工 RS-485",
                    "Half-duplex RS-485 is unavailable for this platform or flow control setting",
                )
                .into());
            }
        }
        Ok(form)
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
        if self.store.locked || !self.interactions.is_empty() {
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
            new_form("ssh", &defaults)
        };
        if copy {
            let name = form["name"].as_str().unwrap_or_default();
            form["name"] = format!("{name} ({})", tr(self.zh, "复制", "Copy")).into();
            if form["hasSavedPassword"] == true {
                form["copyPasswordFromProfileId"] = form["id"].clone();
            }
            if form["type"] == "ftp" {
                form["certificateFingerprint"] = Value::Null;
            }
            for key in [
                "hasSavedSudoPassword",
                "hasSavedSuPassword",
                "hasSavedOtpSecret",
            ] {
                form[key] = false.into();
            }
        }
        let app = &self.store.app;
        let mut feedback = None;
        let mut load = |result: Result<Vec<Value>, fileterm_lib::AppError>| {
            result.unwrap_or_else(|error| {
                feedback = Some(Err(error.to_string()));
                vec![]
            })
        };
        let keys = load(commands::app_list_ssh_keys(app.clone()));
        let proxies = load(services::proxies::list(app));
        let tunnels = load(services::tunnels::list(app))
            .into_iter()
            .filter(|t| t["type"] == "ssh")
            .collect();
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
            cooldown: false,
            keys,
            proxies,
            tunnels,
            endpoints: Vec::new(),
            scanning: false,
        });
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
        if !self.interactions.is_empty()
            || self.editor.as_ref().is_some_and(|editor| editor.testing)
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
        if self.store.locked || editor.testing || (test && editor.cooldown) {
            return;
        }
        let zh = self.zh;
        let id = editor.editing_id().map(str::to_owned);
        let payload = editor.payload(zh);
        if !test {
            match payload.and_then(|input| self.store.save_profile(id.as_deref(), input)) {
                Err(error) => editor.feedback = Some(Err(error)),
                Ok(id) => {
                    if let Some(profile) = self.store.profiles.iter().find(|p| p["id"] == id) {
                        editor.form = saved_form(profile, &editor.defaults);
                        editor.editing =
                            Some((id, profile["type"].as_str().unwrap_or_default().into()));
                        editor.drafts.clear();
                        editor.revision = storage::new_id("draft");
                        editor.feedback = Some(Ok(tr(zh, "连接已保存", "Connection saved").into()));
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
                cx.notify();
                return;
            }
        };
        editor.testing = true;
        editor.feedback = None;
        let revision = editor.revision.clone();
        let task = self.store.runtime.spawn(commands::app_test_connection(
            self.store.app.clone(),
            "main".into(),
            id,
            input,
        ));
        let success = if editor.form["type"] == "ssh" {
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
        let focus = editor.focus.clone();
        cx.spawn(async move |view, cx| {
            let result = task
                .await
                .map_err(|e| e.to_string())
                .and_then(|tested| tested.map_err(|e| e.to_string()));
            let _ = view.update(cx, |view, cx| {
                if let Some(editor) = &mut view.editor
                    && editor.revision == revision
                {
                    editor.testing = false;
                    editor.cooldown = true;
                    editor.feedback = Some(result.map(|_| success.to_owned()));
                    cx.notify();
                }
            });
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
        cx.notify();
    }
}

#[cfg(test)]
mod tests;
