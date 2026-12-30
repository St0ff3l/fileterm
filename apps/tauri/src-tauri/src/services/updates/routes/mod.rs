use super::{
    select_release, AppHandle, GithubRelease, RoutePreferences, Version, ALL_RELEASES_PAGE,
    RELEASES_API, RELEASE_DOWNLOAD_BASE,
};
use base64::{engine::general_purpose::STANDARD, Engine};
use reqwest::Client;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use tokio::task::JoinSet;

#[cfg(test)]
mod tests;

pub(super) fn routed(route: &str, url: &str) -> String {
    if route == "github" {
        url.into()
    } else {
        format!("{route}/{url}")
    }
}

fn verify(data: &[u8], signature: &[u8], key: &str) -> bool {
    verified_comment(data, signature, key).is_some()
}

pub(super) fn verified_comment(data: &[u8], signature: &[u8], key: &str) -> Option<String> {
    let decode = |bytes: &[u8]| String::from_utf8(STANDARD.decode(bytes).ok()?).ok();
    let key = minisign_verify::PublicKey::decode(&decode(key.trim().as_bytes())?).ok()?;
    let sig = minisign_verify::Signature::decode(&decode(signature.trim_ascii())?).ok()?;
    key.verify(data, &sig, true).ok()?;
    Some(sig.trusted_comment().to_owned())
}

struct Manifest {
    version: Version,
    json: Value,
    authenticated: bool,
    known_tag: bool,
}

struct Measurement {
    route: String,
    ms: u64,
    result: Result<Manifest, &'static str>,
}

pub(super) struct Report {
    pub rows: Vec<Value>,
    pub order: Vec<String>,
    pub manifest: Option<Value>,
    pub release: Option<super::SelectedRelease>,
    pub checked_at: u64,
    pub mode: String,
    pub known_tag: bool,
}

impl Report {
    pub fn snapshot(&self, channel: &str) -> Value {
        json!({"mode":self.mode,"channel":channel,"routes":self.rows,"selected": self.order.first(),"checkedAt":self.checked_at})
    }
}

fn rank(
    rows: Vec<Measurement>,
    prefs: &RoutePreferences,
    release: Option<super::SelectedRelease>,
) -> Report {
    // Prefer the direct copy when equally recent authenticated releases disagree.
    let best = rows
        .iter()
        .filter_map(|row| {
            let m = row.result.as_ref().ok()?;
            (m.authenticated && release.as_ref().is_none_or(|r| m.version >= r.version))
                .then_some((m, row.route == "github"))
        })
        .max_by(|(a, ad), (b, bd)| a.version.cmp(&b.version).then(ad.cmp(bd)))
        .map(|(m, _)| m);
    let mut usable = Vec::new();
    let mut results = Vec::new();
    for row in &rows {
        if prefs.selected != "auto" && prefs.selected != row.route {
            continue;
        }
        let state = match (&row.result, best) {
            (Err(state), _) => *state,
            (Ok(m), Some(target)) if m.version < target.version => "stale",
            (Ok(m), Some(target)) if m.json == target.json => {
                usable.push((row.ms, row.route.clone()));
                "ok"
            }
            _ => "invalid",
        };
        results.push(json!({"route":row.route,"ms":row.ms,"state":state}));
    }
    usable.sort_by_key(|entry| entry.0);
    Report {
        rows: results,
        mode: prefs.selected.clone(),
        order: usable.into_iter().map(|(_, route)| route).collect(),
        manifest: best.map(|m| m.json.clone()),
        known_tag: rows
            .iter()
            .filter_map(|r| r.result.as_ref().ok())
            .any(|m| m.known_tag && best.is_some_and(|b| b.json == m.json)),
        release,
        checked_at: std::time::UNIX_EPOCH
            .elapsed()
            .unwrap_or_default()
            .as_millis() as u64,
    }
}

