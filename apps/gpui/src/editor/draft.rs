use super::{Editor, network, protocol};
use crate::tr;
use fileterm_lib::storage;
use serde_json::{Value, json};

pub(super) fn number(value: &Value) -> Option<u64> {
    value
        .as_u64()
        .or_else(|| value.as_str()?.trim().parse().ok())
}

fn default_port(kind: &str) -> u64 {
    if kind == "serial" {
        0
    } else if kind == "svn" {
        443
    } else {
        fileterm_core::default_network_port(kind)
    }
}

pub(super) fn new_form(kind: &str, defaults: &Value) -> Value {
    let (kind, auth) = match kind {
        "ssh-config" => ("ssh", "sshConfig"),
        _ => (kind, "password"),
    };
    let port = default_port(kind);
    let mut form = json!({
        "type": kind, "group":"默认", "name":"", "host":"", "port":port,
        "deviceRole":"server", "username":"", "encoding":"UTF-8", "tags":[],
        "remotePath":match kind {"ssh" | "sftp" => ".", "ftp" => "/", _ => "" },
        "filePaneMode":"local", "localPath":"", "note":""
    });
    if matches!(kind, "ssh" | "sftp" | "ftp" | "telnet") {
        form["reconnectMode"] = "none".into();
        form["reconnectMaxAttempts"] = 0.into();
        form["reconnectInitialDelayMs"] = 2000.into();
        form["reconnectMaxDelayMs"] = 30000.into();
        form["connectTimeoutSeconds"] = 30.into();
        form["operationTimeoutSeconds"] = 60.into();
        form["keepaliveEnabled"] = true.into();
        form["keepaliveIntervalSeconds"] = 30.into();
        form["keepaliveMaxMisses"] = 3.into();
    }
    match kind {
        "ssh" | "sftp" => {
            form["authType"] = auth.into();
            form["useEmptyPassword"] = defaults["useEmptyPassword"]
                .as_bool()
                .unwrap_or(false)
                .into();
            form["legacyAlgorithms"] = defaults["legacyAlgorithms"]
                .as_bool()
                .unwrap_or(false)
                .into();
            if let Some(mode) = defaults["reconnectMode"].as_str() {
                form["reconnectMode"] = mode.into();
            }
            form["sftpEnabled"] = true.into();
            if kind == "ssh" {
                form["deviceMode"] = "server".into();
                form["networkDeviceVendor"] = "auto".into();
                form["backspaceKey"] = "ASCII".into();
                form["deleteKey"] = "VT220".into();
                form["terminalCommandCompletion"] = true.into();
                form["enableExecChannel"] = true.into();
                form["enableResourceMonitoring"] = true.into();
                form["resourceMonitoringIntervalSeconds"] = 1.into();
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
            form["newlineMode"] = "none".into();
            form["inputMode"] = "text".into();
            form["outputMode"] = "text".into();
            form["dtrOnOpen"] = true.into();
            form["rs485Mode"] = "none".into();
            form["rs485RtsOnSend"] = true.into();
            form["rs485DelayRtsBeforeSendMs"] = 0.into();
            form["rs485DelayRtsAfterSendMs"] = 0.into();
            form["serialCharDelayMs"] = 0.into();
            form["serialLineDelayMs"] = 0.into();
            form["serialReceiveIdleTimeoutMs"] = 5000.into();
            form["serialWriteTimeoutMs"] = 30000.into();
            form["serialTransferMaxFileBytes"] = (4u64 << 30).into();
            form["serialTransferMaxBatchBytes"] = (16u64 << 30).into();
            form["serialTransferMaxFiles"] = 128.into();
        }
        _ => {}
    }
    form
}

pub(super) fn saved_form(profile: &Value, defaults: &Value) -> Value {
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
    if form["type"] == "ssh" && form["terminalCommandCompletion"].is_null() {
        form["terminalCommandCompletion"] = true.into();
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
    if profile["hasSavedPassword"] == true
        && profile["useEmptyPassword"].is_null()
        && profile["connectionOverrides"]["useEmptyPassword"].is_null()
    {
        form["useEmptyPassword"] = false.into();
    }
    // Stored keys come from the current library at submit time. A key in the
    // draft must come from an explicit trust decision for that draft.
    forget_test_fingerprints(&mut form);
    form
}

pub(super) fn forget_test_fingerprints(form: &mut Value) {
    if let Some(form) = form.as_object_mut() {
        form.remove("trustedHostFingerprint");
        form.remove("rdpFingerprint");
    }
}

pub(super) fn prepare_copy(form: &mut Value, zh: bool) {
    let name = form["name"].as_str().unwrap_or_default();
    form["name"] = format!("{name} ({})", tr(zh, "复制", "Copy")).into();
    if form["hasSavedPassword"] == true {
        form["copyPasswordFromProfileId"] = form["id"].clone();
    }
    // A copy references only the saved login through the library API.
    // Never seed its inputs with secrets or endpoint trust.
    for key in [
        "password",
        "passphrase",
        "sudoPassword",
        "suPassword",
        "otpSecret",
        "proxyPassword",
    ] {
        form[key] = "".into();
    }
    if let Some(proxy) = form.get_mut("proxy").and_then(Value::as_object_mut) {
        proxy.remove("password");
    }
    for key in [
        "hasSavedSudoPassword",
        "hasSavedSuPassword",
        "hasSavedOtpSecret",
    ] {
        form[key] = false.into();
    }
    forget_test_fingerprints(form);
    if form["type"] == "ftp" {
        form["certificateFingerprint"] = Value::Null;
    }
}

impl Editor {
    pub(super) fn switch_protocol(&mut self, kind: &str) {
        let current = protocol(&self.form);
        if current == kind
            || !matches!(
                kind,
                "ssh" | "ssh-config" | "sftp" | "ftp" | "telnet" | "serial" | "rdp" | "vnc" | "svn"
            )
        {
            return;
        }
        let mut next = self.drafts.remove(kind).unwrap_or_else(|| {
            let mut form = new_form(kind, &self.defaults);
            // An SSH config alias is a separate draft for the same profile.
            if form["type"] == self.form["type"] {
                let mut alias = self.form.clone();
                alias["authType"] = if kind == "ssh-config" {
                    "sshConfig"
                } else {
                    "system"
                }
                .into();
                return alias;
            }
            for field in [
                "name",
                "group",
                "deviceRole",
                "tags",
                "note",
                "host",
                "encoding",
                "localPath",
                "filePaneMode",
            ] {
                if (kind == "svn" || current == "svn") && matches!(field, "host" | "localPath") {
                    continue;
                }
                if let Some(v) = self.form.get(field) {
                    form[field] = v.clone();
                }
            }
            let desktop = |p: &str| matches!(p, "rdp" | "vnc" | "svn");
            if !desktop(current)
                && !desktop(kind)
                && kind != "serial"
                && let Some(port) = number(&self.form["port"])
                && port != 0
                && port != default_port(current)
            {
                form["port"] = port.into();
            }
            if matches!(current, "ssh" | "ssh-config" | "sftp")
                && matches!(kind, "ssh" | "ssh-config" | "sftp")
            {
                if !self.form["remotePath"]
                    .as_str()
                    .unwrap_or_default()
                    .is_empty()
                {
                    form["remotePath"] = self.form["remotePath"].clone();
                }
                if kind != "ssh-config" && self.form["authType"] != "sshConfig" {
                    form["authType"] = self.form["authType"].clone();
                }
                form["useEmptyPassword"] = self.form["useEmptyPassword"].clone();
            }
            if let Some((_, original)) = &self.editing
                && form["type"] != *original
            {
                let source = self
                    .drafts
                    .get(original)
                    .or_else(|| self.drafts.get("ssh-config"))
                    .unwrap_or(&self.form);
                if let Some(name) = source["name"].as_str().filter(|name| !name.is_empty()) {
                    form["name"] =
                        format!("{name} · {}", form["type"].as_str().unwrap().to_uppercase())
                            .into();
                }
            }
            form
        });
        if kind != "svn" && current != "svn" && next["host"] != self.form["host"] {
            forget_test_fingerprints(&mut next);
            if next["type"] == "ftp" {
                next["certificateFingerprint"] = Value::Null;
            }
            next["host"] = self.form["host"].clone();
        }
        self.drafts
            .insert(current.into(), std::mem::replace(&mut self.form, next));
        self.endpoints.clear();
        self.watch = None;
        self.interfaces.cancel();
        self.routing = Default::default();
        self.endpoint_version.clear();
        self.endpoint_error = None;
        self.scan = None;
        self.picker = None;
        self.show_low_resource_help = false;
        self.section = "general";
        self.revision = storage::new_id("draft");
    }

    pub(super) fn payload(&self, zh: bool) -> Result<Value, String> {
        let mut form = self.form.clone();
        if form["type"] == "svn" {
            form["authType"] = "password".into();
            form["username"] = form["username"].as_str().unwrap_or_default().trim().into();
            form["localPath"] = form["localPath"].as_str().unwrap_or_default().trim().into();
            fileterm_lib::services::connections::normalize_svn_profile(form.as_object_mut().unwrap())
                .map_err(|_| tr(zh, "请输入有效的 SVN 仓库地址，不含凭据、查询参数或片段。", "Enter a valid SVN repository URL without credentials, query parameters or a fragment."))?;
            return Ok(form);
        }
        if form["type"] == "sftp" {
            for field in [
                "enableExecChannel",
                "enableResourceMonitoring",
                "sessionLogEnabled",
            ] {
                form[field] = false.into();
            }
            form["sftpEnabled"] = true.into();
            form["jumpProfileId"] = Value::Null;
            form["jumpProfileIds"] = json!([]);
            form["tunnelProfileId"] = Value::Null;
            form["forwards"] = json!([]);
        }
        if form["type"] != "ssh"
            || self.editing_id().is_some()
            || form["authType"] == "sshConfig"
            || !network::jumps(&form).is_empty()
        {
            form.as_object_mut().unwrap().remove("sshRouteRule");
        } else if !form["sshRouteRule"].is_null() {
            for key in [
                "proxy",
                "proxyPassword",
                "proxyProfileId",
                "sshNetworkInterface",
            ] {
                form[key] = Value::Null;
            }
        }
        if form["type"] == "ssh" {
            if network::jumps(&form)
                .iter()
                .any(|hop| hop.as_str().is_none_or(|s| s.trim().is_empty()))
            {
                return Err(tr(zh, "请选择跳板机", "Select a jump host").into());
            }
            super::forwards::normalize(&mut form, zh)?;
        }
        network::normalize_proxy(&mut form, zh)?;
        if matches!(form["type"].as_str(), Some("ssh" | "sftp"))
            && form["authType"] == "privateKey"
            && ["privateKeyId", "privateKeyPath"]
                .iter()
                .all(|key| form[*key].as_str().is_none_or(|s| s.trim().is_empty()))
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
        if form["port"].as_str().is_some_and(|s| s.trim().is_empty())
            || number(&form["port"]) == Some(0)
        {
            form["port"] = default_port(protocol(&form)).into();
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
            ("rs485DelayRtsBeforeSendMs", 0, 60_000),
            ("rs485DelayRtsAfterSendMs", 0, 60_000),
            ("serialReceiveIdleTimeoutMs", 250, 600_000),
            ("serialWriteTimeoutMs", 250, 600_000),
            ("serialTransferMaxFileBytes", 1 << 20, 64 << 30),
            ("serialTransferMaxBatchBytes", 1 << 20, 256 << 30),
            ("serialTransferMaxFiles", 1, 4096),
        ] {
            if !form[key].is_null() {
                let number = number(&form[key])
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
