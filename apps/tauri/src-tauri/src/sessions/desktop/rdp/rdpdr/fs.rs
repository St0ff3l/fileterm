use std::{
    collections::HashMap,
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Component, Path, PathBuf},
    time::UNIX_EPOCH,
};

pub(super) const STATUS_SUCCESS: u32 = 0x0000_0000;
pub(super) const STATUS_NO_MORE_FILES: u32 = 0x8000_0006;
pub(super) const STATUS_NOT_IMPLEMENTED: u32 = 0xC000_0002;
pub(super) const STATUS_INVALID_HANDLE: u32 = 0xC000_0008;
pub(super) const STATUS_INVALID_PARAMETER: u32 = 0xC000_000D;
pub(super) const STATUS_NO_SUCH_FILE: u32 = 0xC000_000F;
pub(super) const STATUS_END_OF_FILE: u32 = 0xC000_0011;
pub(super) const STATUS_ACCESS_DENIED: u32 = 0xC000_0022;
pub(super) const STATUS_OBJECT_NAME_COLLISION: u32 = 0xC000_0035;
pub(super) const STATUS_NOT_A_DIRECTORY: u32 = 0xC000_0103;
const STATUS_MEDIA_WRITE_PROTECTED: u32 = 0xC000_00A2;
pub(super) const STATUS_NOT_SUPPORTED: u32 = 0xC000_00BB;

const IRP_MJ_CREATE: u32 = 0x0000_0000;
const IRP_MJ_CLOSE: u32 = 0x0000_0002;
const IRP_MJ_READ: u32 = 0x0000_0003;
const IRP_MJ_WRITE: u32 = 0x0000_0004;
const IRP_MJ_QUERY_INFORMATION: u32 = 0x0000_0005;
const IRP_MJ_SET_INFORMATION: u32 = 0x0000_0006;
const IRP_MJ_QUERY_VOLUME_INFORMATION: u32 = 0x0000_000A;
const IRP_MJ_DEVICE_CONTROL: u32 = 0x0000_000E;
const IRP_MJ_QUERY_SECURITY: u32 = 0x0000_0014;
const IRP_MJ_SET_SECURITY: u32 = 0x0000_0015;
const IRP_MJ_DIRECTORY_CONTROL: u32 = 0x0000_000C;
const IRP_MJ_LOCK_CONTROL: u32 = 0x0000_0011;

const IRP_MN_QUERY_DIRECTORY: u32 = 0x0000_0001;
const IRP_MN_NOTIFY_CHANGE_DIRECTORY: u32 = 0x0000_0002;

const FILE_DIRECTORY_FILE: u32 = 0x0000_0001;
const FILE_NON_DIRECTORY_FILE: u32 = 0x0000_0040;
const FILE_DELETE_ON_CLOSE: u32 = 0x0000_1000;

const FILE_SUPERSEDE: u32 = 0;
const FILE_OPEN: u32 = 1;
const FILE_CREATE: u32 = 2;
const FILE_OPEN_IF: u32 = 3;
const FILE_OVERWRITE: u32 = 4;
const FILE_OVERWRITE_IF: u32 = 5;

const FILE_ATTRIBUTE_READONLY: u32 = 0x0000_0001;
const FILE_ATTRIBUTE_DIRECTORY: u32 = 0x0000_0010;
const FILE_ATTRIBUTE_ARCHIVE: u32 = 0x0000_0020;
const FILE_ATTRIBUTE_NORMAL: u32 = 0x0000_0080;

const MAX_RW_BYTES: usize = 1024 * 1024;
const MAX_OPEN_HANDLES: usize = 256;
const MAX_DIR_ENTRIES_PER_HANDLE: usize = 4096;
const MAX_DIR_ENTRIES_PER_SESSION: usize = 16384;
const EPOCH_DIFF_100NS: u64 = 116_444_736_000_000_000;

#[derive(Debug, Clone)]
struct DirEntryMeta {
    name: String,
    is_dir: bool,
    size: u64,
    created: u64,
    accessed: u64,
    written: u64,
    attrs: u32,
}

#[derive(Debug)]
struct OpenHandle {
    device_id: u32,
    path: PathBuf,
    is_dir: bool,
    delete_on_close: bool,
    file: Option<File>,
    dir_listing: Option<(Vec<DirEntryMeta>, usize)>,
}

