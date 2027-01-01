use std::{
    net::{Ipv4Addr, Ipv6Addr},
    path::PathBuf,
};

use fileterm_lib::{
    AppError, commands,
    runtime::{AppHandle, StandaloneRuntime},
    services::logging,
    storage,
};
use serde_json::{Value, json};
use tokio::runtime::Runtime;

pub(crate) struct VerifiedLibrary {
    library: Value,
    idle_lock_minutes: u32,
}

pub struct Store {
    pub app: AppHandle,
    pub runtime: Runtime,
    pub preferences: Value,
    pub profiles: Vec<Value>,
    pub folders: Vec<Value>,
    pub locked: bool,
    pub idle_lock_minutes: u32,
    pub has_lock_password: bool,
}

impl Store {
    pub fn open() -> Result<Self, String> {
        let home = dirs::home_dir().ok_or("无法定位用户目录")?;
        let data = std::env::var_os("FILETERM_DATA_DIR").filter(|dir| !dir.is_empty());
        let (data, config) = if let Some(dir) = data {
            if storage::portable_config_directory().is_some() {
                return Err("便携模式无法覆盖数据目录".into());
            }
            (PathBuf::from(&dir), PathBuf::from(dir))
        } else {
            let data = dirs::data_dir().ok_or("无法定位数据目录")?;
            let config = dirs::config_dir().ok_or("无法定位配置目录")?;
            (
                data.join(fileterm_lib::runtime::GPUI_APP_IDENTIFIER),
                config.join(fileterm_lib::runtime::GPUI_APP_IDENTIFIER),
            )
        };
        // The in-process runtime owns paths, workspace state and events. No web server is started.
        let app = AppHandle::from_gpui(StandaloneRuntime::new(data, config, home));
        logging::init(&app);
        logging::install_panic_hook();
        Self::from_app(app)
    }

    pub(crate) fn from_app(app: AppHandle) -> Result<Self, String> {
        let security =
            commands::app_get_security_settings(app.clone()).map_err(|e| e.to_string())?;
        let preferences = Self::read_preferences(&app)?;
        let mut store = Self {
            app,
            runtime: Runtime::new().map_err(|e| e.to_string())?,
            preferences,
            profiles: Vec::new(),
            folders: Vec::new(),
            locked: security.lock_enabled && security.has_lock_password,
            // Startup lock and inactivity lock are independent settings.
            idle_lock_minutes: if security.has_lock_password {
                security.idle_lock_minutes
            } else {
                0
            },
            has_lock_password: security.has_lock_password,
        };
        if !store.locked {
            store.reload()?;
        }
        Ok(store)
    }

    pub(crate) fn start_services(&self) -> Result<(), AppError> {
        let _runtime = self.runtime.enter();
        fileterm_lib::services::tunnels::start_configured(&self.app);
        fileterm_lib::services::mcp::start_runtime(&self.app)
    }

    pub fn version(&self) -> String {
        self.app.package_info().version.to_string()
    }

    pub fn lock(&mut self) {
        if self.has_lock_password {
            self.locked = true;
            self.profiles.clear();
            self.folders.clear();
        }
    }

    pub(crate) fn verify_unlock(
        &self,
        password: String,
    ) -> tokio::task::JoinHandle<Result<Option<VerifiedLibrary>, AppError>> {
        let app = self.app.clone();
        self.runtime.spawn_blocking(move || {
            if !commands::app_verify_security_password(app.clone(), password)? {
                return Ok(None);
            }
            // Security changes are ignored while locked. Refresh the timer after verification.
            let security = commands::app_get_security_settings(app.clone())?;
            if !security.has_lock_password {
                return Ok(None);
            }
            let library = tokio::runtime::Handle::current()
                .block_on(commands::app_get_connection_library(app))?;
            Ok(Some(VerifiedLibrary {
                library,
                idle_lock_minutes: security.idle_lock_minutes,
            }))
        })
    }

