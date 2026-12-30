use std::{
    collections::VecDeque,
    fs::File,
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
};

use ironrdp_cliprdr::{
    backend::CliprdrBackend,
    pdu::{
        ClipboardFileAttributes, ClipboardFormat, ClipboardFormatId,
        ClipboardGeneralCapabilityFlags, FileContentsFlags, FileContentsRequest,
        FileContentsResponse, FileDescriptor, FormatDataRequest, FormatDataResponse, LockDataId,
    },
    CliprdrClient,
};
use ironrdp_session::ActiveStage;
use serde::Serialize;
use tokio::sync::oneshot;

pub(super) const LIMIT: usize = 16 * 1024;
const MAX_CLIPBOARD_FILES: usize = 100;
const MAX_DOWNLOAD_FILE_BYTES: u64 = 512 * 1024 * 1024;
const FILE_CHUNK_SIZE: u32 = 64 * 1024;
const MAX_LOCAL_READ_BYTES: usize = 1024 * 1024;
const TEXT: ClipboardFormatId = ClipboardFormatId::CF_UNICODETEXT;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct RemoteClipboardFile {
    pub index: u32,
    pub name: String,
    pub size: u64,
    pub is_directory: bool,
}

#[derive(Debug, Clone, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RemoteClipboardSnapshot {
    pub version: u64,
    pub text: Option<String>,
    pub files: Vec<RemoteClipboardFile>,
    pub offered_local_files: usize,
}

pub(crate) type RemoteClipboard = Arc<Mutex<RemoteClipboardSnapshot>>;

#[derive(Debug, Clone)]
struct OfferedLocalFile {
    path: PathBuf,
    size: u64,
}

struct ActiveDownload {
    stream_id: u32,
    file_index: u32,
    clip_data_id: Option<u32>,
    target_path: PathBuf,
    file: Option<tempfile::NamedTempFile>,
    total_size: Option<u64>,
    offset: u64,
    completion: Option<oneshot::Sender<Result<String, String>>>,
}

impl std::fmt::Debug for ActiveDownload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ActiveDownload")
            .field("stream_id", &self.stream_id)
            .field("file_index", &self.file_index)
            .field("offset", &self.offset)
            .finish()
    }
}

#[derive(Default)]
struct State {
    local: Option<String>,
    request: Option<ClipboardFormatId>,
    available_text: bool,
    available_file_list: Option<ClipboardFormatId>,
    pending_paste_formats: VecDeque<ClipboardFormatId>,
    advertise: bool,
    local_files: Vec<OfferedLocalFile>,
    pending_local_file_offer: Option<Vec<FileDescriptor>>,
    pending_file_requests: VecDeque<FileContentsRequest>,
    pending_file_responses: VecDeque<FileContentsResponse<'static>>,
    remote_clip_data_id: Option<u32>,
    next_stream_id: u32,
    active_download: Option<ActiveDownload>,
    sync_supported: bool,
}

#[derive(Clone)]
pub(super) struct Clipboard {
    state: Arc<Mutex<State>>,
    remote: RemoteClipboard,
}

impl std::fmt::Debug for Clipboard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("DesktopClipboard")
    }
}

ironrdp_core::impl_as_any!(Clipboard);

impl Clipboard {
    pub(super) fn new(remote: RemoteClipboard) -> Self {
        Self {
            state: Arc::default(),
            remote,
        }
    }

    pub(super) fn send_text(&self, text: String) {
        if let Ok(mut state) = self.state.lock() {
            state.local = Some(text);
            state.local_files.clear();
            state.pending_local_file_offer = None;
            state.advertise = true;
        }
        if let Ok(mut remote) = self.remote.lock() {
            remote.offered_local_files = 0;
        }
    }

