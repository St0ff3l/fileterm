use super::MAX_OUTPUT;
use std::{fs::File, io::Read, path::Path};

pub(super) const UNSAFE_FILE: &str =
    "Choose a regular file inside the working copy without links or administrative paths.";

pub(super) fn validate(path: &str) -> Result<(), String> {
    if path.contains('\\')
        || path.split('/').any(|part| {
            matches!(part, "" | "." | "..")
                || part.eq_ignore_ascii_case(".git")
                || part.eq_ignore_ascii_case(".svn")
                || part.contains(char::is_control)
        })
    {
        return Err(UNSAFE_FILE.into());
    }
    Ok(())
}

pub(super) fn text(bytes: Vec<u8>) -> Result<String, String> {
    if bytes.len() > MAX_OUTPUT {
        return Err("The file exceeds the 8 MiB comparison limit".into());
    }
    if bytes.contains(&0) {
        return Err("Cannot compare a binary file as text".into());
    }
    String::from_utf8(bytes).map_err(|_| "File is not valid UTF-8".into())
}

pub(super) fn read(root: &Path, path: &str) -> Result<Vec<u8>, String> {
    let file = open(root, path).map_err(|_| UNSAFE_FILE)?;
    let metadata = file.metadata().map_err(|_| UNSAFE_FILE)?;
    if !metadata.is_file() {
        return Err(UNSAFE_FILE.into());
    }
    if metadata.len() > MAX_OUTPUT as u64 {
        return Err("The file exceeds the 8 MiB comparison limit".into());
    }
    let mut bytes = Vec::new();
    // The file may have grown since metadata was checked.
    file.take(MAX_OUTPUT as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok(bytes)
}

#[cfg(unix)]
fn open(root: &Path, path: &str) -> std::io::Result<File> {
    use std::{
        ffi::CString,
        io::{Error, ErrorKind},
        mem::MaybeUninit,
        os::{
            fd::{AsRawFd, FromRawFd},
            unix::fs::{MetadataExt, OpenOptionsExt},
        },
    };
    // Pin each directory before looking up the next component. A rename or
    // symlink replacement must not redirect the remainder of the lookup.
    let mut file = File::options()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(root)?;
    let mut parts = path.split('/').peekable();
    while let Some(part) = parts.next() {
        let name = CString::new(part)?;
        let mut flags =
            libc::O_RDONLY | libc::O_CLOEXEC | libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_NOCTTY;
        if parts.peek().is_some() {
            flags |= libc::O_DIRECTORY;
        } else {
            // Reject devices and FIFOs before opening them. Check the open
            // handle again below in case the entry is replaced concurrently.
            let mut stat = MaybeUninit::<libc::stat>::uninit();
            // SAFETY: the directory and NUL-terminated name outlive this call.
            if unsafe {
                libc::fstatat(
                    file.as_raw_fd(),
                    name.as_ptr(),
                    stat.as_mut_ptr(),
                    libc::AT_SYMLINK_NOFOLLOW,
                )
            } != 0
            {
                return Err(Error::last_os_error());
            }
            // SAFETY: fstatat initialized the stat on success.
            if unsafe { stat.assume_init() }.st_mode & libc::S_IFMT != libc::S_IFREG {
                return Err(Error::from(ErrorKind::InvalidInput));
            }
        }
        // SAFETY: name is a single valid component and flags never request creation.
        let fd = unsafe { libc::openat(file.as_raw_fd(), name.as_ptr(), flags) };
        if fd < 0 {
            return Err(Error::last_os_error());
        }
        // SAFETY: a successful openat returns a new descriptor owned by us.
        file = unsafe { File::from_raw_fd(fd) };
    }
    if file.metadata()?.nlink() != 1 {
        return Err(Error::from(ErrorKind::InvalidInput));
    }
    Ok(file)
}

#[cfg(windows)]
fn open(root: &Path, path: &str) -> std::io::Result<File> {
    use std::{
        ffi::OsString,
        fs::symlink_metadata,
        io::{Error, ErrorKind},
        os::windows::{
            ffi::OsStringExt,
            fs::{MetadataExt, OpenOptionsExt},
            io::AsRawHandle,
        },
    };
    use windows_sys::Win32::Storage::FileSystem::{
        GetFileInformationByHandle, GetFinalPathNameByHandleW, BY_HANDLE_FILE_INFORMATION,
        FILE_ATTRIBUTE_REPARSE_POINT, FILE_FLAG_OPEN_REPARSE_POINT,
    };
    let invalid = || Error::from(ErrorKind::InvalidInput);
    if symlink_metadata(root)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(invalid());
    }
    let mut expected = root.canonicalize()?;
    for part in path.split('/') {
        crate::sessions::local_files::validate_local_name(part).map_err(|_| invalid())?;
        expected.push(part);
        if symlink_metadata(&expected)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
            return Err(invalid());
        }
    }
    let file = File::options()
        .read(true)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&expected)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    let mut actual = vec![0_u16; 32768];
    // SAFETY: the handle stays open throughout both queries, and each
    // output buffer is valid for the full length supplied to Win32.
    let len = unsafe {
        if GetFileInformationByHandle(file.as_raw_handle(), &mut info) == 0 {
            return Err(Error::last_os_error());
        }
        GetFinalPathNameByHandleW(
            file.as_raw_handle(),
            actual.as_mut_ptr(),
            actual.len() as u32,
            0,
        )
    } as usize;
    if len == 0
        || len >= actual.len()
        || info.nNumberOfLinks != 1
        || info.dwFileAttributes & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || expected.as_os_str() != OsString::from_wide(&actual[..len])
    {
        return Err(invalid());
    }
    Ok(file)
}

