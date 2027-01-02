use super::*;

#[derive(Default)]
pub(in crate::settings) struct SyncState {
    pub(super) s3: bool,
    pub(super) saved: Value,
    pub(super) upload_merge: bool,
    pub(super) download_overwrite: bool,
    pub(super) pending_s3: bool,
    pub(super) transfer_focus: Option<[gpui_kit::FocusHandle; 2]>,
    pub(in crate::settings) error_ticket: Option<u64>,
    other_error_ticket: Option<u64>,
    other_feedback: Option<String>,
    other: Value,
    other_saved: Value,
}

impl SyncState {
    pub(in crate::settings) fn has_saved_secret(&self) -> bool {
        let s3 = if self.s3 {
            &self.saved
        } else {
            &self.other_saved
        };
        s3["hasSavedSecret"] == true
    }

    pub(in crate::settings) fn clear(&mut self) {
        self.error_ticket = None;
        self.other_error_ticket = None;
        self.other_feedback = None;
        self.other = Value::Null;
        self.saved = Value::Null;
        self.other_saved = Value::Null;
    }

    pub(super) fn switch(&mut self, draft: &mut Value, feedback: &mut Option<String>, s3: bool) {
        if self.s3 != s3 {
            std::mem::swap(&mut self.other_feedback, feedback);
            std::mem::swap(&mut self.error_ticket, &mut self.other_error_ticket);
            std::mem::swap(&mut self.other, draft);
            std::mem::swap(&mut self.saved, &mut self.other_saved);
            self.s3 = s3;
        }
    }

