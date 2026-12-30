use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex as StdMutex};
use std::time::{Duration, Instant};

use serde_json::Value;
use tokio::sync::{broadcast, mpsc, Mutex};
use tokio_util::sync::CancellationToken;

use crate::services::workspace::WorkspaceState;

const EVENT_BROADCAST_CAPACITY: usize = 512;
const DOWNLOAD_TOKEN_TTL: Duration = Duration::from_secs(15 * 60);

#[derive(Clone, Debug)]
pub struct RuntimeEvent {
    pub target_window: Option<String>,
    pub event: String,
    pub payload: Value,
}

#[derive(Clone, Debug, serde::Serialize)]
#[serde(
    tag = "type",
    rename_all = "snake_case",
    rename_all_fields = "camelCase"
)]
pub enum WebServerMessage {
    Event {
        event: String,
        payload: Value,
    },
    TerminalData {
        channel_id: u32,
        payload: super::TerminalOutputDelivery,
    },
    #[serde(rename = "channel")]
    ChannelEvent {
        channel_id: u32,
        payload: Value,
    },
    Pong,
}

pub struct StagedDownload {
    pub file_path: PathBuf,
    pub cleanup_dir: Option<PathBuf>,
    pub file_name: String,
    pub content_type: String,
    pub expires_at: Instant,
}

struct ConnectedWebClient {
    window_label: String,
    direct_tx: mpsc::Sender<WebServerMessage>,
    generation: uuid::Uuid,
    replaced: CancellationToken,
}

pub struct WebRuntime {
    pub workspace: WorkspaceState,
    #[cfg(feature = "remote-desktop")]
    pub(crate) font_bold_weights: StdMutex<HashMap<String, u16>>,
    events_tx: broadcast::Sender<RuntimeEvent>,
    clients: StdMutex<HashMap<String, ConnectedWebClient>>,
    pending_downloads: Mutex<HashMap<String, StagedDownload>>,
    pub data_dir: PathBuf,
    pub config_dir: PathBuf,
    pub home_dir: PathBuf,
}

impl WebRuntime {
    pub fn new(data_dir: PathBuf, config_dir: PathBuf, home_dir: PathBuf) -> Arc<Self> {
        let (events_tx, _) = broadcast::channel(EVENT_BROADCAST_CAPACITY);
        Arc::new(Self {
            workspace: WorkspaceState::default(),
            #[cfg(feature = "remote-desktop")]
            font_bold_weights: StdMutex::default(),
            events_tx,
            clients: StdMutex::new(HashMap::new()),
            pending_downloads: Mutex::new(HashMap::new()),
            data_dir,
            config_dir,
            home_dir,
        })
    }

    pub fn emit_event(&self, target_window: Option<String>, event: &str, payload: Value) {
        let _ = self.events_tx.send(RuntimeEvent {
            target_window,
            event: event.to_string(),
            payload,
        });
    }

    pub fn subscribe_events(&self) -> broadcast::Receiver<RuntimeEvent> {
        self.events_tx.subscribe()
    }

    pub fn register_client(
        &self,
        client_id: String,
        window_label: String,
        direct_tx: mpsc::Sender<WebServerMessage>,
    ) -> (uuid::Uuid, CancellationToken) {
        let generation = uuid::Uuid::new_v4();
        let replaced = CancellationToken::new();
        if let Ok(mut clients) = self.clients.lock() {
            if let Some(previous) = clients.insert(
                client_id,
                ConnectedWebClient {
                    window_label,
                    direct_tx,
                    generation,
                    replaced: replaced.clone(),
                },
            ) {
                previous.replaced.cancel();
            }
        }
        (generation, replaced)
    }

    pub fn unregister_client(
        &self,
        client_id: &str,
        generation: uuid::Uuid,
        channel_id: Option<u32>,
    ) {
        if let Ok(mut clients) = self.clients.lock() {
            if clients
                .get(client_id)
                .is_some_and(|client| client.generation == generation)
            {
                clients.remove(client_id);
            }
        }
        if let Some(channel_id) = channel_id {
            if let Ok(mut channels) = self.workspace.terminal_output_channels.lock() {
                if let Some(subscription) = channels.remove(&channel_id) {
                    subscription.close();
                }
            }
        }
    }

