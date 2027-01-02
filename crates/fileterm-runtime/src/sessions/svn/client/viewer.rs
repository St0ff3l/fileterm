use super::{paths, Client};
use crate::sessions::local_files::validate_local_name;
use std::path::{Path, PathBuf};
use tempfile::TempDir;
use tokio::{
    fs::File,
    io::{AsyncRead, AsyncReadExt, AsyncWriteExt},
};

// Never pass an arbitrary repository filename (scripts, shortcuts, executables) to a launcher.
pub(super) fn external_preview(path: &str) -> bool {
    let extension = Path::new(path)
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or_default();
    matches!(
        extension.to_ascii_lowercase().as_str(),
        "xlsx"
            | "xls"
            | "docx"
            | "doc"
            | "pptx"
            | "ppt"
            | "odt"
            | "ods"
            | "odp"
            | "pdf"
            | "png"
            | "jpg"
            | "jpeg"
            | "gif"
            | "webp"
            | "bmp"
            | "tif"
            | "tiff"
    )
}

fn filename(path: &str) -> Result<&str, String> {
    paths::validate_relative(path)?;
    let name = path.rsplit('/').next().unwrap_or_default();
    validate_local_name(name).map_err(|e| e.to_string())?;
    if !external_preview(path) || name.contains(':') {
        return Err("Export this file to open it outside FileTerm.".into());
    }
    Ok(name)
}

// Stream the exact bytes. An SVN export can materialize svn:special links and
// executable permissions, neither of which belongs in a viewer's scratch copy.
pub(super) async fn write_copy(
    reader: impl AsyncRead + Unpin,
    mut file: File,
) -> Result<(), String> {
    const MAX: u64 = 256 * 1024 * 1024;
    let size = tokio::io::copy(&mut reader.take(MAX + 1), &mut file)
        .await
        .map_err(|e| e.to_string())?;
    if size > MAX {
        return Err("File exceeds 256 MiB. Export the file to view it.".into());
    }
    file.flush().await.map_err(|e| e.to_string())
}

async fn download(
    client: &Client<'_>,
    path: &str,
    revision: Option<u64>,
) -> Result<(TempDir, PathBuf), String> {
    let name = filename(path)?;
    let mut builder = tempfile::Builder::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o700));
    }
    let dir = builder
        .prefix("fileterm-svn-")
        .tempdir()
        .map_err(|e| e.to_string())?;
    let target = dir.path().join(name);
    let file = File::create_new(&target).await.map_err(|e| e.to_string())?;
    let mut cmd = client.command(&["cat"]);
    cmd.arg("--")
        .arg(paths::target(client.base.clone(), path, revision)?);
    client.execute_to(&mut cmd, 180, Some(file)).await?;
    #[cfg(windows)]
    {
        // Preserve Office's Protected View for files from a remote repository.
        if client.base.scheme() != "file" {
            let mut zone = target.as_os_str().to_owned();
            zone.push(":Zone.Identifier");
            tokio::fs::write(zone, b"[ZoneTransfer]\r\nZoneId=3\r\n")
                .await
                .map_err(|e| e.to_string())?;
        }
    }
    let mut permissions = tokio::fs::metadata(&target)
        .await
        .map_err(|e| e.to_string())?
        .permissions();
    permissions.set_readonly(true);
    tokio::fs::set_permissions(&target, permissions)
        .await
        .map_err(|e| e.to_string())?;
    Ok((dir, target))
}

pub(super) async fn open(
    client: &Client<'_>,
    path: &str,
    revision: Option<u64>,
) -> Result<TempDir, String> {
    let (dir, target) = download(client, path, revision).await?;
    tokio::task::spawn_blocking(move || open::that(target))
        .await
        .map_err(|e| e.to_string())?
        .map_err(|e| format!("Cannot open SVN document: {e}"))?;
    Ok(dir)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn only_document_names_can_reach_the_system_viewer() {
        assert_eq!(filename("财务/报表.XLSX").unwrap(), "报表.XLSX");
        for path in [
            "../a.xlsx",
            "a/.svn/b.pdf",
            "a.pdf.lnk",
            "a.txt.exe",
            "a.bat",
            "a.desktop",
            "a.exe:fake.xlsx",
            "a\\b.doc",
            "a.png/",
        ] {
            assert!(filename(path).is_err(), "{path}");
        }
    }

    #[tokio::test]
    async fn binary_copy_keeps_filename_revision_and_exact_bytes_until_drop() {
        let Some(repo) = super::super::tests::repository() else {
            return;
        };
        let url = url::Url::from_file_path(repo.0.join("repo")).unwrap();
        let profile = json!({"remotePath":url.as_str()});
        let client = Client::new(&profile).unwrap();
        let path = "报告 @ 1.xlsx";
        assert_eq!(
            super::super::tests::run(
                &profile,
                super::super::Request::Cat {
                    path: path.into(),
                    revision: None
                }
            )
            .await
            .unwrap(),
            json!({"external":true})
        );
        let source = repo.0.join("report");
        let bytes = b"PK\x03\x04\0\xff\r\n";
        std::fs::write(&source, bytes).unwrap();
        let mut import = client.command(&["import", "-m", "fixture"]);
        import.arg("--").arg(&source).arg(
            paths::target(client.base.clone(), path, None)
                .unwrap()
                .trim_end_matches("@HEAD"),
        );
        client.execute(&mut import, 30).await.unwrap();
        let (dir, copy) = download(&client, path, Some(1)).await.unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                dir.path().metadata().unwrap().permissions().mode() & 0o077,
                0
            );
        }
        assert_eq!(copy.file_name().unwrap(), path);
        assert_eq!(std::fs::read(&copy).unwrap(), bytes);
        assert!(copy.metadata().unwrap().permissions().readonly());
        assert!(download(&client, path, Some(0)).await.is_err());
        drop(dir);
        assert!(!copy.exists());
    }
}