    pub(super) fn mode(&self, download: bool) -> Operation {
        match (download, self.upload_merge, self.download_overwrite) {
            (true, _, true) => Operation::ReplaceLocal,
            (true, _, false) => Operation::MergeLocal,
            (false, true, _) => Operation::MergeCloud,
            (false, false, _) => Operation::ReplaceCloud,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Operation {
    Save,
    Test,
    MergeCloud,
    ReplaceCloud,
    MergeLocal,
    ReplaceLocal,
}

impl Operation {
    pub(super) fn key(self) -> &'static str {
        match self {
            Self::Save => "save-sync",
            Self::Test => "test-sync",
            Self::MergeCloud => "merge-cloud",
            Self::ReplaceCloud => "overwrite-cloud",
            Self::MergeLocal => "merge-local",
            Self::ReplaceLocal => "overwrite-local",
        }
    }
    pub(super) fn transfer(self) -> bool {
        !matches!(self, Self::Save | Self::Test)
    }
    pub(super) fn download(self) -> bool {
        matches!(self, Self::MergeLocal | Self::ReplaceLocal)
    }
    pub(super) fn warning(self, zh: bool) -> &'static str {
        match self {
            Self::MergeLocal => tr(
                zh,
                "将远端备份合并到本地配置，匹配的记录可能更新。",
                "Merge the remote backup into the local workspace? Matching records may be updated.",
            ),
            Self::ReplaceLocal => tr(
                zh,
                "覆盖会替换本地连接及文件夹，确认继续？",
                "Replace local connections and folders with the remote backup?",
            ),
            Self::MergeCloud => tr(
                zh,
                "将本地加密配置合并至已保存的远端位置。",
                "Merge the encrypted workspace into the saved remote backup?",
            ),
            Self::ReplaceCloud => tr(
                zh,
                "使用当前加密配置覆盖远端备份，确认继续？",
                "Overwrite the remote backup with the current encrypted workspace?",
            ),
            _ => "",
        }
    }
}

pub(super) fn provider(input: &mut Value, id: &str) -> bool {
    match id {
        "cloudflare-r2" => {
            input["region"] = "auto".into();
            input["pathStyleAccessEnabled"] = true.into();
            input["allowInvalidCertificates"] = false.into();
        }
        "bitiful-s4" => {
            input["endpoint"] = "https://s3.bitiful.net".into();
            input["region"] = "cn-east-1".into();
            input["pathStyleAccessEnabled"] = false.into();
            input["allowInvalidCertificates"] = false.into();
        }
        "custom" => {
            if input["region"] == "auto" {
                input["region"] = "us-east-1".into()
            }
        }
        _ => return false,
    }
    input["provider"] = id.into();
    true
}

// A payload is constructed from public columns only. In particular, no hidden
// revision, returned field or inactive tab can clear or replace a password.
pub(super) fn input(
    s3: bool,
    config: &Value,
    mut field: impl FnMut(&'static str) -> Option<String>,
) -> Value {
    let mut out = json!({"enabled":config["enabled"]==true});
    let fields: &[&str] = if s3 {
        out["provider"] = config["provider"].clone();
        out["pathStyleAccessEnabled"] = (config["pathStyleAccessEnabled"] == true).into();
        out["allowInvalidCertificates"] = (config["allowInvalidCertificates"] == true).into();
        &["endpoint", "region", "bucket", "accessKeyId", "remotePath"]
    } else {
        out["allowInsecureTls"] = (config["allowInsecureTls"] == true).into();
        &["url", "username", "remotePath"]
    };
    for &name in fields {
        let control = if name == "remotePath" && s3 {
            "object-path"
        } else {
            name
        };
        out[name] = field(control)
            .unwrap_or_else(|| config[name].as_str().unwrap_or_default().to_owned())
            .into();
    }
    let secret = if s3 { "secretAccessKey" } else { "password" };
    if let Some(value) = field(secret).filter(|v| !v.is_empty()) {
        out[secret] = value.into();
    }
    out
}

pub(super) fn public(mut config: Value) -> Option<Value> {
    let obj = config.as_object_mut()?;
    if !obj.get("enabled")?.is_boolean() {
        return None;
    }
    obj.remove("password");
    obj.remove("secretAccessKey");
    Some(config)
}

pub(super) fn validate(s3: bool, v: &Value, zh: bool) -> Result<(), &'static str> {
    let base = v[if s3 { "endpoint" } else { "url" }]
        .as_str()
        .unwrap_or_default()
        .trim();
    let target = base.strip_prefix("https://").or_else(|| {
        if !s3 && v["allowInsecureTls"] == true {
            base.strip_prefix("http://")
        } else {
            None
        }
    });
    if target.is_none_or(|a| {
        let host = a.split(['/', '?']).next().unwrap_or_default();
        host.is_empty()
            || host.contains('@')
            || a.contains('#')
            || host.chars().any(char::is_whitespace)
            || s3 && host != a.trim_end_matches('/')
    }) {
        return Err(tr(
            zh,
            "请检查服务地址、协议和主机名。地址中不能包含凭据。",
            "Check the URL, scheme and host. Do not include credentials in the URL.",
        ));
    }
    if v["remotePath"]
        .as_str()
        .unwrap_or_default()
        .trim()
        .trim_start_matches('/')
        .split('/')
        .any(|s| matches!(s, "" | "." | ".."))
    {
        return Err(tr(
            zh,
            "请输入有效的远端文件路径。",
            "Enter a valid remote path.",
        ));
    }
    if s3
        && (v["bucket"].as_str().is_none_or(|v| v.trim().is_empty())
            || !matches!(
                v["provider"].as_str(),
                Some("cloudflare-r2" | "bitiful-s4" | "custom")
            ))
    {
        return Err(tr(
            zh,
            "请选择服务商并填写 Bucket。",
            "Choose a provider and specify the bucket.",
        ));
    }
    Ok(())
}

pub(super) fn feedback(op: Operation, data: &Value, zh: bool) -> String {
    if op.download() {
        let overwrite = op == Operation::ReplaceLocal;
        let [new, changed, keys, key_updates, skipped] = [
            "imported",
            if overwrite { "replaced" } else { "updated" },
            "sshKeysImported",
            "sshKeysUpdated",
            "skipped",
        ]
        .map(|k| data[k].as_u64().unwrap_or_default());
        let change = if overwrite {
            tr(zh, "替换", "replaced")
        } else {
            tr(zh, "更新", "updated")
        };
        let mut text = if zh {
            format!(
                "连接新增 {new}、{change} {changed}，SSH 密钥新增 {keys}、更新 {key_updates}，跳过 {skipped}。"
            )
        } else {
            format!(
                "Connections added {new}, {change} {changed}. SSH keys added {keys}, updated {key_updates}. Skipped {skipped}."
            )
        };
        if data["legacyPlaintext"] == true {
            text.push_str(tr(
                zh,
                " 恢复了旧版明文备份，请重新上传加密备份。",
                " Legacy plaintext restored. Upload an encrypted backup.",
            ));
        }
        if data["targetChanged"] == true {
            text.push_str(tr(
                zh,
                " 操作期间备份目标已更改，本次操作使用的是原目标。",
                " The backup target changed during the operation; it used the previous target.",
            ));
        }
        return text;
    }
    let mut text: String = match op {
        Operation::Save => tr(zh, "配置已保存。", "Configuration saved."),
        Operation::Test => tr(zh, "连接成功。", "Connection succeeded."),
        Operation::MergeCloud => tr(
            zh,
            "已合并并上传加密备份。",
            "Merged and uploaded encrypted backup.",
        ),
        _ => tr(zh, "已上传加密备份。", "Encrypted backup uploaded."),
    }
    .into();
    if data["targetChanged"] == true {
        text.push_str(tr(
            zh,
            " 操作期间备份目标已更改，本次操作使用的是原目标。",
            " The backup target changed during the operation; it used the previous target.",
        ));
    }
    text
}

pub(super) fn failure(error: &str, zh: bool) -> &'static str {
    if error.contains("BACKUP_CONFIG_CONFLICT") {
        tr(
            zh,
            "配置已在其他窗口更改，请保留草稿并重新加载。",
            "Settings changed in another window. Preserve your draft and reload.",
        )
    } else if error.contains("备份主密码无效或备份包已损坏") {
        tr(
            zh,
            "备份主密码无效或备份包已损坏。",
            "The backup password is invalid or the backup is damaged.",
        )
    } else if error.contains("WebDAV ETag 冲突") {
        tr(
            zh,
            "WebDAV ETag 冲突：远端文件已被其他设备修改",
            "WebDAV ETag conflict: another device changed the remote file.",
        )
    } else if error.contains("ETag") || error.contains("412") {
        tr(
            zh,
            "远端版本冲突或缺少 ETag，请重新核对备份。",
            "Remote revision conflict or missing ETag. Review the backup.",
        )
    } else if error.contains("401") || error.contains("403") {
        tr(
            zh,
            "认证失败，请检查账号与访问权限。",
            "Authentication failed. Check credentials and permissions.",
        )
    } else if error.contains("PASSWORD_INVALID") || error.contains("解密") {
        tr(
            zh,
            "无法解密，请核对原备份密码。",
            "Could not decrypt. Check the original backup password.",
        )
    } else {
        tr(
            zh,
            "操作失败，请检查配置、网络和凭据后重试。",
            "Operation failed. Check settings, connectivity and credentials, then retry.",
        )
    }
}
