use super::{routes, AppHandle, RELEASE_DOWNLOAD_BASE};
use serde_json::Value;

pub(super) fn public_key(app: &AppHandle) -> Result<String, String> {
    if !app.is_native_desktop() {
        return Err("当前环境不支持应用内更新".into());
    }
    let key = include_str!("../../../../../assets/platform/updater.pub").trim();
    if key.is_empty() {
        return Err("未配置更新公钥".into());
    }
    Ok(key.to_owned())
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
        let Some((url, signature)) = selected_payload(manifest, version, target())? else {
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

mod install;
pub use install::prepare_install;
pub(super) use install::target;

fn selected_payload(
    manifest: &Value,
    version: &str,
    requested: Option<(String, String)>,
) -> Result<Option<(String, String)>, &'static str> {
    let Some((key, filename)) = requested else {
        return Ok(None);
    };
    let Some(entry) = manifest["platforms"].get(&key) else {
        return Ok(None);
    };
    let url = format!("{RELEASE_DOWNLOAD_BASE}/v{version}/FileTerm-{version}-{filename}");
    if manifest["filetermManifestVersion"] != 1
        || manifest["version"] != version
        || entry["url"] != url
    {
        return Err("更新包与当前版本或平台不匹配");
    }
    let sig = entry["signature"]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or("缺少更新包签名")?;
    Ok(Some((url, sig.into())))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_signed_gpui_assets_for_the_running_architecture_are_eligible() {
        let version = "3.0.0";
        for (arch, asset) in [("x86_64", "x64"), ("aarch64", "arm64")] {
            let payload = |manifest: &Value, version: &str, cpu: &str| {
                selected_payload(
                    manifest,
                    version,
                    (cpu == arch).then(|| {
                        (
                            format!("windows-{cpu}-gpui-portable"),
                            format!("windows-{asset}-gpui-portable.exe"),
                        )
                    }),
                )
            };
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
            assert!(payload(&manifest, version, arch).is_err());
        }
    }
}