async fn get(client: &Client, url: String, limit: usize) -> Result<Vec<u8>, &'static str> {
    let mut response = client.get(url).send().await.map_err(|_| "offline")?;
    if response.status() == 404 {
        return Err("missing");
    }
    if !response.status().is_success() {
        return Err("offline");
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(|_| "offline")? {
        if bytes.len() + chunk.len() > limit {
            return Err("invalid");
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

async fn discover(client: &Client, route: &str, channel: &str) -> Option<super::SelectedRelease> {
    let bytes = get(client, routed(route, RELEASES_API), 16 * 1024 * 1024)
        .await
        .ok()?;
    let releases: Vec<GithubRelease> = serde_json::from_slice(&bytes).ok()?;
    select_release(releases, channel).filter(|r| r.tag_name == format!("v{}", r.version))
}

fn valid_payloads(json: &Value, version: &Version) -> bool {
    let prefix = format!("{RELEASE_DOWNLOAD_BASE}/v{version}/");
    json["platforms"].as_object().is_some_and(|entries| {
        !entries.is_empty()
            && entries.values().all(|entry| {
                (json.get("filetermManifestVersion").is_none()
                    || entry["size"]
                        .as_u64()
                        .is_some_and(|n| n > 0 && n <= super::download::MAX_PACKAGE_BYTES))
                    && entry["signature"]
                        .as_str()
                        .is_some_and(|s| !s.trim().is_empty())
                    && entry["url"]
                        .as_str()
                        .and_then(|url| url.strip_prefix(&prefix))
                        .is_some_and(|name| {
                            !name.is_empty()
                                && name != "."
                                && name != ".."
                                && !name.contains(['/', '\\', '?', '#'])
                                && !name.to_ascii_lowercase().contains("%2f")
                        })
            })
    })
}

async fn probe(
    client: &Client,
    route: &str,
    tag: Option<String>,
    channel: &str,
    key: &str,
) -> Result<Manifest, &'static str> {
    // When the API is unreachable, a mirror can discover beta tags. Asset-only
    // proxies can still supply GitHub's latest stable release independently.
    let tag = if tag.is_none() && channel == "beta" && route != "github" {
        tokio::time::timeout(Duration::from_secs(3), discover(client, route, channel))
            .await
            .ok()
            .flatten()
            .map(|r| r.tag_name)
    } else {
        tag
    };
    let url = match &tag {
        Some(tag) => format!("{RELEASE_DOWNLOAD_BASE}/{tag}/latest.json"),
        None => format!("{ALL_RELEASES_PAGE}/latest/download/latest.json"),
    };
    let bytes = get(client, routed(route, &url), 2 * 1024 * 1024).await?;
    let json: Value = serde_json::from_slice(&bytes).map_err(|_| "invalid")?;
    let version =
        Version::parse(json["version"].as_str().ok_or("invalid")?).map_err(|_| "invalid")?;
    if channel == "stable" && !version.pre.is_empty() || !valid_payloads(&json, &version) {
        return Err("invalid");
    }
    let known_tag = tag.is_some();
    if tag.is_some_and(|v| v != format!("v{version}")) {
        return Err("stale");
    }
    let authenticated = if let Some(schema) = json.get("filetermManifestVersion") {
        if schema != 1 {
            return Err("invalid");
        }
        let sig_url = format!("{RELEASE_DOWNLOAD_BASE}/v{version}/latest.json.sig");
        let sig = get(client, routed(route, &sig_url), 8192)
            .await
            .map_err(|e| if e == "missing" { "invalid" } else { e })?;
        if !verify(&bytes, &sig, key) {
            return Err("invalid");
        }
        true
    } else {
        // Older proxy responses can only match a trusted copy byte-for-field.
        route == "github"
    };
    Ok(Manifest {
        version,
        json,
        authenticated,
        known_tag,
    })
}

pub(super) async fn measure(
    app: &AppHandle,
    prefs: &RoutePreferences,
    channel: &str,
) -> Result<Report, String> {
    #[cfg(not(feature = "desktop"))]
    let key = super::native::public_key(app)?;
    #[cfg(feature = "desktop")]
    let key = app
        .tauri()
        .and_then(|a| a.config().plugins.0.get("updater"))
        .and_then(|config| config["pubkey"].as_str())
        .ok_or("未配置更新公钥")?
        .to_owned();
    let client = Client::builder()
        .https_only(true)
        .user_agent("FileTerm-Tauri")
        .connect_timeout(Duration::from_secs(4))
        .build()
        .map_err(|_| "初始化更新请求失败")?;
    let release =
        tokio::time::timeout(Duration::from_secs(6), discover(&client, "github", channel))
            .await
            .ok()
            .flatten();
    let mut candidates = prefs.candidates();
    // A fixed mirror may need GitHub to authenticate a legacy manifest. It
    // never gains a second download candidate.
    if !candidates.iter().any(|r| r == "github") {
        candidates.push("github".into());
    }
    let mut jobs = JoinSet::new();
    for route in candidates {
        let (client, key, channel) = (client.clone(), key.clone(), channel.to_owned());
        let tag = release.as_ref().map(|r| r.tag_name.clone());
        jobs.spawn(async move {
            let start = Instant::now();
            let result = tokio::time::timeout(
                Duration::from_secs(9),
                probe(&client, &route, tag, &channel, &key),
            )
            .await
            .unwrap_or(Err("timeout"));
            Measurement {
                route,
                ms: start.elapsed().as_millis() as u64,
                result,
            }
        });
    }
    let mut rows = Vec::new();
    while let Some(job) = jobs.join_next().await {
        rows.push(job.map_err(|_| "更新线路检测失败")?);
    }
    Ok(rank(rows, prefs, release))
}
