use serde::{de::DeserializeOwned, Deserialize};
use serde_json::{json, Value};

fn parse<T: DeserializeOwned>(input: &str) -> Result<T, String> {
    quick_xml::de::from_str(input).map_err(|e| format!("Invalid SVN XML: {e}"))
}

#[derive(Deserialize)]
struct List {
    list: Entries<File>,
}

#[derive(Deserialize)]
struct Entries<T> {
    entry: Option<Vec<T>>,
}

#[derive(Deserialize)]
struct File {
    name: String,
    #[serde(rename = "@kind")]
    kind: String,
    size: Option<u64>,
    commit: Revision,
}

#[derive(Deserialize)]
struct Revision {
    #[serde(rename = "@revision")]
    revision: u64,
    #[serde(default)]
    author: String,
    #[serde(default)]
    date: String,
    #[serde(default)]
    msg: String,
}

pub(super) fn list(input: &str) -> Result<Value, String> {
    let mut entries = Vec::new();
    for file in parse::<List>(input)?.list.entry.unwrap_or_default() {
        if !matches!(file.kind.as_str(), "dir" | "file") || file.name.contains('/') {
            return Err("Invalid SVN list entry".into());
        }
        super::paths::validate_relative(&file.name)?;
        let mut entry = json!({
            "name": file.name,
            "kind": file.kind,
            "revision": file.commit.revision,
            "author": file.commit.author,
            "date": file.commit.date,
        });
        if let Some(size) = file.size {
            entry["size"] = size.into();
        }
        entries.push(entry);
    }
    Ok(json!({ "entries": entries }))
}

#[derive(Deserialize)]
struct Log {
    #[serde(default)]
    logentry: Vec<Revision>,
}

pub(in crate::sessions) fn log(input: &str) -> Result<Value, String> {
    let logs: Vec<_> = parse::<Log>(input)?
        .logentry
        .into_iter()
        .map(|entry| {
            json!({
                "revision": entry.revision,
                "author": entry.author,
                "date": entry.date,
                "message": entry.msg,
            })
        })
        .collect();
    Ok(json!({ "logs": logs }))
}

#[derive(Deserialize)]
struct Status {
    target: Entries<Change>,
    #[serde(default)]
    changelist: Vec<Entries<Change>>,
}

#[derive(Deserialize)]
struct Change {
    #[serde(rename = "@path")]
    path: String,
    #[serde(rename = "wc-status")]
    status: WorkingStatus,
}

#[derive(Deserialize)]
struct WorkingStatus {
    #[serde(rename = "@item")]
    item: String,
    #[serde(rename = "@props", default)]
    props: String,
    #[serde(rename = "@tree-conflicted", default)]
    tree_conflicted: bool,
    #[serde(rename = "@switched", default)]
    switched: bool,
}

pub(in crate::sessions) fn status(input: &str, windows_paths: bool) -> Result<Value, String> {
    let data = parse::<Status>(input)?;
    let mut changes = Vec::new();
    for group in std::iter::once(data.target).chain(data.changelist) {
        for entry in group.entry.unwrap_or_default() {
            let status = entry.status;
            let conflicted = status.tree_conflicted
                || status.item == "conflicted"
                || status.props == "conflicted";
            let item = match status.item.as_str() {
                "normal" | "none" if conflicted => "conflicted",
                "normal" if status.props == "modified" => "modified",
                "normal" | "none" | "external" | "ignored" => continue,
                other => other,
            };
            // An SSH working copy uses the server's separators even when the
            // desktop runs on Windows. Backslashes can be literal POSIX names.
            let path = if windows_paths {
                entry.path.replace('\\', "/")
            } else {
                entry.path
            };
            changes.push(json!({ "path": path, "status": item, "conflicted": conflicted }));
        }
    }
    Ok(json!({ "changes": changes }))
}

#[derive(Deserialize)]
pub(super) struct Info {
    pub(super) url: String,
    #[serde(rename = "@kind")]
    pub(super) kind: String,
    #[serde(rename = "wc-info")]
    wc: WorkingInfo,
}

#[derive(Deserialize)]
struct WorkingInfo {
    #[serde(rename = "wcroot-abspath")]
    root: Option<String>,
    schedule: String,
    #[serde(rename = "copy-from-url")]
    copy_from: Option<String>,
}

impl Info {
    pub(super) fn root(&self) -> Option<&str> {
        self.wc.root.as_deref()
    }
    pub(super) fn includes_subtree(&self) -> bool {
        // SVN still commits a directory deletion or copy recursively at depth empty.
        self.kind == "dir"
            && (matches!(self.wc.schedule.as_str(), "delete" | "replace")
                || self.wc.copy_from.is_some())
    }
}

pub(super) fn info(input: &str) -> Result<Vec<Info>, String> {
    parse::<Entries<Info>>(input)?
        .entry
        .ok_or_else(|| "Missing SVN working copy information".into())
}

pub(in crate::sessions) fn working_copy_root(input: &str) -> Result<String, String> {
    info(input)?
        .into_iter()
        .next()
        .and_then(|entry| entry.wc.root)
        .filter(|root| !root.is_empty() && !root.contains(['\r', '\n', '\0']))
        .ok_or_else(|| "Missing SVN working copy root".into())
}

pub(in crate::sessions) fn check_update(input: &str) -> Result<(), String> {
    let data = parse::<Status>(input)?;
    if std::iter::once(data.target)
        .chain(data.changelist)
        .flat_map(|g| g.entry.unwrap_or_default())
        .any(|entry| entry.status.switched)
    {
        return Err("Cannot update a working copy with switched paths".into());
    }
    Ok(())
}
