use super::{routes, AppHandle, RELEASE_DOWNLOAD_BASE};
use serde_json::Value;

pub(super) fn public_key(app: &AppHandle) -> Result<String, String> {
    if !app.is_native_desktop() {
        return Err("当前环境不支持应用内更新".into());
    }
    let config: Value = serde_json::from_str(include_str!(
        "../../../../../apps/tauri/src-tauri/tauri.windows.conf.json"
    ))
    .map_err(|_| "更新配置无效")?;
    config["plugins"]["updater"]["pubkey"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .map(str::to_owned)
        .ok_or_else(|| "未配置更新公钥".into())
}

pub struct Update {
    pub download_url: String,
    pub signature: String,
    pub version: String,
    pub(super) key: String,
}

impl Update {
    pub(super) fn select(
        app: &AppHandle,
        manifest: &Value,
        version: &str,
    ) -> Result<Option<Self>, &'static str> {
        let Some((url, signature)) = payload(manifest, version, std::env::consts::ARCH)? else {
            return Ok(None);
        };
        Ok(Some(Self {
            download_url: url,
            signature,
            version: version.into(),
            key: public_key(app).map_err(|_| "未配置更新公钥")?,
        }))
    }

    pub(super) fn verify(&self, bytes: &[u8]) -> Result<(), ()> {
        let comment =
            routes::verified_comment(bytes, self.signature.as_bytes(), &self.key).ok_or(())?;
        let mut versions = comment
            .split('\t')
            .filter_map(|field| field.strip_prefix("version:"));
        if versions.next() == Some(self.version.as_str()) && versions.next().is_none() {
            Ok(())
        } else {
            Err(())
        }
    }
}

fn payload(
    manifest: &Value,
    version: &str,
    arch: &str,
) -> Result<Option<(String, String)>, &'static str> {
    let Some(filename) = super::gpui_portable_filename(version, arch) else {
        return Ok(None);
    };
    if manifest["filetermManifestVersion"] != 1 {
        return Ok(None);
    }
    let target = format!("windows-{arch}-gpui-portable");
    let Some(entry) = manifest["platforms"].get(&target) else {
        return Ok(None);
    };
    let url = format!("{RELEASE_DOWNLOAD_BASE}/v{version}/{filename}");
    if entry["url"] != url || manifest["version"] != version {
        return Err("更新包与当前版本或平台不匹配");
    }
    let signature = entry["signature"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("缺少更新包签名")?;
    Ok(Some((url, signature.into())))
}

pub async fn prepare_install(app: &AppHandle) -> Result<super::portable::PreparedUpdate, String> {
    if !app.is_native_desktop() || !super::is_portable_build() || super::STORE_BUILD {
        return Err("当前安装不支持便携版更新".into());
    }
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let _operation = state.update_operation.lock().await;
    let pending = state.downloaded_update.lock().await;
    let update = pending
        .as_ref()
        .ok_or("没有已验证的更新包，请重新检查更新。")?;
    super::portable::install(&update.bytes, &update.update.version).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_signed_gpui_assets_for_the_running_architecture_are_eligible() {
        let version = "3.0.0";
        for (arch, asset) in [("x86_64", "x64"), ("aarch64", "arm64")] {
            let target = format!("windows-{arch}-gpui-portable");
            let url = format!(
                "{RELEASE_DOWNLOAD_BASE}/v3.0.0/FileTerm-3.0.0-windows-{asset}-gpui-portable.exe"
            );
            let mut manifest = json!({"version":version,"filetermManifestVersion":1,
                "platforms":{(target.clone()):{"signature":"fixture","url":url}}});
            assert_eq!(payload(&manifest, version, arch).unwrap().unwrap().0, url);
            assert!(payload(&manifest, "4.0.0", arch).is_err());
            assert!(payload(&manifest, version, "unsupported")
                .unwrap()
                .is_none());
            manifest["platforms"][&target]["url"] = json!(url.replace("-gpui", ""));
            assert!(payload(&manifest, version, arch).is_err());
            manifest["filetermManifestVersion"] = Value::Null;
            assert!(payload(&manifest, version, arch).unwrap().is_none());
        }
    }
}