#[cfg(test)]
mod tests {
    use super::super::read_local_file;
    use super::*;
    use std::{fs, path::PathBuf};

    struct Scratch(PathBuf);
    impl Drop for Scratch {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[tokio::test]
    async fn comparison_only_reads_bounded_plain_files_under_the_root() {
        let scratch = Scratch(
            std::env::temp_dir().join(format!("fileterm-compare-{}", uuid::Uuid::new_v4())),
        );
        let root = scratch.0.join("working copy");
        fs::create_dir_all(root.join("nested")).unwrap();
        let name = "nested/文件 with spaces";
        let content = "  retained  \r\n\n";
        fs::write(root.join(name), content).unwrap();
        assert_eq!(read_local_file(&root, name).await.unwrap(), content);
        fs::write(scratch.0.join("outside"), "not in the working copy").unwrap();
        fs::write(root.join("binary"), b"data\0").unwrap();
        fs::write(root.join("encoding"), [0xff]).unwrap();
        File::create(root.join("large"))
            .unwrap()
            .set_len(MAX_OUTPUT as u64 + 1)
            .unwrap();
        for invalid in [
            "",
            "nested",
            "../outside",
            "nested/../../outside",
            "/outside",
            "binary",
            "encoding",
            "large",
        ] {
            assert!(read_local_file(&root, invalid).await.is_err(), "{invalid}");
        }
        for invalid in [
            ".git/config",
            "x/.SvN/wc.db",
            "x/.GiT/config",
            "x\\..\\file",
            "x//file",
        ] {
            assert!(validate(invalid).is_err(), "{invalid}");
        }
        #[cfg(unix)]
        {
            use std::{
                ffi::CString,
                os::unix::{ffi::OsStrExt, fs::symlink},
            };
            symlink(scratch.0.join("outside"), root.join("link")).unwrap();
            symlink(&scratch.0, root.join("linked-dir")).unwrap();
            let pipe = CString::new(root.join("pipe").as_os_str().as_bytes()).unwrap();
            // SAFETY: the temporary FIFO path is NUL-terminated and valid for this call.
            assert_eq!(unsafe { libc::mkfifo(pipe.as_ptr(), 0o600) }, 0);
            for invalid in ["link", "linked-dir/outside", "pipe"] {
                assert!(read_local_file(&root, invalid).await.is_err(), "{invalid}");
            }
        }
    }
}