#[derive(Debug, Default)]
pub(super) struct FsTable {
    next_file_id: u32,
    handles: HashMap<u32, OpenHandle>,
}

impl FsTable {
    fn alloc_id(&mut self) -> u32 {
        loop {
            self.next_file_id = self.next_file_id.wrapping_add(1).max(1);
            if !self.handles.contains_key(&self.next_file_id) {
                return self.next_file_id;
            }
        }
    }

    pub(super) fn remove_device_handles(&mut self, device_id: u32) {
        self.handles
            .retain(|_, handle| handle.device_id != device_id);
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn handle_irp(
        &mut self,
        device_id: u32,
        share_name: &str,
        root: &Path,
        read_only: bool,
        file_id: u32,
        major: u32,
        minor: u32,
        body: &[u8],
    ) -> (u32, Vec<u8>) {
        if !matches!(major, IRP_MJ_CREATE | IRP_MJ_QUERY_VOLUME_INFORMATION)
            && !self
                .handles
                .get(&file_id)
                .is_some_and(|handle| handle.device_id == device_id)
        {
            return (STATUS_INVALID_HANDLE, Vec::new());
        }
        if read_only && matches!(major, IRP_MJ_WRITE | IRP_MJ_SET_INFORMATION) {
            return (STATUS_MEDIA_WRITE_PROTECTED, Vec::new());
        }
        match major {
            IRP_MJ_CREATE => self.irp_create(device_id, root, read_only, body),
            IRP_MJ_CLOSE => self.irp_close(file_id),
            IRP_MJ_READ => self.irp_read(file_id, body),
            IRP_MJ_WRITE => self.irp_write(file_id, body),
            IRP_MJ_QUERY_INFORMATION => self.irp_query_info(file_id, body),
            IRP_MJ_SET_INFORMATION => self.irp_set_info(root, file_id, body),
            IRP_MJ_QUERY_VOLUME_INFORMATION => irp_query_volume(share_name, read_only, body),
            IRP_MJ_DIRECTORY_CONTROL => self.irp_directory(file_id, minor, body),
            IRP_MJ_LOCK_CONTROL => (STATUS_SUCCESS, vec![0_u8; 5]),
            IRP_MJ_DEVICE_CONTROL | IRP_MJ_QUERY_SECURITY | IRP_MJ_SET_SECURITY => {
                (STATUS_NOT_SUPPORTED, Vec::new())
            }
            _ => (STATUS_NOT_IMPLEMENTED, Vec::new()),
        }
    }

    fn irp_create(
        &mut self,
        device_id: u32,
        root: &Path,
        read_only: bool,
        body: &[u8],
    ) -> (u32, Vec<u8>) {
        if self.handles.len() >= MAX_OPEN_HANDLES {
            return (0xC000_011F, Vec::new()); // STATUS_TOO_MANY_OPENED_FILES
        }
        if body.len() < 32 {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        }
        let desired_access = u32::from_le_bytes(body[0..4].try_into().unwrap());
        let create_disposition = u32::from_le_bytes(body[20..24].try_into().unwrap());
        let create_options = u32::from_le_bytes(body[24..28].try_into().unwrap());
        const WRITE_ACCESS: u32 = 0x500D_0116;
        if read_only
            && (desired_access & WRITE_ACCESS != 0
                || create_disposition != FILE_OPEN
                || create_options & FILE_DELETE_ON_CLOSE != 0)
        {
            return (STATUS_MEDIA_WRITE_PROTECTED, Vec::new());
        }
        let path_len = u32::from_le_bytes(body[28..32].try_into().unwrap()) as usize;
        let Some(path_bytes) = body.get(32..).and_then(|bytes| bytes.get(..path_len)) else {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        };
        if !path_len.is_multiple_of(2) {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        }
        let win_path = decode_utf16le_string(path_bytes);

        let Ok(target) = resolve_jailed_path(root, &win_path) else {
            return (STATUS_ACCESS_DENIED, Vec::new());
        };
        let exists = target.exists();
        let wants_dir = (create_options & FILE_DIRECTORY_FILE) != 0;
        let wants_non_dir = (create_options & FILE_NON_DIRECTORY_FILE) != 0;
        let delete_on_close = (create_options & FILE_DELETE_ON_CLOSE) != 0;

        let mut opened_file: Option<File> = None;

        if wants_dir {
            match create_disposition {
                FILE_CREATE => {
                    if exists {
                        return (STATUS_OBJECT_NAME_COLLISION, Vec::new());
                    }
                    if fs::create_dir(&target).is_err() {
                        return (STATUS_ACCESS_DENIED, Vec::new());
                    }
                }
                FILE_OPEN_IF if !exists => {
                    if fs::create_dir(&target).is_err() {
                        return (STATUS_ACCESS_DENIED, Vec::new());
                    }
                }
                _ => {
                    if !exists {
                        return (STATUS_NO_SUCH_FILE, Vec::new());
                    }
                    if !target.is_dir() {
                        return (STATUS_NOT_A_DIRECTORY, Vec::new());
                    }
                }
            }
        } else if !exists || !target.is_dir() || wants_non_dir {
            if exists && target.is_dir() && wants_non_dir {
                return (STATUS_ACCESS_DENIED, Vec::new());
            }
            let write_intent = (desired_access & WRITE_ACCESS) != 0
                || matches!(
                    create_disposition,
                    FILE_CREATE
                        | FILE_SUPERSEDE
                        | FILE_OVERWRITE
                        | FILE_OVERWRITE_IF
                        | FILE_OPEN_IF
                );
            let mut opts = OpenOptions::new();
            opts.read(true);
            match create_disposition {
                FILE_SUPERSEDE | FILE_OVERWRITE_IF => {
                    opts.write(true).create(true).truncate(true);
                }
                FILE_CREATE => {
                    if exists {
                        return (STATUS_OBJECT_NAME_COLLISION, Vec::new());
                    }
                    opts.write(true).create_new(true);
                }
                FILE_OPEN_IF => {
                    opts.write(write_intent).create(true);
                }
                FILE_OVERWRITE => {
                    if !exists {
                        return (STATUS_NO_SUCH_FILE, Vec::new());
                    }
                    opts.write(true).truncate(true);
                }
                _ => {
                    if !exists {
                        return (STATUS_NO_SUCH_FILE, Vec::new());
                    }
                    if write_intent {
                        opts.write(true);
                    }
                }
            }
            match opts.open(&target) {
                Ok(file) => opened_file = Some(file),
                Err(_) if write_intent => {
                    // Retry read-only when server asks OPEN_IF/OPEN with broad flags on read-only file.
                    let Ok(ro) = OpenOptions::new().read(true).open(&target) else {
                        return (STATUS_ACCESS_DENIED, Vec::new());
                    };
                    opened_file = Some(ro);
                }
                Err(_) => return (STATUS_ACCESS_DENIED, Vec::new()),
            }
        }

        let is_dir = target.is_dir();
        let file_id = self.alloc_id();
        self.handles.insert(
            file_id,
            OpenHandle {
                device_id,
                path: target,
                is_dir,
                delete_on_close,
                file: opened_file,
                dir_listing: None,
            },
        );
        let mut out = Vec::with_capacity(5);
        out.extend_from_slice(&file_id.to_le_bytes());
        // MS-RDPEFS assigns a response value by create disposition.
        out.push(match create_disposition {
            FILE_OPEN_IF => 1,
            FILE_OVERWRITE_IF => 3,
            _ => 0,
        });
        (STATUS_SUCCESS, out)
    }

    fn irp_close(&mut self, file_id: u32) -> (u32, Vec<u8>) {
        if let Some(mut handle) = self.handles.remove(&file_id) {
            drop(handle.file.take());
            if handle.delete_on_close {
                if handle.is_dir {
                    let _ = fs::remove_dir(&handle.path);
                } else {
                    let _ = fs::remove_file(&handle.path);
                }
            }
        }
        (STATUS_SUCCESS, vec![0_u8; 4])
    }

    fn irp_read(&mut self, file_id: u32, body: &[u8]) -> (u32, Vec<u8>) {
        if body.len() < 12 {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        }
        let Some(handle) = self.handles.get_mut(&file_id) else {
            return (STATUS_INVALID_HANDLE, Vec::new());
        };
        let Some(file) = handle.file.as_mut() else {
            return (STATUS_INVALID_HANDLE, Vec::new());
        };
        let length = usize::try_from(u32::from_le_bytes(body[0..4].try_into().unwrap()))
            .unwrap_or(0)
            .min(MAX_RW_BYTES);
        let offset = u64::from_le_bytes(body[4..12].try_into().unwrap());
        if file.seek(SeekFrom::Start(offset)).is_err() {
            return (STATUS_ACCESS_DENIED, Vec::new());
        }
        let mut buf = vec![0_u8; 4 + length];
        let mut read_total = 0_usize;
        while read_total < length {
            match file.read(&mut buf[4 + read_total..]) {
                Ok(0) => break,
                Ok(n) => read_total += n,
                Err(_) => return (STATUS_ACCESS_DENIED, Vec::new()),
            }
        }
        if read_total == 0 && length > 0 {
            let mut empty = Vec::with_capacity(4);
            empty.extend_from_slice(&0_u32.to_le_bytes());
            return (STATUS_END_OF_FILE, empty);
        }
        buf[0..4].copy_from_slice(&(read_total as u32).to_le_bytes());
        buf.truncate(4 + read_total);
        (STATUS_SUCCESS, buf)
    }

    fn irp_write(&mut self, file_id: u32, body: &[u8]) -> (u32, Vec<u8>) {
        if body.len() < 12 {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        }
        let Some(handle) = self.handles.get_mut(&file_id) else {
            return (STATUS_INVALID_HANDLE, Vec::new());
        };
        let Some(file) = handle.file.as_mut() else {
            return (STATUS_INVALID_HANDLE, Vec::new());
        };
        let length =
            usize::try_from(u32::from_le_bytes(body[0..4].try_into().unwrap())).unwrap_or(0);
        let offset = u64::from_le_bytes(body[4..12].try_into().unwrap());
        let data_start: usize = if body.len() >= 32 + length { 32 } else { 12 };
        let payload = body
            .get(data_start..data_start.saturating_add(length))
            .unwrap_or(&[]);
        if file.seek(SeekFrom::Start(offset)).is_err() || file.write_all(payload).is_err() {
            return (STATUS_ACCESS_DENIED, Vec::new());
        }
        let mut out = Vec::with_capacity(5);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.push(0);
        (STATUS_SUCCESS, out)
    }

    fn irp_query_info(&self, file_id: u32, body: &[u8]) -> (u32, Vec<u8>) {
        if body.len() < 4 {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        }
        let Some(handle) = self.handles.get(&file_id) else {
            return (STATUS_INVALID_HANDLE, Vec::new());
        };
        let Ok(meta) = entry_meta(&handle.path) else {
            return (STATUS_NO_SUCH_FILE, Vec::new());
        };
        let info_class = u32::from_le_bytes(body[0..4].try_into().unwrap());
        let payload = match info_class {
            4 => {
                // FileBasicInformation (36 bytes)
                let mut b = Vec::with_capacity(36);
                b.extend_from_slice(&meta.created.to_le_bytes());
                b.extend_from_slice(&meta.accessed.to_le_bytes());
                b.extend_from_slice(&meta.written.to_le_bytes());
                b.extend_from_slice(&meta.written.to_le_bytes());
                b.extend_from_slice(&meta.attrs.to_le_bytes());
                b
            }
            5 => {
                // FileStandardInformation (22 bytes)
                let mut b = Vec::with_capacity(22);
                b.extend_from_slice(&meta.size.to_le_bytes());
                b.extend_from_slice(&meta.size.to_le_bytes());
                b.extend_from_slice(&1_u32.to_le_bytes());
                b.push(u8::from(handle.delete_on_close));
                b.push(u8::from(meta.is_dir));
                b
            }
            35 => {
                // FileAttributeTagInformation (8 bytes)
                let mut b = Vec::with_capacity(8);
                b.extend_from_slice(&meta.attrs.to_le_bytes());
                b.extend_from_slice(&0_u32.to_le_bytes());
                b
            }
            _ => return (STATUS_NOT_SUPPORTED, Vec::new()),
        };
        let mut out = Vec::with_capacity(4 + payload.len());
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(&payload);
        (STATUS_SUCCESS, out)
    }

    fn irp_set_info(&mut self, root: &Path, file_id: u32, body: &[u8]) -> (u32, Vec<u8>) {
        if body.len() < 8 {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        }
        let info_class = u32::from_le_bytes(body[0..4].try_into().unwrap());
        let buf_len =
            usize::try_from(u32::from_le_bytes(body[4..8].try_into().unwrap())).unwrap_or(0);
        let data_start: usize = if body.len() >= 32 + buf_len { 32 } else { 8 };
        let data = body
            .get(data_start..data_start.saturating_add(buf_len))
            .unwrap_or(&[]);
        let Some(handle) = self.handles.get_mut(&file_id) else {
            return (STATUS_INVALID_HANDLE, Vec::new());
        };
        let response_length = (buf_len as u32).to_le_bytes();
        match info_class {
            4 => (STATUS_SUCCESS, response_length.to_vec()),
            10 => {
                // MS-RDPEFS 2.2.3.4.3 RDP_FILE_RENAME_INFORMATION:
                // [ReplaceIfExists: u8 (0)][RootDirectory: u8 (1)][FileNameLength: u32 (2..6)][FileName (6..)]
                if data.len() < 6 {
                    return (STATUS_INVALID_PARAMETER, Vec::new());
                }
                let replace = data[0] != 0;
                let name_len =
                    usize::from(u32::from_le_bytes(data[2..6].try_into().unwrap()) as u16);
                let raw_name = decode_utf16le_string(data.get(6..6 + name_len).unwrap_or(&[]));
                let Ok(dest) = resolve_jailed_path(root, &raw_name) else {
                    return (STATUS_ACCESS_DENIED, Vec::new());
                };
                if dest.exists() && !replace {
                    return (STATUS_OBJECT_NAME_COLLISION, Vec::new());
                }
                if fs::rename(&handle.path, &dest).is_err() {
                    return (STATUS_ACCESS_DENIED, Vec::new());
                }
                handle.path = dest;
                (STATUS_SUCCESS, response_length.to_vec())
            }
            13 => {
                // FileDispositionInformation
                handle.delete_on_close = data.first().copied().unwrap_or(1) != 0;
                (STATUS_SUCCESS, response_length.to_vec())
            }
            19 | 20 => {
                if data.len() < 8 {
                    return (STATUS_INVALID_PARAMETER, Vec::new());
                }
                let size = u64::from_le_bytes(data[0..8].try_into().unwrap());
                if let Some(file) = handle.file.as_mut() {
                    if file.set_len(size).is_err() {
                        return (STATUS_ACCESS_DENIED, Vec::new());
                    }
                }
                (STATUS_SUCCESS, response_length.to_vec())
            }
            _ => (STATUS_NOT_SUPPORTED, Vec::new()),
        }
    }

    fn irp_directory(&mut self, file_id: u32, minor: u32, body: &[u8]) -> (u32, Vec<u8>) {
        if minor == IRP_MN_NOTIFY_CHANGE_DIRECTORY {
            return (STATUS_NOT_SUPPORTED, Vec::new());
        }
        if minor != IRP_MN_QUERY_DIRECTORY || body.len() < 9 {
            return (STATUS_INVALID_PARAMETER, Vec::new());
        }
        let initial_query = body[4] != 0;
        let listing_limit = if initial_query {
            let cached_elsewhere: usize = self
                .handles
                .iter()
                .filter(|(id, _)| **id != file_id)
                .filter_map(|(_, handle)| handle.dir_listing.as_ref())
                .map(|(entries, _)| entries.len())
                .sum();
            MAX_DIR_ENTRIES_PER_HANDLE
                .min(MAX_DIR_ENTRIES_PER_SESSION.saturating_sub(cached_elsewhere))
        } else {
            0
        };
        let Some(handle) = self.handles.get_mut(&file_id) else {
            return (STATUS_INVALID_HANDLE, Vec::new());
        };
        if !handle.is_dir {
            return (STATUS_NOT_A_DIRECTORY, Vec::new());
        }
        let info_class = u32::from_le_bytes(body[0..4].try_into().unwrap());
        if initial_query {
            handle.dir_listing = None;
            let path_len = u32::from_le_bytes(body[5..9].try_into().unwrap()) as usize;
            let Some(path_bytes) = body.get(32..).and_then(|bytes| bytes.get(..path_len)) else {
                return (STATUS_INVALID_PARAMETER, Vec::new());
            };
            if !path_len.is_multiple_of(2) {
                return (STATUS_INVALID_PARAMETER, Vec::new());
            }
            let pattern_raw = decode_utf16le_string(path_bytes);
            let pattern = pattern_raw.rsplit(['\\', '/']).next().unwrap_or("*");

            let read_dir = match fs::read_dir(&handle.path) {
                Ok(entries) => entries,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                    return (STATUS_NO_SUCH_FILE, Vec::new());
                }
                Err(_) => return (STATUS_ACCESS_DENIED, Vec::new()),
            };
            let mut items = Vec::new();
            for entry in read_dir.flatten() {
                let name = entry.file_name().to_string_lossy().into_owned();
                if glob_matches(pattern, &name) {
                    if let Ok(mut meta) = entry_meta(&entry.path()) {
                        if items.len() >= listing_limit {
                            return (0xC000_009A, Vec::new()); // STATUS_INSUFFICIENT_RESOURCES
                        }
                        meta.name = name;
                        items.push(meta);
                    }
                }
            }
            handle.dir_listing = Some((items, 0));
        }

        let Some((items, cursor)) = handle.dir_listing.as_mut() else {
            return (STATUS_NO_MORE_FILES, Vec::new());
        };
        let Some(entry) = items.get(*cursor) else {
            handle.dir_listing = None;
            let status = if initial_query {
                STATUS_NO_SUCH_FILE
            } else {
                STATUS_NO_MORE_FILES
            };
            return (status, Vec::new());
        };
        let encoded = match encode_dir_entry(info_class, entry) {
            Some(bytes) => bytes,
            None => return (STATUS_NOT_SUPPORTED, Vec::new()),
        };
        *cursor += 1;
        let mut out = Vec::with_capacity(4 + encoded.len());
        out.extend_from_slice(&(encoded.len() as u32).to_le_bytes());
        out.extend_from_slice(&encoded);
        (STATUS_SUCCESS, out)
    }
}

