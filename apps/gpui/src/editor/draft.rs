use super::{Editor, network, protocol};
use crate::tr;
use fileterm_lib::storage;
use serde_json::{Value, json};

#[cfg(test)]
mod tests;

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

pub(super) fn effective_port(form: &Value) -> Option<u64> {
    port_or_default(&form["port"], protocol(form))
}

fn port_or_default(port: &Value, kind: &str) -> Option<u64> {
    let parsed = number(port);
    if port.as_str().is_some_and(|text| text.trim().is_empty()) || parsed == Some(0) {
        Some(default_port(kind))
    } else {
        parsed
    }
}

pub(super) fn endpoint_changed(form: &Value, key: &str, value: &Value) -> bool {
    if form[key] == *value {
        return false;
    }
    match key {
        "host" => {
            let before = crate::store::normalize_host(form[key].as_str().unwrap_or_default());
            let after = crate::store::normalize_host(value.as_str().unwrap_or_default());
            before.is_err() || before != after
        }
        "port" => {
            let before = effective_port(form);
            before.is_none() || before != port_or_default(value, protocol(form))
        }
        "jumpProfileId" => true,
        "jumpProfileIds" => !same_hops(form, value),
        _ => false,
    }
}

// An omitted list is like [] only without a legacy jumpProfileId. An
// explicit [] bypasses a legacy hop in the runtime's route resolver.
pub(super) fn same_hops(form: &Value, b: &Value) -> bool {
    let a = &form["jumpProfileIds"];
    let empty = |ids: &Value| ids.is_null() || ids.as_array().is_some_and(Vec::is_empty);
    a == b || (form["jumpProfileId"].is_null() && empty(a) && empty(b))
}