    pub(super) fn send_files(&self, paths: Vec<PathBuf>) -> Result<usize, String> {
        let mut offered = Vec::new();
        let mut descriptors = Vec::new();
        for path in paths.into_iter().take(MAX_CLIPBOARD_FILES) {
            let metadata = std::fs::metadata(&path)
                .map_err(|error| format!("Cannot read {}: {error}", path.display()))?;
            if !metadata.is_file() {
                continue;
            }
            let Some(name) = path.file_name().and_then(|s| s.to_str()) else {
                continue;
            };
            let clean_name = sanitize_descriptor_name(name);
            if clean_name.is_empty() || ironrdp_cliprdr::is_windows_device_name(&clean_name) {
                continue;
            }
            let size = metadata.len();
            descriptors.push(
                FileDescriptor::new(clean_name)
                    .with_file_size(size)
                    .with_attributes(ClipboardFileAttributes::ARCHIVE),
            );
            offered.push(OfferedLocalFile { path, size });
        }
        if descriptors.is_empty() {
            return Err("No valid regular files selected for RDP clipboard".into());
        }
        let count = descriptors.len();
        if let Ok(mut state) = self.state.lock() {
            state.local_files = offered;
            state.pending_local_file_offer = Some(descriptors);
            state.advertise = false;
        }
        if let Ok(mut remote) = self.remote.lock() {
            remote.offered_local_files = count;
            remote.version = remote.version.saturating_add(1);
        }
        Ok(count)
    }

    pub(super) fn start_download(
        &self,
        version: u64,
        index: u32,
        target_path: PathBuf,
        completion: oneshot::Sender<Result<String, String>>,
    ) {
        if !self.remote.lock().is_ok_and(|snapshot| {
            snapshot.version == version
                && snapshot
                    .files
                    .iter()
                    .any(|f| f.index == index && !f.is_directory)
        }) {
            let _ = completion.send(Err("Remote clipboard file list changed".into()));
            return;
        }
        let Ok(mut state) = self.state.lock() else {
            let _ = completion.send(Err("Clipboard state unavailable".into()));
            return;
        };
        if state
            .active_download
            .as_ref()
            .and_then(|a| a.completion.as_ref())
            .is_some_and(oneshot::Sender::is_closed)
        {
            state.active_download = None;
        }
        if state.active_download.is_some() {
            let _ = completion.send(Err(
                "Another clipboard file download is already active".into()
            ));
            return;
        }
        state.next_stream_id = state.next_stream_id.wrapping_add(1);
        let stream_id = state.next_stream_id;
        let clip_data_id = state.remote_clip_data_id;
        state.active_download = Some(ActiveDownload {
            stream_id,
            file_index: index,
            clip_data_id,
            target_path,
            file: None,
            total_size: None,
            offset: 0,
            completion: Some(completion),
        });
        state.pending_file_requests.push_back(FileContentsRequest {
            stream_id,
            index: index as i32,
            flags: FileContentsFlags::SIZE,
            position: 0,
            requested_size: 8,
            data_id: clip_data_id,
        });
    }

    pub(super) fn take_messages(&self, stage: &mut ActiveStage) -> Result<Vec<Vec<u8>>, String> {
        let Some(channel) = stage.get_svc_processor_mut::<CliprdrClient>() else {
            return Ok(Vec::new());
        };
        let mut state = self
            .state
            .lock()
            .map_err(|_| "Clipboard state unavailable")?;
        let mut messages = Vec::new();
        if channel.is_ready() {
            if let Some(descriptors) = state.pending_local_file_offer.take() {
                match channel.initiate_file_copy(descriptors) {
                    Ok(msg) => messages.push(Ok(msg)),
                    Err(err) => {
                        state.local_files.clear();
                        if let Ok(mut remote) = self.remote.lock() {
                            remote.offered_local_files = 0;
                        }
                        return Err(err.to_string());
                    }
                }
            }
            if std::mem::take(&mut state.advertise) {
                let formats = [ClipboardFormat::new(TEXT)];
                messages.push(channel.initiate_copy(if state.local.is_some() {
                    &formats
                } else {
                    &[]
                }));
            }
            while let Some(response) = state.pending_file_responses.pop_front() {
                messages.push(channel.submit_file_contents(response));
            }
            if let Some(format) = state.request.take() {
                let response = match state.local.as_deref().filter(|_| format == TEXT) {
                    Some(text) => FormatDataResponse::new_unicode_string(text),
                    None => FormatDataResponse::new_error(),
                };
                messages.push(channel.submit_format_data(response));
            }
            while let Some(format) = state.pending_paste_formats.pop_front() {
                messages.push(channel.initiate_paste(format));
            }
            while let Some(request) = state.pending_file_requests.pop_front() {
                if let Ok(msg) = channel.request_file_contents(request) {
                    messages.push(Ok(msg));
                }
            }
        }
        drop(state);
        messages
            .into_iter()
            .map(|message| {
                stage
                    .process_svc_processor_messages(message.map_err(|e| e.to_string())?)
                    .map_err(|e| e.to_string())
            })
            .collect()
    }
}

