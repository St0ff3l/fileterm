use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Instant;

use crate::runtime::AppHandle;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tokio::net::TcpStream;
use tokio::time::{timeout, Duration};

use crate::AppError;

mod probe;

const PROXY_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct StoredProxyProfile {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub proxy_type: String, // "socks5" | "http"
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    #[serde(default)]
    pub created_at: u64,
    #[serde(default)]
    pub updated_at: u64,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SaveProxyInput {
    pub id: Option<String>,
    #[serde(default)]
    pub expected_updated_at: Option<u64>,
    pub name: String,
    #[serde(rename = "type")]
    pub proxy_type: String,
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TestProxyInput {
    pub id: Option<String>,
    #[serde(rename = "type")]
    pub proxy_type: Option<String>,
    pub host: Option<String>,
    pub port: Option<u16>,
    pub username: Option<String>,
    pub password: Option<String>,
    pub target: Option<String>,
}

#[derive(Clone, Debug, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ProxyTestResult {
    pub success: bool,
    pub latency_ms: Option<u64>,
    pub error: Option<String>,
}

#[derive(Clone, Default, Deserialize, Serialize)]
struct StoredProxySecrets {
    #[serde(default)]
    version: u32,
    #[serde(default)]
    passwords: HashMap<String, String>,
}

struct ProxyPaths {
    storage_root: PathBuf,
    proxies_path: PathBuf,
    secrets_path: PathBuf,
}

impl ProxyPaths {
    fn lock(&self) -> Result<fs::File, AppError> {
        let guard = crate::storage::lock_store(&self.storage_root.join(".proxies.lock"))?;
        crate::storage::recover_json_pair(&self.secrets_path, &self.proxies_path)?;
        Ok(guard)
    }

    fn for_app(app: &AppHandle) -> Result<Self, AppError> {
        let proxies_path = crate::storage::workspace_file(app, "proxies.json")?;
        let base_dir = proxies_path
            .parent()
            .map(Path::to_path_buf)
            .ok_or_else(|| AppError::Storage("无法解析代理配置存储目录".to_string()))?;
        Ok(Self {
            storage_root: base_dir.clone(),
            secrets_path: base_dir.join("proxy-secrets.json"),
            proxies_path,
        })
    }

    fn for_root(storage_root: &Path) -> Self {
        Self {
            storage_root: storage_root.to_path_buf(),
            proxies_path: storage_root.join("proxies.json"),
            secrets_path: storage_root.join("proxy-secrets.json"),
        }
    }
}

pub(crate) fn lock_storage(root: &Path) -> Result<fs::File, AppError> {
    ProxyPaths::for_root(root).lock()
}

pub(crate) fn names(app: &AppHandle) -> Result<HashMap<String, String>, AppError> {
    let paths = ProxyPaths::for_app(app)?;
    let _store_guard = paths.lock()?;
    Ok(read_proxies(&paths)?
        .into_iter()
        .map(|proxy| (proxy.id, proxy.name))
        .collect())
}

pub fn list(app: &AppHandle) -> Result<Vec<Value>, AppError> {
    let (_profiles_guard, profiles, _) =
        crate::services::profile_ops::read_profiles_for_update(app)?;
    let usage = proxy_usage_info(&profiles);
    let paths = ProxyPaths::for_app(app)?;
    let _store_guard = paths.lock()?;
    let proxies = read_proxies(&paths)?;
    let secrets = read_secrets(&paths)?;

    let list = proxies
        .into_iter()
        .map(|proxy| {
            let info = usage.get(&proxy.id);
            let usage_count = info.map(|(c, _)| *c).unwrap_or(0);
            let connection_names = info.map(|(_, names)| names.clone()).unwrap_or_default();
            let has_password = secrets.passwords.contains_key(&proxy.id);

            serde_json::json!({
                "id": proxy.id,
                "name": proxy.name,
                "type": proxy.proxy_type,
                "host": proxy.host,
                "port": proxy.port,
                "username": proxy.username,
                "hasPassword": has_password,
                "usageCount": usage_count,
                "boundConnectionNames": connection_names,
                "createdAt": proxy.created_at,
                "updatedAt": proxy.updated_at,
            })
        })
        .collect();

    Ok(list)
}

pub fn get_internal(
    storage_root: &Path,
    proxy_id: &str,
) -> Result<Option<StoredProxyProfile>, AppError> {
    let paths = ProxyPaths::for_root(storage_root);
    if !storage_root
        .try_exists()
        .map_err(|e| AppError::Storage(e.to_string()))?
    {
        return Ok(None);
    }
    let _store_guard = paths.lock()?;
    let proxies = read_proxies(&paths)?;
    Ok(proxies.into_iter().find(|p| p.id == proxy_id))
}

fn read_secret(paths: &ProxyPaths, proxy_id: &str) -> Result<Option<String>, AppError> {
    let secrets = read_secrets(paths)?;
    let Some(stored_value) = secrets.passwords.get(proxy_id) else {
        return Ok(None);
    };
    let scope = format!("proxy/{proxy_id}/password");
    let (value, _) = crate::services::secret_crypto::decrypt_or_migrate(
        &paths.storage_root,
        &scope,
        stored_value,
    )?;
    Ok(Some(value))
}

pub fn get_secret_internal(
    storage_root: &Path,
    proxy_id: &str,
) -> Result<Option<String>, AppError> {
    if !storage_root
        .try_exists()
        .map_err(|e| AppError::Storage(e.to_string()))?
    {
        return Ok(None);
    }
    let paths = ProxyPaths::for_root(storage_root);
    let _guard = paths.lock()?;
    read_secret(&paths, proxy_id)
}

pub(crate) fn get_with_secret_internal(
    storage_root: &Path,
    proxy_id: &str,
) -> Result<Option<(StoredProxyProfile, Option<String>)>, AppError> {
    if !storage_root
        .try_exists()
        .map_err(|e| AppError::Storage(e.to_string()))?
    {
        return Ok(None);
    }
    let paths = ProxyPaths::for_root(storage_root);
    let _guard = paths.lock()?;
    let Some(profile) = read_proxies(&paths)?
        .into_iter()
        .find(|profile| profile.id == proxy_id)
    else {
        return Ok(None);
    };
    Ok(Some((profile, read_secret(&paths, proxy_id)?)))
}

pub fn save(app: &AppHandle, input: SaveProxyInput) -> Result<Value, AppError> {
    let name = input.name.trim().to_string();
    if name.is_empty() {
        return Err(AppError::Command("请输入代理名称".to_string()));
    }
    let host = input.host.trim().to_string();
    if host.is_empty() {
        return Err(AppError::Command("请输入代理服务器地址".to_string()));
    }
    if input.port == 0 {
        return Err(AppError::Command("请输入有效的代理端口".to_string()));
    }
    if !matches!(input.proxy_type.as_str(), "socks5" | "http") {
        return Err(AppError::Command(
            "不支持的代理类型，仅支持 SOCKS5 和 HTTP CONNECT".to_string(),
        ));
    }

    let (_profiles_guard, profiles, _) =
        crate::services::profile_ops::read_profiles_for_update(app)?;
    let usage = proxy_usage_info(&profiles);
    let paths = ProxyPaths::for_app(app)?;
    let _store_guard = paths.lock()?;
    let mut proxies = read_proxies(&paths)?;
    let mut secrets = read_secrets(&paths)?;
    let now = now_millis();

    let proxy_id = match input.id.filter(|s| !s.trim().is_empty()) {
        Some(id) => {
            let pos = proxies
                .iter()
                .position(|p| p.id == id)
                .ok_or_else(|| AppError::Command("找不到要修改的代理配置".to_string()))?;
            let existing = &mut proxies[pos];
            if input
                .expected_updated_at
                .is_some_and(|expected| expected != existing.updated_at)
            {
                return Err(AppError::Command(
                    "This configuration changed in another window. Reopen it before saving.".into(),
                ));
            }
            let next_updated_at = existing
                .updated_at
                .checked_add(1)
                .filter(|value| *value <= 9_007_199_254_740_991)
                .ok_or_else(|| AppError::Command("Invalid configuration revision".into()))?
                .max(now);
            existing.name = name.clone();
            existing.proxy_type = input.proxy_type.clone();
            existing.host = host.clone();
            existing.port = input.port;
            existing.username = input.username.filter(|u| !u.trim().is_empty());
            existing.updated_at = next_updated_at;
            id
        }
        None => {
            let id = uuid::Uuid::new_v4().to_string();
            let new_proxy = StoredProxyProfile {
                id: id.clone(),
                name: name.clone(),
                proxy_type: input.proxy_type.clone(),
                host: host.clone(),
                port: input.port,
                username: input.username.filter(|u| !u.trim().is_empty()),
                created_at: now,
                updated_at: now,
            };
            proxies.push(new_proxy);
            id
        }
    };

    let secrets_changed = input.password.is_some();
    if let Some(password) = input.password {
        let trimmed = password.trim();
        if trimmed.is_empty() {
            secrets.passwords.remove(&proxy_id);
        } else {
            let scope = format!("proxy/{proxy_id}/password");
            let encrypted =
                crate::services::secret_crypto::encrypt(&paths.storage_root, &scope, trimmed)?;
            secrets.passwords.insert(proxy_id.clone(), encrypted);
        }
    }

    if secrets_changed {
        crate::storage::write_json_pair(
            &paths.secrets_path,
            &secrets,
            &paths.proxies_path,
            &proxies,
        )?;
    } else {
        write_proxies(&paths, &proxies)?;
    }
    let _ = app.emit("proxies:changed", ());

    let info = usage.get(&proxy_id);
    let usage_count = info.map(|(c, _)| *c).unwrap_or(0);
    let connection_names = info.map(|(_, names)| names.clone()).unwrap_or_default();
    let has_password = secrets.passwords.contains_key(&proxy_id);

    let saved = proxies.into_iter().find(|p| p.id == proxy_id).unwrap();
    Ok(serde_json::json!({
        "id": saved.id,
        "name": saved.name,
        "type": saved.proxy_type,
        "host": saved.host,
        "port": saved.port,
        "username": saved.username,
        "hasPassword": has_password,
        "usageCount": usage_count,
        "boundConnectionNames": connection_names,
        "createdAt": saved.created_at,
        "updatedAt": saved.updated_at,
    }))
}

pub fn delete(app: &AppHandle, proxy_id: &str) -> Result<(), AppError> {
    let (_profiles_guard, profiles, _) =
        crate::services::profile_ops::read_profiles_for_update(app)?;
    let usage = proxy_usage_info(&profiles);
    let paths = ProxyPaths::for_app(app)?;
    let _store_guard = paths.lock()?;
    let mut proxies = read_proxies(&paths)?;
    let position = proxies
        .iter()
        .position(|p| p.id == proxy_id)
        .ok_or_else(|| AppError::Command("要删除的代理不存在".to_string()))?;

    if let Some((count, names)) = usage.get(proxy_id) {
        if *count > 0 {
            return Err(AppError::Command(format!(
                "该代理正在被以下 {} 个连接使用，请先解绑再删除：{}",
                count,
                names.join("、")
            )));
        }
    }

    let mut secrets = read_secrets(&paths)?;
    proxies.remove(position);
    if secrets.passwords.remove(proxy_id).is_some() {
        crate::storage::write_json_pair(
            &paths.secrets_path,
            &secrets,
            &paths.proxies_path,
            &proxies,
        )?;
    } else {
        write_proxies(&paths, &proxies)?;
    }
    let _ = app.emit("proxies:changed", ());

    Ok(())
}

fn parse_probe_target(input: &str) -> Result<(&str, u16), AppError> {
    let text = input.trim();
    let invalid = || AppError::Command("测试目标须为主机:端口，IPv6 请使用 [地址]:端口".into());
    let (host, port) = if let Some(rest) = text.strip_prefix('[') {
        let (host, rest) = rest.split_once(']').ok_or_else(invalid)?;
        host.parse::<std::net::Ipv6Addr>().map_err(|_| invalid())?;
        (host, rest.strip_prefix(':').ok_or_else(invalid)?)
    } else {
        let (host, port) = text.rsplit_once(':').ok_or_else(invalid)?;
        if host.contains(':') {
            return Err(invalid());
        }
        (host, port)
    };
    if host.is_empty()
        || host.len() > 255
        || host.chars().any(|c| {
            c.is_whitespace() || c.is_control() || matches!(c, '/' | '?' | '#' | '@' | '[' | ']')
        })
    {
        return Err(invalid());
    }
    let port = port
        .parse::<u16>()
        .ok()
        .filter(|port| *port > 0)
        .ok_or_else(invalid)?;
    Ok((host, port))
}

pub async fn test_proxy(
    app: &AppHandle,
    input: TestProxyInput,
) -> Result<ProxyTestResult, AppError> {
    let target = input
        .target
        .as_deref()
        .map(str::trim)
        .filter(|target| !target.is_empty())
        .map(parse_probe_target)
        .transpose()?;
    let (proxy_type, host, port, username, password) =
        if let Some(id) = input.id.filter(|s| !s.trim().is_empty()) {
            let paths = ProxyPaths::for_app(app)?;
            let _guard = paths.lock()?;
            let stored = read_proxies(&paths)?
                .into_iter()
                .find(|profile| profile.id == id)
                .ok_or_else(|| AppError::Command("找不到指定的代理配置".to_string()))?;
            let username = stored.username.unwrap_or_default();
            if input
                .proxy_type
                .as_ref()
                .is_some_and(|value| value != &stored.proxy_type)
                || input
                    .host
                    .as_ref()
                    .is_some_and(|value| value != &stored.host)
                || input.port.is_some_and(|value| value != stored.port)
                || input
                    .username
                    .as_ref()
                    .is_some_and(|value| value != &username)
            {
                return Err(AppError::Command(
                    "代理配置已更改，请重新打开后再测试".into(),
                ));
            }
            let password =
                if !username.is_empty() && (target.is_some() || stored.proxy_type == "socks5") {
                    read_secret(&paths, &id)?.unwrap_or_default()
                } else {
                    String::new()
                };
            (
                stored.proxy_type,
                stored.host,
                stored.port,
                username,
                password,
            )
        } else {
            let pt = input
                .proxy_type
                .filter(|s| !s.trim().is_empty())
                .unwrap_or_else(|| "socks5".to_string());
            let h = input
                .host
                .filter(|s| !s.trim().is_empty())
                .ok_or_else(|| AppError::Command("请填写代理主机地址".to_string()))?;
            let p = input
                .port
                .filter(|&p| p > 0)
                .ok_or_else(|| AppError::Command("请填写有效的代理端口".to_string()))?;
            (
                pt,
                h,
                p,
                input.username.unwrap_or_default(),
                input.password.unwrap_or_default(),
            )
        };
    if !matches!(proxy_type.as_str(), "socks5" | "http") {
        return Err(AppError::Command("不支持的代理类型".into()));
    }

    let start = Instant::now();
    if let Some((target_host, target_port)) = target {
        let profile = serde_json::json!({"proxy": {
            "type": proxy_type, "host": host, "port": port,
            "username": username, "password": password
        }});
        return Ok(
            match timeout(
                PROXY_CONNECT_TIMEOUT * 3,
                crate::sessions::ssh::probe_proxy_target(&profile, target_host, target_port),
            )
            .await
            {
                Ok(Ok(())) => ProxyTestResult {
                    success: true,
                    latency_ms: Some(start.elapsed().as_millis() as u64),
                    error: None,
                },
                Ok(Err(error)) => ProxyTestResult {
                    success: false,
                    latency_ms: None,
                    error: Some(error),
                },
                Err(_) => ProxyTestResult {
                    success: false,
                    latency_ms: None,
                    error: Some("代理目标连接超时".into()),
                },
            },
        );
    }
    let addr = if host.contains(':') && !host.starts_with('[') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    };

    let connect_result = timeout(PROXY_CONNECT_TIMEOUT, TcpStream::connect(&addr)).await;
    let mut stream = match connect_result {
        Ok(Ok(stream)) => stream,
        Ok(Err(err)) => {
            return Ok(ProxyTestResult {
                success: false,
                latency_ms: None,
                error: Some(format!("无法连接到代理服务器 ({err})")),
            });
        }
        Err(_) => {
            return Ok(ProxyTestResult {
                success: false,
                latency_ms: None,
                error: Some(format!(
                    "连接代理服务器超时 (超过 {} 秒)",
                    PROXY_CONNECT_TIMEOUT.as_secs()
                )),
            });
        }
    };

    if proxy_type == "socks5" {
        if let Err(error) = probe::socks5(&mut stream, &username, &password).await {
            return Ok(ProxyTestResult {
                success: false,
                latency_ms: None,
                error: Some(error),
            });
        }
    }

    Ok(ProxyTestResult {
        success: true,
        latency_ms: Some(start.elapsed().as_millis() as u64),
        error: None,
    })
}

