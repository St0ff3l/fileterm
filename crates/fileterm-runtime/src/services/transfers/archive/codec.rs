use super::*;
use std::{
    fs,
    io::{self, Error, Read, Write},
};
use tempfile::TempDir;

fn check(cancel: &CancellationToken) -> io::Result<()> {
    if cancel.is_cancelled() {
        return Err(Error::other("已取消"));
    }
    Ok(())
}

pub(super) fn pack(
    out: impl Write,
    base: &Path,
    names: &[String],
    gzip: bool,
    marker: &str,
    cancel: &CancellationToken,
) -> io::Result<()> {
    if gzip {
        let mut gz = flate2::write::GzEncoder::new(out, flate2::Compression::fast());
        write_tar(&mut gz, base, names, marker, cancel)?;
        gz.finish()?;
    } else {
        write_tar(out, base, names, marker, cancel)?;
    }
    Ok(())
}

fn write_tar(
    out: impl Write,
    base: &Path,
    names: &[String],
    marker: &str,
    cancel: &CancellationToken,
) -> io::Result<()> {
    let mut tar = tar::Builder::new(io::BufWriter::with_capacity(128 * 1024, out));
    tar.follow_symlinks(false);
    let mut todo: Vec<PathBuf> = names.iter().map(PathBuf::from).collect();
    let mut count = 0;
    while let Some(rel) = todo.pop() {
        check(cancel)?;
        count += 1;
        if count > MAX_REMOTE_TREE_ENTRIES
            || rel.components().count() > MAX_REMOTE_TREE_DEPTH
            || rel.to_str().is_none()
        {
            return Err(Error::other("打包目录过大、过深或文件名不是 UTF-8"));
        }
        let path = base.join(&rel);
        let meta = fs::symlink_metadata(&path)?;
        if meta.is_dir() {
            tar.append_dir(&rel, &path)?;
            for entry in fs::read_dir(&path)? {
                if todo.len() + count >= MAX_REMOTE_TREE_ENTRIES {
                    return Err(Error::other("文件数量超出限制"));
                }
                todo.push(rel.join(entry?.file_name()));
            }
        } else if meta.is_file() {
            let mut options = fs::OpenOptions::new();
            options.read(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
            }
            let mut file = options.open(&path)?;
            if !file.metadata()?.is_file() {
                return Err(Error::other("源文件已改变"));
            }
            tar.append_file(&rel, &mut file)?;
            if file.metadata()?.len() != meta.len() {
                return Err(Error::other("打包期间源文件大小已改变"));
            }
        } else {
            return Err(Error::other(format!(
                "不支持链接或特殊文件：{}",
                rel.display()
            )));
        }
    }
    check(cancel)?;
    // An interrupted tar stream may be accepted at a record boundary. Only publish a complete batch.
    let mut header = tar::Header::new_gnu();
    header.set_size(0);
    header.set_mode(0o600);
    tar.append_data(&mut header, marker, io::empty())?;
    tar.into_inner()?.flush()
}

pub(super) fn unpack(
    input: impl Read,
    base: &Path,
    names: &[String],
    gzip: bool,
    cancel: &CancellationToken,
) -> io::Result<TempDir> {
    check_targets(base, names)?;
    let stage = tempfile::Builder::new()
        .prefix(".fileterm-")
        .tempdir_in(base)?;
    let mut source = io::BufReader::new(input);
    let reader: Box<dyn Read + '_> = if gzip {
        Box::new(flate2::bufread::GzDecoder::new(&mut source))
    } else {
        Box::new(&mut source)
    };
    let mut tar = tar::Archive::new(io::BufReader::with_capacity(128 * 1024, reader));
    let allowed: HashSet<_> = names.iter().map(String::as_str).collect();
    let mut budget = MAX_REMOTE_TREE_BYTES;
    for (index, item) in tar.entries()?.enumerate() {
        check(cancel)?;
        let mut entry = item?;
        let path = entry.path()?;
        let mut rel = PathBuf::new();
        for part in path.components() {
            if part == std::path::Component::CurDir {
                continue;
            }
            let std::path::Component::Normal(name) = part else {
                return Err(Error::other("归档路径越界"));
            };
            let text = name
                .to_str()
                .ok_or_else(|| Error::other("归档文件名不是 UTF-8"))?;
            validate_transfer_name(text, cfg!(windows)).map_err(Error::other)?;
            if text.contains('\\') || (rel.as_os_str().is_empty() && !allowed.contains(text)) {
                return Err(Error::other("归档包含未选择的路径"));
            }
            rel.push(name);
        }
        if rel.as_os_str().is_empty()
            || index >= MAX_REMOTE_TREE_ENTRIES
            || rel.components().count() > MAX_REMOTE_TREE_DEPTH
        {
            return Err(Error::other("无效或过大的归档目录"));
        }
        let target = stage.path().join(rel);
        let kind = entry.header().entry_type();
        if kind.is_dir() {
            fs::create_dir_all(target)?;
        } else if kind.is_file() {
            let size = entry.size();
            budget = budget
                .checked_sub(size)
                .ok_or_else(|| Error::other("归档超过大小限制"))?;
            fs::create_dir_all(target.parent().unwrap())?;
            let mut file = fs::File::create_new(&target)?;
            if io::copy(&mut entry, &mut file)? != size {
                return Err(Error::other("归档文件不完整"));
            }
            file.flush()?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                if entry.header().mode()? & 0o100 != 0 {
                    file.set_permissions(fs::Permissions::from_mode(0o700))?;
                }
            }
        } else {
            return Err(Error::other("归档包含链接或特殊文件"));
        }
    }
    // tar consumes the first zero block. Drain the second and padding, including the gzip CRC.
    let mut rest = tar.into_inner();
    let mut block = [0; 512];
    rest.read_exact(&mut block)?;
    if block != [0; 512] {
        return Err(Error::other("归档结束块损坏"));
    }
    while let n @ 1..=512 = rest.read(&mut block)? {
        check(cancel)?;
        if block[..n].iter().any(|b| *b != 0) {
            return Err(Error::other("归档尾部数据异常"));
        }
    }
    drop(rest);
    // bsdtar pads a gzip stream on stdout to its tape block size.
    if gzip {
        let mut padding = Vec::new();
        source.take(1024 * 1024 + 1).read_to_end(&mut padding)?;
        if padding.len() > 1024 * 1024 || padding.iter().any(|byte| *byte != 0) {
            return Err(Error::other("GZIP 尾部数据异常"));
        }
    }
    for name in names {
        fs::symlink_metadata(stage.path().join(name))?;
    }
    Ok(stage)
}