fn sanitize_descriptor_name(name: &str) -> String {
    name.chars()
        .filter(|ch| {
            !matches!(ch, '\\' | '/' | ':' | '*' | '?' | '"' | '<' | '>' | '|') && !ch.is_control()
        })
        .take(250)
        .collect::<String>()
        .trim()
        .to_string()
}

fn sanitize_remote_file_name(name: &str) -> String {
    let base = Path::new(name)
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or(name)
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(name);
    sanitize_descriptor_name(base)
}

fn finish_download(download: &mut Option<ActiveDownload>, result: Result<String, String>) {
    if let Some(mut active) = download.take() {
        if let Some(tx) = active.completion.take() {
            if tx.is_closed() {
                return;
            }
            let result = result.and_then(|path| {
                let mut file = active.file.take().ok_or("Missing clipboard download")?;
                file.flush()
                    .map_err(|e| format!("Failed to flush downloaded file: {e}"))?;
                file.persist(&active.target_path)
                    .map_err(|e| format!("Failed to save downloaded file: {}", e.error))?;
                Ok(path)
            });
            let _ = tx.send(result);
        }
    }
}

impl CliprdrBackend for Clipboard {
    fn temporary_directory(&self) -> &str {
        ""
    }

    fn client_capabilities(&self) -> ClipboardGeneralCapabilityFlags {
        ClipboardGeneralCapabilityFlags::USE_LONG_FORMAT_NAMES
            | ClipboardGeneralCapabilityFlags::STREAM_FILECLIP_ENABLED
            | ClipboardGeneralCapabilityFlags::FILECLIP_NO_FILE_PATHS
            | ClipboardGeneralCapabilityFlags::CAN_LOCK_CLIPDATA
    }

