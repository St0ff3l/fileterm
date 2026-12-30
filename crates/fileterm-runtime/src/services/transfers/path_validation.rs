// Names are single path components. Remote paths use POSIX separators even
// when the client runs on Windows; local downloads must also obey host rules.
fn validate_transfer_name(name: &str, windows: bool) -> Result<(), AppError> {
    let invalid = name.is_empty()
        || matches!(name, "." | "..")
        || name.contains(['/', '\0'])
        || (windows
            && (name.chars().any(|c| c < ' ' || "\\:<>\"|?*".contains(c))
                || name.ends_with(['.', ' '])
                || is_windows_device_name(name)));
    if invalid {
        return Err(transfer_error(format!(
            "无效的传输目标名称：{name:?}，请使用当前文件系统支持的单个文件或目录名"
        )));
    }
    Ok(())
}

fn is_windows_device_name(name: &str) -> bool {
    let stem = name
        .split('.')
        .next()
        .unwrap_or_default()
        .trim_end()
        .to_ascii_uppercase();
    matches!(
        stem.as_str(),
        "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
    ) || ["COM", "LPT"].iter().any(|prefix| {
        stem.strip_prefix(prefix).is_some_and(|suffix| {
            matches!(
                suffix,
                "1" | "2" | "3" | "4" | "5" | "6" | "7" | "8" | "9" | "¹" | "²" | "³"
            )
        })
    })
}

fn download_target_name(
    remote_path: &str,
    target_name: Option<String>,
    windows: bool,
) -> Result<String, AppError> {
    let name = target_name.unwrap_or_else(|| {
        remote_path
            .trim_end_matches('/')
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_string()
    });
    validate_transfer_name(&name, windows)?;
    Ok(name)
}

async fn resolve_download_root(directory: &str) -> Result<PathBuf, AppError> {
    let directory = Path::new(directory);
    tokio::fs::create_dir_all(directory)
        .await
        .map_err(|error| transfer_error(error.to_string()))?;
    tokio::fs::canonicalize(directory)
        .await
        .map_err(|error| transfer_error(error.to_string()))
}

async fn checked_download_parent(
    root: &Path,
    directory: &Path,
    create: bool,
) -> Result<bool, AppError> {
    let relative = directory
        .strip_prefix(root)
        .map_err(|_| transfer_error("本地下载路径超出选定目录"))?;
    if tokio::fs::canonicalize(root)
        .await
        .map_err(|error| transfer_error(error.to_string()))?
        != root
    {
        return Err(transfer_error("本地下载根目录已改变"));
    }
    let mut current = root.to_path_buf();
    for component in relative.components() {
        let std::path::Component::Normal(part) = component else {
            return Err(transfer_error("无效的本地下载路径"));
        };
        current.push(part);
        let metadata = match tokio::fs::symlink_metadata(&current).await {
            Ok(metadata) => metadata,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                if !create {
                    return Ok(false);
                }
                match tokio::fs::create_dir(&current).await {
                    Ok(()) => {}
                    Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {}
                    Err(error) => return Err(transfer_error(error.to_string())),
                }
                tokio::fs::symlink_metadata(&current)
                    .await
                    .map_err(|error| transfer_error(error.to_string()))?
            }
            Err(error) => return Err(transfer_error(error.to_string())),
        };
        if metadata.file_type().is_symlink() || !metadata.is_dir() {
            return Err(transfer_error(format!(
                "本地下载目录是符号链接或非目录：{}",
                current.display()
            )));
        }
        #[cfg(windows)]
        if let Some(reason) = windows_reparse_rejection(&current, &metadata).await? {
            return Err(transfer_error(reason));
        }
    }
    Ok(true)
}

async fn check_download_file_parent(
    root: &Path,
    file: &str,
    create: bool,
) -> Result<bool, AppError> {
    let parent = Path::new(file)
        .parent()
        .ok_or_else(|| transfer_error("本地下载路径缺少父目录"))?;
    checked_download_parent(root, parent, create).await
}

#[cfg(test)]
#[path = "tests/path_validation_tests.rs"]
mod path_validation_tests;