pub(super) fn default_follow_shell_cwd(form: &Value) -> bool {
    matches!(
        form["remotePath"].as_str().unwrap_or_default().trim(),
        "" | "." | "/"
    )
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
    if matches!(kind, "telnet" | "serial") {
        form["authType"] = "password".into();
    }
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
    if matches!(profile["type"].as_str(), Some("telnet" | "serial")) {
        form["authType"] = "password".into();
        form["password"] = "".into();
    }
    if matches!(profile["type"].as_str(), Some("ssh" | "sftp")) {
        for key in [
            "terminalCommandCompletion",
            "useEmptyPassword",
            "enableExecChannel",
            "enableResourceMonitoring",
            "resourceMonitoringIntervalSeconds",
            "reconnectMode",
            "legacyAlgorithms",
        ] {
            if let Some(value) = profile["connectionOverrides"]
                .get(key)
                .filter(|v| !v.is_null())
            {
                form[key] = value.clone();
            }
        }
        if form["authType"] == "system" {
            form["authType"] = "password".into();
        }
        if form["type"] == "sftp" {
            form["enableExecChannel"] = false.into();
            form["enableResourceMonitoring"] = false.into();
            form["sftpEnabled"] = true.into();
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
        form["followShellCwd"] = default_follow_shell_cwd(&form).into();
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
            ) && form[&key].is_null()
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
        let mut next = self
            .drafts
            .remove(kind)
            .unwrap_or_else(|| self.first_protocol_draft(current, kind));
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

    fn first_protocol_draft(&self, current: &str, kind: &str) -> Value {
        let mut form = new_form(kind, &self.defaults);
        // An SSH config alias is a separate draft for the same profile.
        if form["type"] == self.form["type"] {
            let mut alias = self.form.clone();
            if number(&alias["port"]).is_none_or(|port| port == 0) {
                alias["port"] = 22.into();
            }
            alias["authType"] = if kind == "ssh-config" {
                "sshConfig"
            } else {
                "system"
            }
            .into();
            return alias;
        }
        // Keep the shared settings from changeConnectionProtocol, without
        // cloning the prior protocol's credentials or hidden routing state.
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
            "transferSidebarCollapsedByDefault",
            "sftpNoDelete",
        ] {
            if (kind == "svn" || current == "svn") && matches!(field, "host" | "localPath") {
                continue;
            }
            if let Some(v) = self.form.get(field) {
                form[field] = v.clone();
            }
        }
        if matches!(kind, "ssh" | "ssh-config" | "sftp" | "ftp" | "telnet") {
            for field in [
                "reconnectMode",
                "reconnectMaxAttempts",
                "reconnectInitialDelayMs",
                "reconnectMaxDelayMs",
                "connectTimeoutSeconds",
                "operationTimeoutSeconds",
                "keepaliveEnabled",
                "keepaliveIntervalSeconds",
                "keepaliveMaxMisses",
            ] {
                if let Some(value) = self.form.get(field) {
                    form[field] = value.clone();
                }
            }
        }
        if !matches!(kind, "svn" | "serial") && current != "svn" {
            if let Some(id) = self.form["proxyProfileId"]
                .as_str()
                .filter(|id| !id.is_empty())
            {
                form["proxyProfileId"] = id.into();
            } else if network::proxy_mode(&self.form) == "custom" {
                for key in ["type", "host", "port", "username"] {
                    if let Some(value) = self.form["proxy"].get(key) {
                        form["proxy"][key] = value.clone();
                    }
                }
            }
        }
        if matches!(kind, "ssh" | "ssh-config" | "serial" | "telnet")
            && matches!(current, "ssh" | "ssh-config" | "serial" | "telnet")
        {
            for key in ["sessionLogEnabled", "sessionLogDirectory"] {
                if let Some(value) = self.form.get(key) {
                    form[key] = value.clone();
                }
            }
        }
        let desktop = |p: &str| matches!(p, "rdp" | "vnc" | "svn");
        let ssh_transport = |p: &str| matches!(p, "ssh" | "ssh-config" | "sftp");
        if matches!(kind, "telnet" | "serial") {
            form["newlineMode"] = self.form["newlineMode"].as_str().unwrap_or("none").into();
        }
        if !desktop(current)
            && !desktop(kind)
            && kind != "serial"
            && let Some(port) = number(&self.form["port"])
            && port != 0
            && port != default_port(current)
        {
            form["port"] = port.into();
        }
        if form["type"] == "ssh" {
            form["followShellCwd"] = self.form["followShellCwd"]
                .as_bool()
                .unwrap_or_else(|| default_follow_shell_cwd(&self.form))
                .into();
            if desktop(current) {
                form["enableExecChannel"] = false.into();
                form["enableResourceMonitoring"] = false.into();
            }
            if !ssh_transport(current) {
                form["sftpEnabled"] = false.into();
            }
        }
        if ssh_transport(kind) && !ssh_transport(current) {
            form["useEmptyPassword"] = false.into();
            form["legacyAlgorithms"] = false.into();
        } else if ssh_transport(kind) {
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
            for field in [
                "useEmptyPassword",
                "legacyAlgorithms",
                "disableChecksumTimeoutCap",
                "otpPrompt",
                "followShellCwd",
                "resourceMonitoringIntervalSeconds",
                "resourceMonitoringMetrics",
                "resourceMonitoringMetricOrder",
            ] {
                if let Some(value) = self.form.get(field) {
                    form[field] = value.clone();
                }
            }
        }
        if let Some((_, original)) = &self.editing
            && form["type"] != *original
        {
            // Tauri records the active draft before deriving the new name.
            let source = if original == current {
                &self.form
            } else {
                self.drafts
                    .get(original)
                    .or_else(|| self.drafts.get("ssh-config"))
                    .unwrap_or(&self.form)
            };
            if let Some(name) = source["name"].as_str().filter(|name| !name.is_empty()) {
                form["name"] =
                    format!("{name} · {}", form["type"].as_str().unwrap().to_uppercase()).into();
            }
        }
        form
    }

    pub(super) fn submission(
        &mut self,
        profiles: &[Value],
        test: bool,
        zh: bool,
    ) -> Result<Value, String> {
        let form = &self.form;
        if form["type"] == "ftp" {
            if form["securityMode"] == "implicit" && network::proxy_mode(form) != "none" {
                self.section = "network";
                return Err(implicit_proxy_error(zh).into());
            }
            if !test && fileterm_lib::commands::validate_connection_draft(form, profiles).is_err() {
                self.section = "general";
                return Err(tr(
                    zh,
                    "FTPS 证书指纹格式无效，请填写 32 字节 SHA-256 指纹。",
                    "Invalid FTPS certificate fingerprint. Enter a 32-byte SHA-256 fingerprint.",
                )
                .into());
            }
        }
        let blank = |key: &str| form[key].as_str().is_none_or(|s| s.trim().is_empty());
        let network_host = !matches!(form["type"].as_str(), Some("serial" | "svn"));
        if network_host && blank("host") {
            return Err(tr(
                zh,
                "请输入主机名或 IP 地址。",
                "Enter a host name or IP address.",
            )
            .into());
        }
        if form["type"] == "serial" {
            if !test && let Some(error) = serial_error(form, zh) {
                self.section = "general";
                return Err(error.into());
            }
            if blank("devicePath") {
                return Err(tr(
                    zh,
                    "串口设备路径不能为空",
                    "A serial device path is required",
                )
                .into());
            }
            match number(&form["baudRate"]) {
                Some(1..=4_294_967_295) => {}
                Some(0) => {
                    return Err(tr(
                        zh,
                        "串口波特率必须大于 0",
                        "Serial baud rate must be greater than 0",
                    )
                    .into());
                }
                _ => {
                    return Err(tr(
                        zh,
                        "串口波特率超出支持范围",
                        "Serial baud rate is outside the supported range",
                    )
                    .into());
                }
            }
        }
        if !test {
            if blank("name") || blank("group") {
                return Err(tr(
                    zh,
                    "请填写连接名称并选择分组。",
                    "Enter a connection name and select a group.",
                )
                .into());
            }
            if (matches!(form["type"].as_str(), Some("ftp" | "sftp"))
                || (form["type"] == "ssh" && form["deviceMode"] != "network-device"))
                && form["remotePath"].as_str().is_none_or(str::is_empty)
            {
                return Err(tr(zh, "请输入远程路径。", "Enter a remote path.").into());
            }
        }
        if network_host
            && crate::store::normalize_host(form["host"].as_str().unwrap_or_default()).is_err()
        {
            return Err(tr(zh,
                "请输入有效主机地址，支持域名、IPv4 或 IPv6；不要包含协议、端口或路径。",
                "Enter a valid host address. Hostnames, IPv4, and IPv6 are supported, but do not include a protocol, port, or path.",
            ).into());
        }
        self.payload(zh)
    }

    pub(super) fn payload(&self, zh: bool) -> Result<Value, String> {
        let mut form = self.form.clone();
        if form["type"] == "svn" {
            // Match svnProfileInput. No transport, proxy, or key data belongs
            // in the repository payload, even for legacy or copied profiles.
            form.as_object_mut().unwrap().retain(|key, _| {
                matches!(
                    key.as_str(),
                    "type"
                        | "name"
                        | "group"
                        | "tags"
                        | "deviceRole"
                        | "note"
                        | "remotePath"
                        | "localPath"
                        | "username"
                        | "password"
                        | "copyPasswordFromProfileId"
                )
            });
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
            return Err(tr(
                zh,
                "请选择或填写私钥路径。",
                "Please choose or enter the private key path.",
            )
            .into());
        }
        if form["securityMode"] == "implicit"
            && (form["proxyProfileId"]
                .as_str()
                .is_some_and(|id| !id.is_empty())
                || form["proxy"]["type"]
                    .as_str()
                    .is_some_and(|kind| kind != "none"))
        {
            return Err(implicit_proxy_error(zh).into());
        }
        if let Some(port) = effective_port(&form) {
            form["port"] = port.into();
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
            if let Some(error) = serial_error(&form, zh) {
                return Err(error.into());
            }
        }
        Ok(form)
    }
}