fn check_targets(base: &Path, names: &[String]) -> io::Result<()> {
    for name in names {
        match fs::symlink_metadata(base.join(name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => {}
            Err(e) => return Err(e),
            Ok(_) => return Err(Error::other(format!("目标已存在：{name}"))),
        }
    }
    Ok(())
}

pub(super) fn commit(stage: TempDir, base: &Path, names: &[String]) -> io::Result<()> {
    check_targets(base, names)?;
    for name in names {
        let src = stage.path().join(name);
        let dst = base.join(name);
        #[cfg(unix)]
        {
            use std::{ffi::CString, os::unix::ffi::OsStrExt};
            let a = CString::new(src.as_os_str().as_bytes())?;
            let b = CString::new(dst.as_os_str().as_bytes())?;
            // Both strings live through the call. Never replace a concurrently created destination.
            #[cfg(target_os = "macos")]
            let rc = unsafe { libc::renamex_np(a.as_ptr(), b.as_ptr(), libc::RENAME_EXCL) };
            #[cfg(target_os = "linux")]
            let rc = unsafe {
                libc::renameat2(
                    libc::AT_FDCWD,
                    a.as_ptr(),
                    libc::AT_FDCWD,
                    b.as_ptr(),
                    libc::RENAME_NOREPLACE,
                )
            };
            #[cfg(any(target_os = "macos", target_os = "linux"))]
            if rc != 0 {
                return Err(Error::last_os_error());
            }
            #[cfg(not(any(target_os = "macos", target_os = "linux")))]
            return Err(Error::other("平台不支持安全移动"));
        }
        #[cfg(windows)]
        {
            use std::os::windows::ffi::OsStrExt;
            let wide = |p: &Path| {
                p.as_os_str()
                    .encode_wide()
                    .chain(Some(0))
                    .collect::<Vec<_>>()
            };
            #[link(name = "kernel32")]
            unsafe extern "system" {
                fn MoveFileW(a: *const u16, b: *const u16) -> i32;
            }
            if unsafe { MoveFileW(wide(&src).as_ptr(), wide(&dst).as_ptr()) } == 0 {
                return Err(Error::last_os_error());
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod archive_transfer_tests {
    use super::*;

    fn record(path: &str, kind: tar::EntryType) -> Vec<u8> {
        let mut builder = tar::Builder::new(Vec::new());
        let mut header = tar::Header::new_gnu();
        header.set_entry_type(kind);
        header.set_size(0);
        header.set_mode(0o600);
        header.as_mut_bytes()[..path.len()].copy_from_slice(path.as_bytes());
        header.set_cksum();
        builder.append(&header, io::empty()).unwrap();
        builder.into_inner().unwrap()
    }

    #[test]
    fn rejects_unselected_entries_links_traversal_and_truncated_streams() {
        let root = tempfile::tempdir().unwrap();
        let names = ["ok".to_owned()];
        let cancel = CancellationToken::new();
        let valid = record("./ok", tar::EntryType::Regular);
        for bytes in [
            record("other", tar::EntryType::Regular),
            record("ok/../escape", tar::EntryType::Regular),
            record("/ok", tar::EntryType::Regular),
            record("ok", tar::EntryType::Symlink),
            record("ok", tar::EntryType::Link),
            valid[..valid.len() - 512].to_vec(),
        ] {
            assert!(unpack(&bytes[..], root.path(), &names, false, &cancel).is_err());
            assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
        }
        let stage = unpack(&valid[..], root.path(), &names, false, &cancel).unwrap();
        fs::write(root.path().join("ok"), "original").unwrap();
        assert!(commit(stage, root.path(), &names).is_err());
        assert_eq!(fs::read(root.path().join("ok")).unwrap(), b"original");
    }

    #[test]
    fn cancellation_prevents_publish_and_gzip_crc_is_checked() {
        let root = tempfile::tempdir().unwrap();
        let names = ["ok".to_owned()];
        let cancel = CancellationToken::new();
        let valid = record("ok", tar::EntryType::Regular);
        let mut gz = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::fast());
        gz.write_all(&valid).unwrap();
        let mut input = gz.finish().unwrap();
        let crc = input.len() - 8;
        input[crc] ^= 1;
        assert!(unpack(&input[..], root.path(), &names, true, &cancel).is_err());
        cancel.cancel();
        assert!(unpack(&valid[..], root.path(), &names, false, &cancel).is_err());
        assert!(pack(Vec::new(), root.path(), &names, false, "marker", &cancel).is_err());
        assert_eq!(fs::read_dir(root.path()).unwrap().count(), 0);
    }
}