fn read_proxies(paths: &ProxyPaths) -> Result<Vec<StoredProxyProfile>, AppError> {
    if !paths
        .proxies_path
        .try_exists()
        .map_err(|error| AppError::Storage(error.to_string()))?
    {
        return Ok(Vec::new());
    }
    let content = fs::read_to_string(&paths.proxies_path)
        .map_err(|error| AppError::Storage(format!("无法读取代理配置文件: {error}")))?;
    serde_json::from_str(&content)
        .map_err(|error| AppError::Storage(format!("代理配置 JSON 解析失败: {error}")))
}

fn write_proxies(paths: &ProxyPaths, proxies: &[StoredProxyProfile]) -> Result<(), AppError> {
    let content = serde_json::to_string_pretty(proxies)
        .map_err(|error| AppError::Serialization(error.to_string()))?;
    let temporary = paths
        .storage_root
        .join(format!("proxies.{}.tmp", uuid::Uuid::new_v4()));
    fs::write(&temporary, content)
        .map_err(|error| AppError::Storage(format!("无法写入代理临时文件: {error}")))?;
    crate::storage::replace_file_atomically(&temporary, &paths.proxies_path)
}

fn read_secrets(paths: &ProxyPaths) -> Result<StoredProxySecrets, AppError> {
    if !paths
        .secrets_path
        .try_exists()
        .map_err(|error| AppError::Storage(error.to_string()))?
    {
        return Ok(StoredProxySecrets::default());
    }
    lock_down_file(&paths.secrets_path)?;
    let content = fs::read_to_string(&paths.secrets_path)
        .map_err(|error| AppError::Storage(format!("无法读取代理密码文件: {error}")))?;
    serde_json::from_str(&content)
        .map_err(|error| AppError::Storage(format!("代理密码 JSON 解析失败: {error}")))
}

