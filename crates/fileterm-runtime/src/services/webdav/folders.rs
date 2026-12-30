use super::*;
use crate::storage::new_id;
use serde_json::json;
use std::collections::{HashMap, HashSet, VecDeque};

/// Resolve parents before children. Matching inside the mapped parent avoids
/// conflating equally named leaves or interpreting slashes in names as paths.
pub(super) fn restore(
    existing: &[Value],
    incoming: Option<&[Value]>,
    profiles: &mut [Value],
    mode: DownloadMode,
) -> Result<Vec<Value>, AppError> {
    let mut folders = if mode == DownloadMode::MergeLocal || incoming.is_none() {
        existing.to_vec()
    } else {
        Vec::new()
    };
    let Some(incoming) = incoming else {
        restore_legacy_groups(&mut folders, profiles);
        return Ok(folders);
    };

    let mut matches = HashMap::<_, VecDeque<_>>::new();
    for folder in &folders {
        if let (Some(name), Some(id)) = (folder["name"].as_str(), folder["id"].as_str()) {
            matches
                .entry((folder["parentId"].as_str().map(str::to_owned), name))
                .or_default()
                .push_back(id.to_owned());
        }
    }
    let mut children = HashMap::<_, Vec<_>>::new();
    let mut ids = HashSet::new();
    for folder in incoming {
        let id = field(folder, "id")?;
        let name = field(folder, "name")?;
        let parent = parent_id(folder)?;
        if !ids.insert(id) || folder["type"] != "folder" || !folder["order"].is_number() {
            return Err(command_error("备份文件夹的类型、标识或排序无效"));
        }
        children.entry(parent).or_default().push((id, name, folder));
    }
    let mut mapped = HashMap::new();
    let mut queue = VecDeque::from([(None, None::<String>)]);
    let mut additions = Vec::new();
    while let Some((source_parent, parent)) = queue.pop_front() {
        for (source, name, folder) in children.remove(&source_parent).unwrap_or_default() {
            let id = matches
                .get_mut(&(parent.clone(), name))
                .and_then(VecDeque::pop_front)
                .unwrap_or_else(|| {
                    let id = new_id("folder");
                    let mut next = json!({
                        "type": "folder", "id": id, "name": name,
                        "parentId": parent, "order": folder["order"]
                    });
                    if let Some(expanded) = folder["isExpanded"].as_bool() {
                        next["isExpanded"] = json!(expanded);
                    }
                    additions.push(next);
                    id
                });
            mapped.insert(source, (id.clone(), name));
            queue.push_back((Some(source), Some(id)));
        }
    }
    if !children.is_empty() {
        return Err(command_error("备份文件夹存在循环或缺少父目录"));
    }
    for profile in profiles {
        if let Some(source) = parent_id(profile)? {
            let (id, name) = mapped
                .get(source)
                .ok_or_else(|| command_error("连接引用的备份文件夹不存在"))?;
            profile["parentId"] = json!(id);
            profile["group"] = json!(name);
        } else {
            profile["parentId"] = Value::Null;
            profile["group"] = json!("默认");
        }
    }
    folders.extend(additions);
    Ok(folders)
}

fn field<'a>(value: &'a Value, key: &str) -> Result<&'a str, AppError> {
    value[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| command_error("备份文件夹字段无效"))
}

fn parent_id(value: &Value) -> Result<Option<&str>, AppError> {
    if value["parentId"].is_null() {
        Ok(None)
    } else {
        field(value, "parentId").map(Some)
    }
}

// Old bundles have no folder records. Never trust their device-local parent IDs.
fn restore_legacy_groups(folders: &mut Vec<Value>, profiles: &mut [Value]) {
    let mut by_name = HashMap::new();
    for folder in folders.iter() {
        if let (Some(name), Some(id)) = (folder["name"].as_str(), folder["id"].as_str()) {
            let entry = by_name
                .entry(name.to_owned())
                .or_insert_with(|| id.to_owned());
            if folder["parentId"].is_null() {
                *entry = id.to_owned();
            }
        }
    }
    for profile in profiles {
        profile["parentId"] = Value::Null;
        let Some(group) = profile["group"]
            .as_str()
            .filter(|s| !s.trim().is_empty() && *s != "默认")
        else {
            continue;
        };
        let id = by_name.entry(group.to_owned()).or_insert_with(|| {
            let id = new_id("folder");
            folders.push(
                json!({"type":"folder","id":id,"name":group,"parentId":null,"order":folders.len()}),
            );
            id
        });
        profile["parentId"] = json!(id);
    }
}

#[cfg(test)]
#[path = "tests/folders.rs"]
mod tests;