/// An unsuccessful request still carries the fields required by its response PDU.
pub(super) fn empty_io_reply(major: u32, minor: u32, request: &[u8]) -> Vec<u8> {
    match major {
        IRP_MJ_CREATE | IRP_MJ_WRITE | IRP_MJ_LOCK_CONTROL => vec![0; 5],
        IRP_MJ_DIRECTORY_CONTROL if minor == IRP_MN_QUERY_DIRECTORY => vec![0; 5],
        IRP_MJ_SET_INFORMATION | IRP_MJ_SET_SECURITY => {
            request.get(4..8).unwrap_or(&[0; 4]).to_vec()
        }
        _ => vec![0; 4],
    }
}

fn irp_query_volume(share_name: &str, read_only: bool, body: &[u8]) -> (u32, Vec<u8>) {
    if body.len() < 4 {
        return (STATUS_INVALID_PARAMETER, Vec::new());
    }
    let info_class = u32::from_le_bytes(body[0..4].try_into().unwrap());
    let payload = match info_class {
        1 => {
            // FileFsVolumeInformation
            let mut label = encode_utf16le(share_name);
            label.extend_from_slice(&[0, 0]);
            let mut b = Vec::with_capacity(17 + label.len());
            b.extend_from_slice(&0_u64.to_le_bytes());
            b.extend_from_slice(&0x1234_5678_u32.to_le_bytes());
            b.extend_from_slice(&(label.len() as u32).to_le_bytes());
            // SupportsObjects is followed directly by the label in MS-RDPEFS.
            b.push(0);
            b.extend_from_slice(&label);
            b
        }
        3 => {
            // FileFsSizeInformation
            let mut b = Vec::with_capacity(24);
            b.extend_from_slice(&(1024_u64 * 1024 * 64).to_le_bytes());
            b.extend_from_slice(&(1024_u64 * 1024 * 32).to_le_bytes());
            b.extend_from_slice(&8_u32.to_le_bytes());
            b.extend_from_slice(&512_u32.to_le_bytes());
            b
        }
        4 => {
            // FileFsDeviceInformation: FILE_DEVICE_DISK and FILE_REMOTE_DEVICE.
            let characteristics = 0x10_u32 | if read_only { 0x02 } else { 0 };
            [7_u32.to_le_bytes(), characteristics.to_le_bytes()].concat()
        }
        5 => {
            // FileFsAttributeInformation
            let fs_name = encode_utf16le("FAT32");
            let mut b = Vec::with_capacity(12 + fs_name.len());
            let attributes = 0x0000_0007_u32 | if read_only { 0x0008_0000 } else { 0 };
            b.extend_from_slice(&attributes.to_le_bytes());
            b.extend_from_slice(&255_u32.to_le_bytes());
            b.extend_from_slice(&(fs_name.len() as u32).to_le_bytes());
            b.extend_from_slice(&fs_name);
            b
        }
        7 => {
            // FileFsFullSizeInformation
            let mut b = Vec::with_capacity(32);
            b.extend_from_slice(&(1024_u64 * 1024 * 64).to_le_bytes());
            b.extend_from_slice(&(1024_u64 * 1024 * 32).to_le_bytes());
            b.extend_from_slice(&(1024_u64 * 1024 * 32).to_le_bytes());
            b.extend_from_slice(&8_u32.to_le_bytes());
            b.extend_from_slice(&512_u32.to_le_bytes());
            b
        }
        _ => return (STATUS_NOT_SUPPORTED, Vec::new()),
    };
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
    out.extend_from_slice(&payload);
    (STATUS_SUCCESS, out)
}

