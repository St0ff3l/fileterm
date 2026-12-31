use std::path::{Component, Path, PathBuf};

use crate::services::connections::parse_svn_url;
use crate::sessions::local_files::validate_local_name;
use tokio::fs;
use url::Url;

pub(super) fn validate_relative(path: &str) -> Result<(), String> {
    if path.contains('\\')
        || path.starts_with("^/")
        || path.split('/').any(|part| {
            matches!(part, "" | "." | "..")
                || part.eq_ignore_ascii_case(".svn")
                || part.contains(char::is_control)
        })
    {
        return Err("Invalid relative SVN path".into());
    }
    Ok(())
}

pub(super) fn target(mut base: Url, path: &str, revision: Option<u64>) -> Result<String, String> {
    if !path.is_empty() {
        validate_relative(path)?;
        base.path_segments_mut()
            .map_err(|_| "Invalid SVN URL")?
            .pop_if_empty()
            .extend(path.split('/'));
    }
    // Pin the peg as well as the operative revision so deleted paths still work.
    let peg = revision.map_or_else(|| "HEAD".to_owned(), |n| n.to_string());
    Ok(format!("{base}@{peg}"))
}

pub(super) fn ensure_belongs_to(base: &Url, actual: &str) -> Result<(), String> {
    let url = parse_svn_url(actual)?;
    if !url
        .as_str()
        .strip_prefix(base.as_str().trim_end_matches('/'))
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
    {
        return Err("Working copy does not belong to this SVN repository URL".into());
    }
    Ok(())
}

fn validate_local(path: &Path) -> Result<(), String> {
    if !path.is_absolute() || path.file_name().is_none() {
        return Err("SVN requires an absolute local directory or file path".into());
    }
    for component in path.components() {
        match component {
            Component::ParentDir => return Err("Invalid SVN local path".into()),
            Component::Normal(name) => {
                let name = name.to_str().ok_or("Invalid SVN local filename")?;
                if name.eq_ignore_ascii_case(".svn") {
                    return Err("SVN administrative paths are not targets".into());
                }
                validate_local_name(name).map_err(|e| e.to_string())?;
            }
            _ => {}
        }
    }
    Ok(())
}

async fn metadata(path: &Path) -> Result<Option<std::fs::Metadata>, String> {
    let data = match fs::symlink_metadata(path).await {
        Ok(data) => data,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    #[cfg(windows)]
    let reparse = std::os::windows::fs::MetadataExt::file_attributes(&data) & 0x400 != 0;
    #[cfg(not(windows))]
    let reparse = false;
    if reparse || !data.is_dir() && !data.is_file() {
        return Err("SVN target cannot be a symbolic link or special file".into());
    }
    Ok(Some(data))
}

pub(super) async fn destination(path: &Path, checkout: bool) -> Result<(), String> {
    validate_local(path)?;
    if let Some(data) = metadata(path).await? {
        if checkout && data.is_dir() {
            let mut dir = fs::read_dir(path).await.map_err(|e| e.to_string())?;
            if dir.next_entry().await.map_err(|e| e.to_string())?.is_none() {
                return Ok(());
            }
        }
        return Err(
            "SVN destination already exists. Choose a new path or an empty checkout directory."
                .into(),
        );
    }
    Ok(())
}

pub(in crate::sessions) async fn working_copy(root: &Path, paths: &[String]) -> Result<(), String> {
    validate_local(root)?;
    if !metadata(root).await?.is_some_and(|m| m.is_dir()) {
        return Err("Choose an existing SVN working copy".into());
    }
    for path in paths {
        if path == "." {
            continue;
        }
        validate_relative(path)?;
        let mut item = PathBuf::from(root);
        for component in path.split('/') {
            validate_local_name(component).map_err(|e| e.to_string())?;
            item.push(component);
            if metadata(&item).await?.is_some_and(|m| m.is_dir())
                && metadata(&item.join(".svn")).await?.is_some()
            {
                return Err("SVN target crosses into a nested working copy".into());
            }
        }
    }
    Ok(())
}