    pub(crate) fn unlock(&mut self, verified: VerifiedLibrary) -> Result<(), String> {
        self.accept_library(verified.library)?;
        self.idle_lock_minutes = verified.idle_lock_minutes;
        self.locked = false;
        Ok(())
    }

    fn apply(
        &mut self,
        command: impl Future<Output = Result<Value, AppError>>,
    ) -> Result<(), String> {
        self.apply_snapshot(command).map(|_| ())
    }

    fn apply_snapshot(
        &mut self,
        command: impl Future<Output = Result<Value, AppError>>,
    ) -> Result<Option<String>, String> {
        if self.locked {
            return Err("请先解锁 FileTerm".into());
        }
        let snapshot = self.runtime.block_on(command).map_err(|e| e.to_string())?;
        self.accept_library(snapshot)
    }

    fn accept_library(&mut self, mut snapshot: Value) -> Result<Option<String>, String> {
        let (profiles, folders) = (snapshot["profiles"].take(), snapshot["folders"].take());
        let (Value::Array(profiles), Value::Array(folders)) = (profiles, folders) else {
            return Err("连接数据格式无效".into());
        };
        self.profiles = profiles;
        self.folders = folders;
        Ok(snapshot["createdProfileId"].as_str().map(str::to_owned))
    }

    pub(crate) fn read_preferences(app: &AppHandle) -> Result<Value, String> {
        let prefs = commands::app_get_ui_preferences(app.clone()).map_err(|e| e.to_string())?;
        logging::set_preferences(
            prefs.basic_logging_enabled,
            prefs.diagnostic_log_categories.clone(),
        );
        serde_json::to_value(prefs).map_err(|e| e.to_string())
    }

    pub fn reload(&mut self) -> Result<(), String> {
        self.apply(commands::app_get_connection_library(self.app.clone()))
    }

    pub fn profile_input(&self, id: Option<&str>, input: Value) -> Result<Value, String> {
        if self.locked {
            return Err("请先解锁 FileTerm".into());
        }
        let Value::Object(changes) = input else {
            return Err("连接数据格式无效".into());
        };
        let source = id.or_else(|| changes.get("copyPasswordFromProfileId")?.as_str());
        let previous = match source {
            Some(source) => Some(
                self.profiles
                    .iter()
                    .find(|p| p["id"] == source)
                    .ok_or("连接不存在")?,
            ),
            None => None,
        };
        if previous.is_some_and(|source| {
            changes
                .get("type")
                .is_some_and(|kind| source["type"] != *kind)
        }) {
            return Err("切换连接协议后请另存为新连接".into());
        }
        let mut profile = previous
            .and_then(Value::as_object)
            .cloned()
            .unwrap_or_default();
        let trust = changes
            .get("trustedHostFingerprint")
            .cloned()
            .unwrap_or_default();
        let rdp_trust = changes.get("rdpFingerprint").cloned().unwrap_or_default();
        if id.is_none() {
            profile.remove("certificateFingerprint");
        }
        // The SSH service merges a missing value with the current key under
        // its own lock. Never replay a stale key from the public snapshot.
        profile.remove("trustedHostFingerprint");
        profile.extend(changes);
        for key in [
            "id",
            "order",
            "lastUsedAt",
            "parentId",
            "hasSavedPassword",
            "hasSavedSudoPassword",
            "hasSavedSuPassword",
            "hasSavedOtpSecret",
        ] {
            profile.remove(key);
        }
        let mut profile = Value::Object(profile);
        if profile["type"] == "svn" {
            fileterm_lib::services::connections::normalize_svn_profile(
                profile.as_object_mut().unwrap(),
            )?;
        } else if profile["type"] == "serial" {
            if profile["devicePath"]
                .as_str()
                .is_none_or(|path| path.trim().is_empty())
            {
                return Err("串口设备路径不能为空".into());
            }
            if !matches!(profile["baudRate"].as_u64(), Some(1..=4_294_967_295)) {
                return Err("串口波特率超出范围".into());
            }
        } else if matches!(
            profile["type"].as_str(),
            Some("ssh" | "sftp" | "ftp" | "telnet" | "vnc" | "rdp")
        ) {
            profile["host"] = normalize_host(profile["host"].as_str().unwrap_or_default())?.into();
            if !matches!(profile["port"].as_u64(), Some(1..=65535)) {
                return Err("请输入 1 到 65535 之间的端口号".into());
            }
        } else {
            return Err("连接协议无效".into());
        }
        // The SSH route validator needs the edited id to reject self references.
        if let Some(id) = id {
            profile["id"] = id.into();
        }
        commands::validate_connection_draft(&profile, &self.profiles)?;
        profile.as_object_mut().unwrap().remove("id");
        if let Some(source) = previous
            && (id.is_none()
                || (matches!(source["type"].as_str(), Some("ssh" | "sftp" | "rdp"))
                    && !crate::editor::same_endpoint(source, &profile)))
        {
            // Explicit null blocks the update command from restoring a pin
            // for another endpoint. Preserve a key accepted during testing.
            profile["trustedHostFingerprint"] =
                trust.as_str().filter(|pin| !pin.trim().is_empty()).into();
            profile["rdpFingerprint"] = rdp_trust;
        }
        if profile["password"].as_str().is_some_and(|s| !s.is_empty()) {
            profile["useEmptyPassword"] = false.into();
            if let Some(overrides) = profile
                .get_mut("connectionOverrides")
                .and_then(Value::as_object_mut)
            {
                overrides.remove("useEmptyPassword");
            }
        }
        Ok(profile)
    }