fn encode_dir_entry(info_class: u32, entry: &DirEntryMeta) -> Option<Vec<u8>> {
    let name_bytes = encode_utf16le(&entry.name);
    let mut b = Vec::with_capacity(96 + name_bytes.len());
    match info_class {
        1 => {
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&entry.created.to_le_bytes());
            b.extend_from_slice(&entry.accessed.to_le_bytes());
            b.extend_from_slice(&entry.written.to_le_bytes());
            b.extend_from_slice(&entry.written.to_le_bytes());
            b.extend_from_slice(&entry.size.to_le_bytes());
            b.extend_from_slice(&entry.size.to_le_bytes());
            b.extend_from_slice(&entry.attrs.to_le_bytes());
            b.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
            b.extend_from_slice(&name_bytes);
            Some(b)
        }
        2 => {
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&entry.created.to_le_bytes());
            b.extend_from_slice(&entry.accessed.to_le_bytes());
            b.extend_from_slice(&entry.written.to_le_bytes());
            b.extend_from_slice(&entry.written.to_le_bytes());
            b.extend_from_slice(&entry.size.to_le_bytes());
            b.extend_from_slice(&entry.size.to_le_bytes());
            b.extend_from_slice(&entry.attrs.to_le_bytes());
            b.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&name_bytes);
            Some(b)
        }
        3 => {
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&entry.created.to_le_bytes());
            b.extend_from_slice(&entry.accessed.to_le_bytes());
            b.extend_from_slice(&entry.written.to_le_bytes());
            b.extend_from_slice(&entry.written.to_le_bytes());
            b.extend_from_slice(&entry.size.to_le_bytes());
            b.extend_from_slice(&entry.size.to_le_bytes());
            b.extend_from_slice(&entry.attrs.to_le_bytes());
            b.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
            b.extend_from_slice(&0_u32.to_le_bytes());
            // MS-RDPEFS omits the reserved byte after ShortNameLength.
            b.push(0);
            b.extend_from_slice(&[0_u8; 24]);
            b.extend_from_slice(&name_bytes);
            Some(b)
        }
        12 => {
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&0_u32.to_le_bytes());
            b.extend_from_slice(&(name_bytes.len() as u32).to_le_bytes());
            b.extend_from_slice(&name_bytes);
            Some(b)
        }
        _ => None,
    }
}