#[cfg(test)]
fn write_secrets(paths: &ProxyPaths, secrets: &StoredProxySecrets) -> Result<(), AppError> {
    let content = serde_json::to_string_pretty(secrets)
        .map_err(|error| AppError::Serialization(error.to_string()))?;
    let temporary = paths
        .storage_root
        .join(format!("proxy-secrets.{}.tmp", uuid::Uuid::new_v4()));
    fs::write(&temporary, content)
        .map_err(|error| AppError::Storage(format!("无法写入代理密码临时文件: {error}")))?;
    crate::storage::replace_file_atomically(&temporary, &paths.secrets_path)?;
    lock_down_file(&paths.secrets_path)
}

fn proxy_usage_info(profiles: &[Value]) -> HashMap<String, (usize, Vec<String>)> {
    let mut usage = HashMap::new();
    for profile in profiles {
        if let Some(proxy_id) = profile.get("proxyProfileId").and_then(|v| v.as_str()) {
            let name = profile
                .get("name")
                .and_then(|v| v.as_str())
                .unwrap_or("未命名连接")
                .to_string();
            let entry = usage
                .entry(proxy_id.to_string())
                .or_insert_with(|| (0, Vec::new()));
            entry.0 += 1;
            entry.1.push(name);
        }
    }
    usage
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(unix)]
fn lock_down_file(path: &Path) -> Result<(), AppError> {
    use std::os::unix::fs::PermissionsExt;
    fs::set_permissions(path, fs::Permissions::from_mode(0o600))
        .map_err(|error| AppError::Storage(error.to_string()))
}

#[cfg(not(unix))]
fn lock_down_file(_path: &Path) -> Result<(), AppError> {
    Ok(())
}

#[cfg(test)]
mod tests;