    pub fn save_profile(&mut self, id: Option<&str>, input: Value) -> Result<String, String> {
        let profile = self.profile_input(id, input)?;
        if ["name", "group"]
            .iter()
            .any(|key| profile[*key].as_str().is_none_or(|s| s.trim().is_empty()))
        {
            return Err("请填写连接名称并选择分组。".into());
        }
        if (matches!(profile["type"].as_str(), Some("ftp" | "sftp"))
            || (profile["type"] == "ssh" && profile["deviceMode"] != "network-device"))
            && profile["remotePath"].as_str().is_none_or(|s| s.is_empty())
        {
            return Err("请输入远程路径。".into());
        }
        match id {
            Some(id) => {
                self.apply(commands::app_update_profile(
                    self.app.clone(),
                    id.into(),
                    profile,
                ))?;
                Ok(id.into())
            }
            None => self
                .apply_snapshot(commands::app_create_profile(self.app.clone(), profile))?
                .ok_or_else(|| "未返回新建连接的标识。".into()),
        }
    }

    pub(crate) fn delete_profile(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Value, AppError>> + use<> {
        commands::app_delete_profile(self.app.clone(), id.into())
    }

    pub fn save_folder(&mut self, id: Option<&str>, name: &str) -> Result<(), String> {
        let name = name.trim();
        if name.is_empty() {
            return Err("文件夹名称不能为空".into());
        }
        let payload = json!({"name": name});
        match id {
            Some(id) => self.apply(commands::app_update_folder(
                self.app.clone(),
                id.into(),
                payload,
            )),
            None => self.apply(commands::app_workspace_mutation(
                self.app.clone(),
                "create-folder".into(),
                payload,
            )),
        }
    }

    pub(crate) fn delete_folder(
        &self,
        id: &str,
    ) -> impl Future<Output = Result<Value, AppError>> + use<> {
        commands::app_delete_folder(self.app.clone(), id.into())
    }

    pub fn move_item(&mut self, id: &str, parent: Option<&str>, order: f64) -> Result<(), String> {
        if !order.is_finite() {
            return Err("排序值无效".into());
        }
        let mut ancestor = parent;
        let mut seen = std::collections::HashSet::new();
        while let Some(current) = ancestor {
            if current == id || !seen.insert(current) {
                return Err("无法将文件夹移入自身或子文件夹".into());
            }
            let folder = self
                .folders
                .iter()
                .find(|folder| folder["id"] == current)
                .ok_or("文件夹不存在")?;
            ancestor = folder["parentId"].as_str();
        }
        self.apply(commands::app_update_entity_order(
            self.app.clone(),
            id.into(),
            parent.map(str::to_owned),
            order,
        ))
    }
}

/// Called under the workspace library lock. The command accepting just an
/// id cannot check a stale editor's endpoint and key before clearing it.
pub(crate) fn clear_ssh_pin(app: &AppHandle, expected: &Value, pin: &str) -> Result<(), AppError> {
    use fileterm_lib::services::profile_ops;
    let changed = || AppError::Command("SSH host identity changed".into());
    let id = expected["id"]
        .as_str()
        .filter(|id| !id.is_empty())
        .ok_or_else(changed)?;
    if expected["type"] != "ssh" || pin.trim().is_empty() {
        return Err(changed());
    }
    let stored_pin = || {
        let (profiles, _) = profile_ops::read_and_heal_profiles(app)?;
        let profile = profiles
            .iter()
            .find(|p| p["id"] == id)
            .ok_or_else(changed)?;
        if !crate::editor::same_endpoint(profile, expected) {
            return Err(changed());
        }
        Ok(profile["trustedHostFingerprint"]
            .as_str()
            .unwrap_or_default()
            .to_owned())
    };
    let current = stored_pin()?;
    if !current.is_empty() {
        if current != pin {
            return Err(changed());
        }
        profile_ops::clear_trusted_host_fingerprint(app, id)?;
        if !stored_pin()?.is_empty() {
            return Err(changed());
        }
    }
    Ok(())
}

// Match packages/shared/src/connection-host.ts, including bracketed IPv6 and zone identifiers.
pub fn normalize_host(host: &str) -> Result<&str, String> {
    let raw = host.trim();
    let host = raw
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .unwrap_or(raw);
    let valid = if host.contains(':') {
        let (address, zone) = host
            .split_once('%')
            .map_or((host, None), |(ip, zone)| (ip, Some(zone)));
        address.parse::<Ipv6Addr>().is_ok()
            && zone.is_none_or(|zone| {
                !zone.is_empty()
                    && zone
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
            })
    } else if host.chars().all(|c| c.is_ascii_digit() || c == '.') {
        host.parse::<Ipv4Addr>().is_ok()
    } else {
        !host
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || "/@?#\\()[]{}".contains(c))
    };
    if valid {
        Ok(host)
    } else {
        Err("请输入有效主机地址，支持域名、IPv4 或 IPv6。".into())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_uses_isolated_runtime_for_tunnels_and_local_bridge() {
        assert!(storage::portable_config_directory().is_none());
        let root = std::env::temp_dir().join(storage::new_id("fileterm-tunnel-startup"));
        let app = AppHandle::from_gpui(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let store = Store::from_app(app).unwrap();
        let mut events = store.app.standalone_runtime().unwrap().subscribe_events();
        store.start_services().unwrap();
        let descriptor = root.join("mcp-runtime.json");
        assert!(descriptor.is_file());
        store.runtime.block_on(async {
            let event = tokio::time::timeout(std::time::Duration::from_secs(5), events.recv())
                .await
                .unwrap()
                .unwrap();
            assert_eq!(event.event, "tunnels:changed");
            commands::shutdown_session_workers(&store.app).await;
        });
        fileterm_lib::services::mcp::remove_runtime_descriptor(&store.app);
        assert!(!descriptor.exists());
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn older_workspace_cannot_remove_newer_bridge() {
        assert!(storage::portable_config_directory().is_none());
        let root = std::env::temp_dir().join(storage::new_id("fileterm-bridge-pair"));
        let open = || {
            let app = AppHandle::from_gpui(StandaloneRuntime::new(
                root.clone(),
                root.clone(),
                root.clone(),
            ));
            let store = Store::from_app(app).unwrap();
            let _runtime = store.runtime.enter();
            fileterm_lib::services::mcp::start_runtime(&store.app).unwrap();
            drop(_runtime);
            store
        };
        let first = open();
        let second = open();
        let path = root.join("mcp-runtime.json");
        fileterm_lib::services::mcp::remove_runtime_descriptor(&first.app);
        assert!(path.is_file());
        fileterm_lib::services::mcp::remove_runtime_descriptor(&second.app);
        assert!(!path.exists());
        drop((first, second));
        let third = open();
        std::fs::write(&path, b"replacement").unwrap();
        fileterm_lib::services::mcp::remove_runtime_descriptor(&third.app);
        assert_eq!(std::fs::read(&path).unwrap(), b"replacement");
        drop(third);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn bridge_startup_reports_an_unwritable_descriptor() {
        assert!(storage::portable_config_directory().is_none());
        let root = std::env::temp_dir().join(storage::new_id("fileterm-bridge-error"));
        let path = root.join("mcp-runtime.json");
        std::fs::create_dir_all(&path).unwrap();
        let app = AppHandle::from_gpui(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let store = Store::from_app(app).unwrap();
        assert!(store.start_services().is_err());
        assert!(path.is_dir());
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn command_help_does_not_require_a_workspace() {
        for args in [
            vec!["mcp", "--help"],
            vec!["cli", "--jsonl", "--help"],
            vec!["help"],
        ] {
            crate::run_command(&args.into_iter().map(String::from).collect::<Vec<_>>()).unwrap();
        }
    }

    #[test]
    fn native_data_is_separate_from_tauri_and_legacy_data() {
        let root = std::env::temp_dir().join(storage::new_id("fileterm-startup"));
        let dir = root.join(fileterm_lib::runtime::GPUI_APP_IDENTIFIER);
        let app = AppHandle::from_gpui(StandaloneRuntime::new(
            dir.clone(),
            dir.clone(),
            root.clone(),
        ));
        assert_eq!(app.config().identifier, "com.fileterm.gpui");
        assert_eq!(storage::storage_root(&app).unwrap(), dir);
        assert!(!root.join("com.fileterm.desktop").exists());
        assert!(!root.join("FileTerm").exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn telnet_name_round_trips_unicode_after_reopen() {
        let (mut store, root) = crate::visual::fixture();
        let name = "otp测试设备 · TELNET 𠮷";
        let id = store
            .save_profile(
                None,
                json!({
                    "type":"telnet","name":name,"group":"默认","host":"127.0.0.1","port":23,
                    "username":"demo","remotePath":"/","authType":"password"
                }),
            )
            .unwrap();
        drop(store);
        let reopened = Store::from_app(AppHandle::from_gpui(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        )))
        .unwrap();
        assert_eq!(
            reopened.profiles.iter().find(|p| p["id"] == id).unwrap()["name"],
            name
        );
        drop(reopened);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn validates_host_and_normalizes_ipv6() {
        assert_eq!(normalize_host(" [fe80::1%eth0] ").unwrap(), "fe80::1%eth0");
        for host in [
            "",
            "10.0.1",
            "256.0.0.1",
            "a/b",
            "a:22",
            "ssh://host",
            "[::1",
            "::1%",
        ] {
            assert!(normalize_host(host).is_err(), "{host}");
        }
    }

    #[test]
    fn library_preserves_private_fields_and_respects_lock() {
        assert!(storage::portable_config_directory().is_none());
        let dir = std::env::temp_dir().join(storage::new_id("fileterm-gpui-test"));
        let open = || {
            Store::from_app(AppHandle::from_web(StandaloneRuntime::new(
                dir.clone(),
                dir.clone(),
                dir.clone(),
            )))
            .unwrap()
        };
        let mut store = open();
        assert_eq!(store.idle_lock_minutes, 0);
        assert!(!store.has_lock_password);
        store.lock();
        assert!(!store.locked);
        store.save_folder(None, "A").unwrap();
        let folder = store.folders[0]["id"].as_str().unwrap().to_owned();
        store
            .save_profile(
                None,
                json!({
                    "type": "ssh", "host": "example.test", "port": 22, "remotePath": ".",
                    "group": "A", "name": "Original", "trustedHostFingerprint": "test-pin",
                    "password": "login-fixture", "sudoPassword": "sudo-fixture", "encoding": "GBK"
                }),
            )
            .unwrap();
        let id = store.profiles[0]["id"].as_str().unwrap().to_owned();
        assert_eq!(store.profiles[0]["parentId"], folder);
        assert!(
            store
                .profile_input(Some(&id), json!({"jumpProfileIds":[id]}))
                .is_err()
        );
        assert!(
            store
                .profile_input(
                    None,
                    json!({
                        "type":"ftp", "host":"ftp.test", "port":990, "securityMode":"implicit",
                        "certificateFingerprint":"bad"
                    })
                )
                .is_err()
        );
        store
            .save_profile(Some(&id), json!({"name": "Renamed", "password": ""}))
            .unwrap();
        store
            .save_profile(
                None,
                json!({"name": "Copy", "copyPasswordFromProfileId": id}),
            )
            .unwrap();
        assert_eq!(store.profiles[0]["encoding"], "GBK");
        assert!(store.profiles[0]["trustedHostFingerprint"].is_null());
        assert_eq!(store.profiles[1]["trustedHostFingerprint"], "test-pin");
        assert_eq!(store.profiles[0]["hasSavedSudoPassword"], false);
        assert_eq!(store.profiles[1]["hasSavedSudoPassword"], true);
        for profile in &store.profiles {
            assert_eq!(profile["hasSavedPassword"], true);
            assert!(profile.get("password").is_none());
        }
        assert!(store.move_item(&folder, Some(&folder), 0.0).is_err());
        store.save_folder(Some(&folder), "B").unwrap();
        assert_eq!(store.profiles[0]["group"], "B");
        store.move_item(&id, None, 1.5).unwrap();
        assert_eq!(store.profiles[1]["order"], 1.5);
        store.apply(store.delete_folder(&folder)).unwrap();
        assert_eq!(store.profiles[0]["group"], "默认");
        commands::app_set_security_settings(
            store.app.clone(),
            serde_json::from_value(json!({
                "lockPassword": "fixture", "lockEnabled": true, "idleLockMinutes": 0
            }))
            .unwrap(),
        )
        .unwrap();
        drop(store);
        let mut store = open();
        assert!(store.locked && store.profiles.is_empty());
        assert_eq!(store.idle_lock_minutes, 0);
        // A settings write can finish after the workspace has locked.
        commands::app_set_security_settings(
            store.app.clone(),
            serde_json::from_value(json!({"idleLockMinutes": 3})).unwrap(),
        )
        .unwrap();
        assert!(store.apply(store.delete_profile(&id)).is_err());
        assert!(
            store
                .runtime
                .block_on(store.verify_unlock("wrong".into()))
                .unwrap()
                .unwrap()
                .is_none()
        );
        assert!(store.locked && store.profiles.is_empty());
        let verified = store
            .runtime
            .block_on(store.verify_unlock("fixture".into()))
            .unwrap()
            .unwrap()
            .unwrap();
        assert!(store.locked && store.profiles.is_empty());
        assert_eq!(store.idle_lock_minutes, 0);
        store.unlock(verified).unwrap();
        assert_eq!(store.idle_lock_minutes, 3);
        assert_eq!(store.profiles.len(), 2);
        store.apply(store.delete_profile(&id)).unwrap();
        assert_eq!(store.profiles.len(), 1);
        commands::app_set_security_settings(
            store.app.clone(),
            serde_json::from_value(json!({"lockEnabled": false})).unwrap(),
        )
        .unwrap();
        drop(store);
        let mut store = open();
        assert!(!store.locked);
        assert_eq!(store.idle_lock_minutes, 3);
        store.lock();
        assert!(store.locked && store.profiles.is_empty());
        drop(store);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
