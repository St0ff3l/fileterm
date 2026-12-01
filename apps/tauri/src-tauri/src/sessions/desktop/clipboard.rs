use std::sync::{Arc, Mutex};

use ironrdp_cliprdr::{
    backend::CliprdrBackend,
    pdu::{
        ClipboardFormat, ClipboardFormatId, ClipboardGeneralCapabilityFlags, FileContentsRequest,
        FileContentsResponse, FormatDataRequest, FormatDataResponse, LockDataId,
    },
    CliprdrClient,
};
use ironrdp_session::ActiveStage;

pub(super) const LIMIT: usize = 16 * 1024;
const TEXT: ClipboardFormatId = ClipboardFormatId::CF_UNICODETEXT;

pub(crate) type RemoteClipboard = Arc<Mutex<Option<String>>>;

#[derive(Default)]
struct State {
    local: Option<String>,
    request: Option<ClipboardFormatId>,
    available: bool,
    refresh: bool,
    advertise: bool,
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
            state.advertise = true;
        }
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
        if std::mem::take(&mut state.advertise) {
            let formats = [ClipboardFormat::new(TEXT)];
            messages.push(channel.initiate_copy(if state.local.is_some() {
                &formats
            } else {
                &[]
            }));
        }
        if let Some(format) = state.request.take() {
            let response = match state.local.as_deref().filter(|_| format == TEXT) {
                Some(text) => FormatDataResponse::new_unicode_string(text),
                None => FormatDataResponse::new_error(),
            };
            messages.push(channel.submit_format_data(response));
        }
        if std::mem::take(&mut state.refresh) && state.available {
            messages.push(channel.initiate_paste(TEXT));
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

impl CliprdrBackend for Clipboard {
    fn temporary_directory(&self) -> &str {
        ""
    }
    fn client_capabilities(&self) -> ClipboardGeneralCapabilityFlags {
        ClipboardGeneralCapabilityFlags::USE_LONG_FORMAT_NAMES
    }
    fn on_ready(&mut self) {}
    fn on_request_format_list(&mut self) {
        if let Ok(mut state) = self.state.lock() {
            state.advertise = true;
        }
    }
    fn on_process_negotiated_capabilities(&mut self, _: ClipboardGeneralCapabilityFlags) {}
    fn on_remote_copy(&mut self, formats: &[ClipboardFormat]) {
        if let Ok(mut remote) = self.remote.lock() {
            *remote = None;
        }
        if let Ok(mut state) = self.state.lock() {
            state.available = formats.iter().any(|format| format.id == TEXT);
            state.refresh = state.available;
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
            .chunks_exact(2)
            .map(|c| u16::from_le_bytes([c[0], c[1]]))
            .take_while(|&c| c != 0)
            .collect();
        if let Ok(text) = String::from_utf16(&chars) {
            if text.len() <= LIMIT {
                if let Ok(mut remote) = self.remote.lock() {
                    *remote = Some(text);
                }
            }
        }
    }
    fn on_file_contents_request(&mut self, _: FileContentsRequest) {}
    fn on_file_contents_response(&mut self, _: FileContentsResponse<'_>) {}
    fn on_lock(&mut self, _: LockDataId) {}
    fn on_unlock(&mut self, _: LockDataId) {}
}
