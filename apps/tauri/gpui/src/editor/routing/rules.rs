//! Resolve the same policy hierarchy as ssh-route-rules.ts. Only the
//! selected server's entry can be changed from the connection editor.
use super::super::network::{candidates, proxy_mode};
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, PartialEq, Eq)]
pub(super) enum Source<'a> {
    Server,
    Manual,
    Conflict,
    Tag(&'a str),
    Global,
    Direct,
}

pub(super) fn key(route: &Value) -> Option<String> {
    match route["type"].as_str()? {
        "direct" => Some("direct".into()),
        "proxy" => Some(format!(
            "proxy:{}",
            route["proxyId"].as_str().filter(|s| !s.is_empty())?
        )),
        "interface" => Some(format!(
            "interface:{}",
            route["adapterId"].as_str().filter(|s| !s.is_empty())?
        )),
        _ => None,
    }
}

pub(super) fn valid(rule: &Value) -> bool {
    if rule.is_null() {
        return true;
    }
    if rule["mode"] == "preferred" && !rule["fallback"].is_array() {
        return false;
    }
    let paths = candidates(rule);
    let mut keys = HashSet::new();
    (1..=4).contains(&paths.len()) && paths.iter().all(|p| key(p).is_some_and(|v| keys.insert(v)))
}

pub(super) fn resolve<'a>(
    profile: &'a Value,
    policy: &'a Value,
    server: Option<&str>,
) -> (Source<'a>, &'a Value) {
    if let Some(rule) = server
        .and_then(|id| policy["servers"].get(id))
        .filter(|rule| !rule.is_null())
    {
        return (Source::Server, rule);
    }
    if proxy_mode(profile) != "none" || !profile["sshNetworkInterface"].is_null() {
        return (Source::Manual, &Value::Null);
    }
    let mut matches: Vec<_> = profile["tags"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|tag| {
            let name = tag.as_str()?;
            let item = policy["tags"].get(name)?;
            Some((item["priority"].as_i64()?, name, &item["rule"]))
        })
        .collect();
    matches.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.cmp(b.1)));
    if let Some(&(priority, name, rule)) = matches.first() {
        if matches
            .iter()
            .any(|(p, _, other)| *p == priority && *other != rule)
        {
            return (Source::Conflict, &Value::Null);
        }
        return (Source::Tag(name), rule);
    }
    if !policy["default"].is_null() {
        return (Source::Global, &policy["default"]);
    }
    (Source::Direct, &Value::Null)
}

pub(super) fn change(policy: &Value, profile: &str, rule: &Value) -> Option<Value> {
    if profile.is_empty() || !valid(rule) {
        return None;
    }
    let mut next = policy.clone();
    let servers = next["servers"].as_object_mut()?;
    if rule.is_null() {
        servers.remove(profile);
    } else {
        servers.insert(profile.into(), rule.clone());
    }
    (next != *policy).then_some(next)
}