pub(super) fn resolve_jailed_path(root: &Path, win_rel_path: &str) -> Result<PathBuf, u32> {
    if win_rel_path.contains('\0') {
        return Err(STATUS_ACCESS_DENIED);
    }
    let canonical_root = fs::canonicalize(root).map_err(|_| STATUS_ACCESS_DENIED)?;
    if canonical_root != root {
        return Err(STATUS_ACCESS_DENIED);
    }
    let mut current = canonical_root.clone();
    for segment in win_rel_path.split(['\\', '/']) {
        if segment.is_empty() || segment == "." {
            continue;
        }
        if segment == ".." || segment.contains(':') {
            return Err(STATUS_ACCESS_DENIED);
        }
        let candidate = Path::new(segment);
        let mut comps = candidate.components();
        match (comps.next(), comps.next()) {
            (Some(Component::Normal(part)), None) => current.push(part),
            _ => return Err(STATUS_ACCESS_DENIED),
        }
    }
    if fs::symlink_metadata(&current).is_ok() {
        let canonical = fs::canonicalize(&current).map_err(|_| STATUS_ACCESS_DENIED)?;
        if !canonical.starts_with(&canonical_root) {
            return Err(STATUS_ACCESS_DENIED);
        }
        return Ok(canonical);
    }
    if let Some(parent) = current.parent() {
        if parent.exists() {
            let canonical_parent = fs::canonicalize(parent).map_err(|_| STATUS_ACCESS_DENIED)?;
            if !canonical_parent.starts_with(&canonical_root) {
                return Err(STATUS_ACCESS_DENIED);
            }
        }
    }
    Ok(current)
}