    fn on_ready(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.sync_supported = true;
        }
    }

    fn on_request_format_list(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.advertise = true;
        }
    }

    fn on_process_negotiated_capabilities(&mut self, _: ClipboardGeneralCapabilityFlags) {}

    fn on_remote_copy(&mut self, formats: &[ClipboardFormat]) {
        if let Ok(mut remote) = self.remote.lock() {
            remote.text = None;
            remote.files.clear();
            remote.version = remote.version.saturating_add(1);
        }
        if let Ok(mut state) = self.state.lock() {
            state.remote_clip_data_id = None;
            state.available_text = formats.iter().any(|format| format.id == TEXT);
            state.available_file_list = formats
                .iter()
                .find(|format| {
                    format.name().is_some_and(|name| {
                        name.value().eq_ignore_ascii_case("FileGroupDescriptorW")
                    })
                })
                .map(|format| format.id);
            state.pending_paste_formats.clear();
            if let Some(file_list_id) = state.available_file_list {
                state.pending_paste_formats.push_back(file_list_id);
            } else if state.available_text {
                state.pending_paste_formats.push_back(TEXT);
            }
        }
    }

    fn on_format_data_request(&mut self, request: FormatDataRequest) {
        if let Ok(mut state) = self.state.lock() {
            state.request = Some(request.format);
        }
    }

    fn on_format_data_response(&mut self, response: FormatDataResponse<'_>) {
        let data = response.data();
        if response.is_error() || data.len() > LIMIT * 2 || !data.len().is_multiple_of(2) {
            return;
        }
        let chars: Vec<_> = data
            .as_chunks::<2>()
            .0
            .iter()
            .map(|chunk| u16::from_le_bytes(*chunk))
            .take_while(|&c| c != 0)
            .collect();
        if let Ok(text) = String::from_utf16(&chars) {
            if text.len() <= LIMIT {
                if let Ok(mut remote) = self.remote.lock() {
                    remote.text = Some(text);
                    remote.version = remote.version.saturating_add(1);
                }
            }
        }
    }

    fn on_remote_file_list(&mut self, files: &[FileDescriptor], clip_data_id: Option<u32>) {
        let mapped: Vec<RemoteClipboardFile> = files
            .iter()
            .enumerate()
            .take(MAX_CLIPBOARD_FILES)
            .filter_map(|(index, desc)| {
                let name = sanitize_remote_file_name(&desc.name);
                if name.is_empty() {
                    return None;
                }
                let is_directory = desc
                    .attributes
                    .is_some_and(|attrs| attrs.contains(ClipboardFileAttributes::DIRECTORY));
                Some(RemoteClipboardFile {
                    index: index as u32,
                    name,
                    size: desc.file_size.unwrap_or(0),
                    is_directory,
                })
            })
            .collect();
        if let Ok(mut state) = self.state.lock() {
            state.remote_clip_data_id = clip_data_id;
        }
        if let Ok(mut remote) = self.remote.lock() {
            remote.files = mapped;
            remote.version = remote.version.saturating_add(1);
        }
    }

    fn on_file_contents_request(&mut self, request: FileContentsRequest) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let response = match usize::try_from(request.index)
            .ok()
            .and_then(|idx| state.local_files.get(idx))
        {
            None => FileContentsResponse::new_error(request.stream_id),
            Some(entry) if request.flags.contains(FileContentsFlags::SIZE) => {
                FileContentsResponse::new_size_response(request.stream_id, entry.size)
            }
            Some(entry) if request.flags.contains(FileContentsFlags::RANGE) => {
                let to_read = usize::try_from(request.requested_size)
                    .unwrap_or(0)
                    .min(MAX_LOCAL_READ_BYTES);
                match File::open(&entry.path).and_then(|mut file| {
                    file.seek(SeekFrom::Start(request.position))?;
                    let mut buf = vec![0_u8; to_read];
                    let mut filled = 0;
                    while filled < to_read {
                        let n = file.read(&mut buf[filled..])?;
                        if n == 0 {
                            break;
                        }
                        filled += n;
                    }
                    buf.truncate(filled);
                    Ok(buf)
                }) {
                    Ok(bytes) => FileContentsResponse::new_data_response(request.stream_id, bytes),
                    Err(_) => FileContentsResponse::new_error(request.stream_id),
                }
            }
            Some(_) => FileContentsResponse::new_error(request.stream_id),
        };
        state.pending_file_responses.push_back(response);
    }

    fn on_file_contents_response(&mut self, response: FileContentsResponse<'_>) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let Some(active) = state.active_download.as_mut() else {
            return;
        };
        if active.stream_id != response.stream_id() {
            return;
        }
        if active
            .completion
            .as_ref()
            .is_some_and(oneshot::Sender::is_closed)
        {
            state.active_download = None;
            return;
        }
        if response.is_error() {
            finish_download(
                &mut state.active_download,
                Err("Remote clipboard file download failed".into()),
            );
            return;
        }
        if active.total_size.is_none() {
            let Ok(size) = response.data_as_size() else {
                finish_download(
                    &mut state.active_download,
                    Err("Invalid remote file size response".into()),
                );
                return;
            };
            if size > MAX_DOWNLOAD_FILE_BYTES {
                finish_download(
                    &mut state.active_download,
                    Err("Remote clipboard file exceeds 512 MiB limit".into()),
                );
                return;
            }
            let parent = active.target_path.parent().unwrap_or(Path::new("."));
            match tempfile::NamedTempFile::new_in(parent) {
                Ok(file) => active.file = Some(file),
                Err(error) => {
                    finish_download(
                        &mut state.active_download,
                        Err(format!("Failed to create target file: {error}")),
                    );
                    return;
                }
            }
            active.total_size = Some(size);
            if size == 0 {
                let path = active.target_path.to_string_lossy().into_owned();
                finish_download(&mut state.active_download, Ok(path));
                return;
            }
            let chunk =
                u32::try_from(size.min(u64::from(FILE_CHUNK_SIZE))).unwrap_or(FILE_CHUNK_SIZE);
            let file_index = active.file_index;
            let clip_data_id = active.clip_data_id;
            state.next_stream_id = state.next_stream_id.wrapping_add(1);
            let next_stream = state.next_stream_id;
            if let Some(active) = state.active_download.as_mut() {
                active.stream_id = next_stream;
            }
            state.pending_file_requests.push_back(FileContentsRequest {
                stream_id: next_stream,
                index: file_index as i32,
                flags: FileContentsFlags::RANGE,
                position: 0,
                requested_size: chunk,
                data_id: clip_data_id,
            });
            return;
        }

        let data = response.data();
        let total = active.total_size.unwrap_or(0);
        if data.is_empty() || data.len() as u64 > total.saturating_sub(active.offset) {
            finish_download(
                &mut state.active_download,
                Err("Invalid clipboard file length".into()),
            );
            return;
        }
        if let Some(file) = active.file.as_mut() {
            if let Err(error) = file.write_all(data) {
                finish_download(
                    &mut state.active_download,
                    Err(format!("Failed to write downloaded file: {error}")),
                );
                return;
            }
        }
        active.offset += data.len() as u64;
        if active.offset == total {
            let path = active.target_path.to_string_lossy().into_owned();
            finish_download(&mut state.active_download, Ok(path));
            return;
        }
        let remaining = total.saturating_sub(active.offset);
        let chunk =
            u32::try_from(remaining.min(u64::from(FILE_CHUNK_SIZE))).unwrap_or(FILE_CHUNK_SIZE);
        let offset = active.offset;
        let file_index = active.file_index;
        let clip_data_id = active.clip_data_id;
        state.next_stream_id = state.next_stream_id.wrapping_add(1);
        let next_stream = state.next_stream_id;
        if let Some(active) = state.active_download.as_mut() {
            active.stream_id = next_stream;
        }
        state.pending_file_requests.push_back(FileContentsRequest {
            stream_id: next_stream,
            index: file_index as i32,
            flags: FileContentsFlags::RANGE,
            position: offset,
            requested_size: chunk,
            data_id: clip_data_id,
        });
    }

    fn on_lock(&mut self, _: LockDataId) {}
    fn on_unlock(&mut self, _: LockDataId) {}
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn serves_offered_local_files_for_size_and_range_requests() {
        let dir = std::env::temp_dir().join(format!("fileterm-cliprdr-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let file_path = dir.join("hello.txt");
        std::fs::write(&file_path, b"hello remote clipboard").unwrap();

        let remote = RemoteClipboard::default();
        let mut clip = Clipboard::new(remote.clone());
        let count = clip.send_files(vec![file_path.clone()]).unwrap();
        assert_eq!(count, 1);
        assert_eq!(remote.lock().unwrap().offered_local_files, 1);

        clip.on_file_contents_request(FileContentsRequest {
            stream_id: 1,
            index: 0,
            flags: FileContentsFlags::SIZE,
            position: 0,
            requested_size: 8,
            data_id: None,
        });
        clip.on_file_contents_request(FileContentsRequest {
            stream_id: 2,
            index: 0,
            flags: FileContentsFlags::RANGE,
            position: 6,
            requested_size: 6,
            data_id: None,
        });

        let mut state = clip.state.lock().unwrap();
        let size_resp = state.pending_file_responses.pop_front().unwrap();
        assert_eq!(size_resp.data_as_size().unwrap(), 22);
        let range_resp = state.pending_file_responses.pop_front().unwrap();
        assert_eq!(range_resp.data(), b"remote");

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn failed_or_cancelled_download_preserves_existing_destination() {
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("existing.txt");
        std::fs::write(&dest, b"original").unwrap();
        for case in ["error", "short", "long", "cancel"] {
            let mut clip = Clipboard::new(RemoteClipboard::default());
            let (tx, mut rx) = oneshot::channel();
            clip.on_remote_file_list(&[FileDescriptor::new("report.txt")], Some(1));
            clip.start_download(1, 0, dest.clone(), tx);
            let stream = || {
                clip.state
                    .lock()
                    .unwrap()
                    .active_download
                    .as_ref()
                    .unwrap()
                    .stream_id
            };
            let id = stream();
            if case == "error" {
                clip.on_file_contents_response(FileContentsResponse::new_error(id));
            } else {
                clip.on_file_contents_response(FileContentsResponse::new_size_response(id, 3));
                assert_eq!(std::fs::read(&dest).unwrap(), b"original");
                let id = clip
                    .state
                    .lock()
                    .unwrap()
                    .active_download
                    .as_ref()
                    .unwrap()
                    .stream_id;
                if case == "cancel" {
                    rx.close();
                }
                let data: &[u8] = match case {
                    "short" => b"",
                    "long" => b"abcd",
                    _ => b"abc",
                };
                clip.on_file_contents_response(FileContentsResponse::new_data_response(id, data));
            }
            if case != "cancel" {
                assert!(rx.try_recv().unwrap().is_err());
            }
            assert_eq!(std::fs::read(&dest).unwrap(), b"original");
            assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), 1);
        }
    }

    #[test]
    fn downloads_remote_clipboard_file_via_size_and_range() {
        let dir = std::env::temp_dir().join(format!("fileterm-clipdl-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let out_path = dir.join("downloaded.bin");

        let remote = RemoteClipboard::default();
        let mut clip = Clipboard::new(remote.clone());
        clip.on_remote_file_list(
            &[FileDescriptor::new("..\\..\\evil\\report.pdf").with_file_size(11)],
            Some(99),
        );
        assert_eq!(remote.lock().unwrap().files[0].name, "report.pdf");

        let (tx, mut rx) = oneshot::channel();
        clip.start_download(0, 0, out_path.clone(), tx);
        assert!(rx.try_recv().unwrap().is_err());
        let (tx, mut rx) = oneshot::channel();
        clip.start_download(1, 0, out_path.clone(), tx);
        let size_req = clip
            .state
            .lock()
            .unwrap()
            .pending_file_requests
            .pop_front()
            .unwrap();
        assert!(size_req.flags.contains(FileContentsFlags::SIZE));
        assert_eq!(size_req.data_id, Some(99));

        clip.on_file_contents_response(FileContentsResponse::new_size_response(
            size_req.stream_id,
            11,
        ));
        let range_req = clip
            .state
            .lock()
            .unwrap()
            .pending_file_requests
            .pop_front()
            .unwrap();
        assert!(range_req.flags.contains(FileContentsFlags::RANGE));

        clip.on_file_contents_response(FileContentsResponse::new_data_response(
            range_req.stream_id,
            b"hello world".as_slice(),
        ));
        let result = rx.try_recv().unwrap().unwrap();
        assert_eq!(result, out_path.to_string_lossy());
        assert_eq!(std::fs::read(&out_path).unwrap(), b"hello world");

        let _ = std::fs::remove_dir_all(&dir);
    }
}