fn implicit_proxy_error(zh: bool) -> &'static str {
    tr(
        zh,
        "当前实现不支持“隐式 FTPS + 代理”，请改用显式 FTPS 或关闭代理。",
        "Implicit FTPS through a proxy is not supported yet. Use explicit FTPS or disable the proxy.",
    )
}

fn serial_error(form: &Value, zh: bool) -> Option<&'static str> {
    if matches!(form["parity"].as_str(), Some("mark" | "space"))
        && !cfg!(any(windows, target_os = "linux"))
    {
        if !cfg!(target_os = "macos") {
            return Some(tr(
                zh,
                "当前平台或串口驱动不支持标记/空格校验，请选择无、奇或偶校验",
                "This platform or serial driver does not support mark/space parity; choose none, odd, or even",
            ));
        }
        if number(&form["dataBits"]) != Some(7) {
            return Some(tr(
                zh,
                "macOS 的标记/空格校验模拟仅支持 7 数据位，请将数据位设为 7。",
                "macOS mark/space parity emulation only supports 7 data bits; set data bits to 7.",
            ));
        }
    }
    if form["rs485Mode"] == "half-duplex" {
        if form["flowControl"] == "hardware" {
            return Some(tr(
                zh,
                "RS-485 半双工不能与硬件流控同时启用。",
                "RS-485 half duplex cannot be combined with hardware flow control.",
            ));
        }
        if !cfg!(any(target_os = "linux", target_os = "macos")) {
            return Some(tr(
                zh,
                "当前平台暂不支持内置 RS-485 半双工控制，请使用驱动或外部转换器。",
                "Built-in RS-485 half-duplex control is not supported on this platform; use the driver or an external converter.",
            ));
        }
    }
    None
}