fn entry_meta(path: &Path) -> std::io::Result<DirEntryMeta> {
    let meta = fs::metadata(path)?;
    let is_dir = meta.is_dir();
    let mut attrs = if is_dir {
        FILE_ATTRIBUTE_DIRECTORY
    } else {
        FILE_ATTRIBUTE_ARCHIVE | FILE_ATTRIBUTE_NORMAL
    };
    if meta.permissions().readonly() {
        attrs |= FILE_ATTRIBUTE_READONLY;
    }
    let written = meta.modified().map(to_filetime).unwrap_or(0);
    let created = meta.created().map(to_filetime).unwrap_or(written);
    let accessed = meta.accessed().map(to_filetime).unwrap_or(written);
    Ok(DirEntryMeta {
        name: String::new(),
        is_dir,
        size: if is_dir { 0 } else { meta.len() },
        created,
        accessed,
        written,
        attrs,
    })
}

fn to_filetime(time: std::time::SystemTime) -> u64 {
    let secs = time
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    secs.saturating_mul(10_000_000)
        .saturating_add(EPOCH_DIFF_100NS)
}

pub(super) fn encode_utf16le(value: &str) -> Vec<u8> {
    value.encode_utf16().flat_map(u16::to_le_bytes).collect()
}

pub(super) fn decode_utf16le_string(bytes: &[u8]) -> String {
    let units: Vec<u16> = bytes
        .as_chunks::<2>()
        .0
        .iter()
        .map(|pair| u16::from_le_bytes(*pair))
        .take_while(|&ch| ch != 0)
        .collect();
    String::from_utf16_lossy(&units)
}