    pub fn has_connected_window(&self, label: &str) -> bool {
        self.clients
            .lock()
            .ok()
            .is_some_and(|clients| clients.values().any(|client| client.window_label == label))
    }

    pub fn send_direct(&self, client_id: &str, message: WebServerMessage) -> Result<(), String> {
        let sender = self
            .clients
            .lock()
            .map_err(|_| "Web client registry lock poisoned".to_string())?
            .get(client_id)
            .map(|client| client.direct_tx.clone())
            .ok_or_else(|| "Web client session is not connected".to_string())?;
        sender
            .try_send(message)
            .map_err(|error| format!("Web client stream closed or saturated: {error}"))
    }

    pub fn send_channel_event(
        &self,
        client_id: &str,
        channel_id: u32,
        payload: Value,
    ) -> Result<(), String> {
        self.send_direct(
            client_id,
            WebServerMessage::ChannelEvent {
                channel_id,
                payload,
            },
        )
    }

    pub async fn register_download(
        self: &Arc<Self>,
        file_path: PathBuf,
        cleanup_dir: Option<PathBuf>,
        file_name: String,
        content_type: String,
    ) -> String {
        let token = uuid::Uuid::new_v4().to_string();
        self.pending_downloads.lock().await.insert(
            token.clone(),
            StagedDownload {
                file_path,
                cleanup_dir,
                file_name,
                content_type,
                expires_at: Instant::now() + DOWNLOAD_TOKEN_TTL,
            },
        );
        let runtime = Arc::downgrade(self);
        let expiring_token = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(DOWNLOAD_TOKEN_TTL).await;
            if let Some(runtime) = runtime.upgrade() {
                if let Some(entry) = runtime
                    .pending_downloads
                    .lock()
                    .await
                    .remove(&expiring_token)
                {
                    cleanup_download(entry);
                }
            }
        });
        token
    }

    pub async fn take_download(&self, token: &str) -> Option<StagedDownload> {
        let entry = self.pending_downloads.lock().await.remove(token)?;
        if entry.expires_at <= Instant::now() {
            cleanup_download(entry);
            return None;
        }
        Some(entry)
    }
}

fn cleanup_download(entry: StagedDownload) {
    tokio::task::spawn_blocking(move || {
        remove_staged_path(entry.cleanup_dir.unwrap_or(entry.file_path));
    });
}

pub fn remove_staged_path(path: PathBuf) {
    if path.is_dir() {
        let _ = std::fs::remove_dir_all(path);
    } else if path.exists() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::TerminalOutputDelivery;
    use serde_json::json;

    #[test]
    fn server_messages_keep_the_websocket_wire_format() {
        let message = WebServerMessage::TerminalData {
            channel_id: 5,
            payload: TerminalOutputDelivery {
                tab_id: "tab".into(),
                chunk: "终端\r\n\"".into(),
                delivery_id: 42,
                skipped_bytes_before: 7,
            },
        };
        assert_eq!(
            serde_json::to_value(message).unwrap(),
            json!({
                "type": "terminal_data", "channelId": 5,
                "payload": {"tabId": "tab", "chunk": "终端\r\n\"", "deliveryId": 42, "skippedBytesBefore": 7}
            })
        );
        let channel = WebServerMessage::ChannelEvent {
            channel_id: 2,
            payload: json!([1]),
        };
        assert_eq!(
            serde_json::to_value(channel).unwrap(),
            json!({
                "type": "channel", "channelId": 2, "payload": [1]
            })
        );
        let event = WebServerMessage::Event {
            event: "ready".into(),
            payload: Value::Null,
        };
        assert_eq!(
            serde_json::to_value(event).unwrap(),
            json!({
                "type": "event", "event": "ready", "payload": null
            })
        );
        assert_eq!(
            serde_json::to_value(WebServerMessage::Pong).unwrap(),
            json!({"type": "pong"})
        );
    }
}