fn glob_matches(pattern: &str, name: &str) -> bool {
    if pattern.is_empty() || pattern == "*" || pattern == "*.*" {
        return true;
    }
    let pat: Vec<char> = pattern.to_lowercase().chars().collect();
    let txt: Vec<char> = name.to_lowercase().chars().collect();
    let (mut p, mut t, mut star, mut match_idx) = (0_usize, 0_usize, None, 0_usize);
    while t < txt.len() {
        if p < pat.len() && (pat[p] == '?' || pat[p] == txt[t]) {
            p += 1;
            t += 1;
        } else if p < pat.len() && pat[p] == '*' {
            star = Some(p);
            match_idx = t;
            p += 1;
        } else if let Some(s) = star {
            p = s + 1;
            match_idx += 1;
            t = match_idx;
        } else {
            return false;
        }
    }
    while p < pat.len() && pat[p] == '*' {
        p += 1;
    }
    p == pat.len()
}

#[cfg(test)]
mod limits_tests {
    use super::*;

    #[test]
    fn file_redirect_refuses_more_handles_before_opening_paths() {
        let mut fs = FsTable::default();
        for id in 1..=MAX_OPEN_HANDLES as u32 {
            fs.handles.insert(
                id,
                OpenHandle {
                    device_id: 1,
                    path: PathBuf::new(),
                    is_dir: true,
                    delete_on_close: false,
                    file: None,
                    dir_listing: None,
                },
            );
        }
        assert_eq!(fs.irp_create(1, Path::new(""), true, &[]).0, 0xC000_011F);
        fs.irp_close(1);
        assert_eq!(
            fs.irp_create(1, Path::new(""), true, &[]).0,
            STATUS_INVALID_PARAMETER
        );
    }
}
