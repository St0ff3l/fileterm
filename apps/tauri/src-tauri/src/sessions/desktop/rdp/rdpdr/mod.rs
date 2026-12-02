use std::{
    collections::{HashMap, VecDeque},
    path::PathBuf,
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};

use ironrdp_core::impl_as_any;
use ironrdp_pdu::{gcc::ChannelName, pdu_other_err, PduResult};
use ironrdp_session::ActiveStage;
use ironrdp_svc::{SvcClientProcessor, SvcMessage, SvcProcessor};

use crate::services::rdp_shared_folders::{assign_short_names, RdpSharedFolder};
use serde::Serialize;

#[cfg(test)]
mod filesystem_tests;
mod fs;
use fs::FsTable;

const RDPDR_CTYP_CORE: u16 = 0x4472;
const PAKID_CORE_SERVER_ANNOUNCE: u16 = 0x496E;
const PAKID_CORE_CLIENTID_CONFIRM: u16 = 0x4343;
const PAKID_CORE_CLIENT_NAME_REQ: u16 = 0x434E;
const PAKID_CORE_DEVICELIST_ANNOUNCE: u16 = 0x4441;
const PAKID_CORE_DEVICE_REPLY: u16 = 0x6472;
const PAKID_CORE_DEVICE_IOREQUEST: u16 = 0x4952;
const PAKID_CORE_DEVICE_IOCOMPLETION: u16 = 0x4943;
const PAKID_CORE_SERVER_CAPABILITY: u16 = 0x5350;
const PAKID_CORE_CLIENT_CAPABILITY: u16 = 0x4350;
const PAKID_CORE_DEVICELIST_REMOVE: u16 = 0x444D;
const PAKID_CORE_USER_LOGGEDON: u16 = 0x554C;

const RDPDR_DTYP_FILESYSTEM: u32 = 0x0000_0008;
const CAP_GENERAL_TYPE: u16 = 0x0001;
const CAP_DRIVE_TYPE: u16 = 0x0004;
const RDPDR_DEVICE_REMOVE_PDUS: u32 = 0x0001;
const RDPDR_USER_LOGGEDON_PDU: u32 = 0x0004;

#[derive(Debug, Clone)]
struct DriveEntry {
    device_id: u32,
    folder: RdpSharedFolder,
    root: PathBuf,
    announced_at: Option<Instant>,
    result: Option<u32>,
}

#[derive(Debug, Default)]
struct RdpdrState {
    next_device_id: u32,
    started_at: Option<Instant>,
    unavailable: Vec<String>,
    drives: Vec<DriveEntry>,
    announced_once: bool,
    ready_for_devices: bool,
    pending_add: Vec<DriveEntry>,
    pending_remove: Vec<u32>,
    fs: FsTable,
}

#[derive(Debug, Clone)]
pub(crate) struct RdpdrHandle {
    state: Arc<Mutex<RdpdrState>>,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct RdpShareStatus {
    pub folder_id: String,
    pub state: &'static str,
    pub code: Option<u32>,
}

impl RdpdrHandle {
    pub(crate) fn statuses(&self) -> Vec<RdpShareStatus> {
        let Ok(state) = self.state.lock() else {
            return Vec::new();
        };
        state
            .drives
            .iter()
            .map(|drive| {
                let since = drive.announced_at.or(state.started_at);
                let status = match drive.result {
                    Some(0) => "accepted",
                    Some(_) => "rejected",
                    None if since.is_some_and(|at| at.elapsed() >= Duration::from_secs(10)) => {
                        "unconfirmed"
                    }
                    None => "pending",
                };
                RdpShareStatus {
                    folder_id: drive.folder.id.clone(),
                    state: status,
                    code: drive.result.filter(|&code| code != 0),
                }
            })
            .chain(state.unavailable.iter().map(|id| RdpShareStatus {
                folder_id: id.clone(),
                state: "unavailable",
                code: None,
            }))
            .collect()
    }

    pub(super) fn connected(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.started_at = Some(Instant::now());
        }
    }

    pub(in crate::sessions::desktop::rdp) fn update_folders(
        &self,
        mut folders: Vec<RdpSharedFolder>,
    ) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        assign_short_names(&mut folders);
        state.unavailable.clear();
        let desired_by_id: HashMap<&str, &RdpSharedFolder> = folders
            .iter()
            .map(|item| (item.id.as_str(), item))
            .collect();

        let mut removed_ids = Vec::new();
        state.drives.retain(|entry| {
            let keep = desired_by_id
                .get(entry.folder.id.as_str())
                .is_some_and(|folder| {
                    folder.path == entry.folder.path && folder.short_name == entry.folder.short_name
                });
            if !keep {
                removed_ids.push(entry.device_id);
            }
            keep
        });
        for device_id in &removed_ids {
            state.fs.remove_device_handles(*device_id);
        }
        for id in removed_ids {
            if let Some(index) = state
                .pending_add
                .iter()
                .position(|entry| entry.device_id == id)
            {
                state.pending_add.remove(index);
            } else if state.ready_for_devices {
                state.pending_remove.push(id);
            }
        }

        for folder in folders {
            if let Some(entry) = state
                .drives
                .iter_mut()
                .find(|entry| entry.folder.id == folder.id)
            {
                if entry.folder.read_only != folder.read_only {
                    entry.folder.read_only = folder.read_only;
                    let id = entry.device_id;
                    state.fs.remove_device_handles(id);
                }
                continue;
            }
            let root = PathBuf::from(&folder.path);
            if !root.is_dir() || !std::fs::canonicalize(&root).is_ok_and(|target| target == root) {
                state.unavailable.push(folder.id);
                continue;
            }
            state.next_device_id = state.next_device_id.wrapping_add(1).max(1);
            let entry = DriveEntry {
                device_id: state.next_device_id,
                folder,
                root,
                announced_at: None,
                result: None,
            };
            if state.ready_for_devices && state.announced_once {
                state.pending_add.push(entry.clone());
            }
            state.drives.push(entry);
        }
    }

    pub(in crate::sessions::desktop::rdp) fn take_messages(
        &self,
        stage: &mut ActiveStage,
    ) -> Result<Vec<Vec<u8>>, String> {
        let Some(_channel) = stage.get_svc_processor::<RdpdrClient>() else {
            return Ok(Vec::new());
        };
        let mut messages = Vec::new();
        {
            let Ok(mut state) = self.state.lock() else {
                return Ok(Vec::new());
            };
            if !state.ready_for_devices {
                return Ok(Vec::new());
            }
            if !state.pending_remove.is_empty() {
                let ids: Vec<u32> = state.pending_remove.drain(..).collect();
                messages.push(SvcMessage::from(encode_devicelist_remove(&ids)));
            }
            if !state.pending_add.is_empty() {
                let added: Vec<DriveEntry> = state.pending_add.drain(..).collect();
                let now = Instant::now();
                for drive in &mut state.drives {
                    if added.iter().any(|entry| entry.device_id == drive.device_id) {
                        drive.announced_at = Some(now);
                    }
                }
                messages.push(SvcMessage::from(encode_devicelist_announce(&added)));
            }
        }
        if messages.is_empty() {
            return Ok(Vec::new());
        }
        let msgs: ironrdp_svc::SvcProcessorMessages<RdpdrClient> = messages.into();
        let frame = stage
            .process_svc_processor_messages(msgs)
            .map_err(|e| e.to_string())?;
        Ok(vec![frame])
    }
}

#[derive(Debug)]
pub(in crate::sessions::desktop::rdp) struct RdpdrClient {
    state: Arc<Mutex<RdpdrState>>,
    deferred: VecDeque<Vec<u8>>,
}

impl RdpdrClient {
    pub(in crate::sessions::desktop::rdp) fn new(
        initial_folders: Vec<RdpSharedFolder>,
    ) -> (Self, RdpdrHandle) {
        let state = Arc::new(Mutex::new(RdpdrState::default()));
        let handle = RdpdrHandle {
            state: state.clone(),
        };
        handle.update_folders(initial_folders);
        (
            Self {
                state,
                deferred: VecDeque::new(),
            },
            handle,
        )
    }

    fn process_core_packet(&mut self, packet_id: u16, body: &[u8]) -> Vec<Vec<u8>> {
        match packet_id {
            PAKID_CORE_SERVER_ANNOUNCE => {
                if body.len() < 8 {
                    return Vec::new();
                }
                if let Ok(mut state) = self.state.lock() {
                    state.ready_for_devices = false;
                    state.announced_once = false;
                    state.pending_add.clear();
                    state.pending_remove.clear();
                    state.fs = FsTable::default();
                    if state.started_at.is_some() {
                        state.started_at = Some(Instant::now());
                    }
                    for drive in &mut state.drives {
                        drive.announced_at = None;
                        drive.result = None;
                    }
                }
                let major = u16::from_le_bytes([body[0], body[1]]);
                let minor = u16::from_le_bytes([body[2], body[3]]);
                let client_id = u32::from_le_bytes([body[4], body[5], body[6], body[7]]);
                vec![
                    encode_client_id_confirm(major, minor.min(13), client_id),
                    encode_client_name_request("FileTerm"),
                ]
            }
            PAKID_CORE_SERVER_CAPABILITY => vec![encode_client_capability()],
            // We advertise RDPDR_USER_LOGGEDON_PDU, so the initial ID confirm is too early.
            PAKID_CORE_CLIENTID_CONFIRM => Vec::new(),
            PAKID_CORE_USER_LOGGEDON => {
                let Ok(mut state) = self.state.lock() else {
                    return Vec::new();
                };
                state.ready_for_devices = true;
                if state.announced_once {
                    return Vec::new();
                }
                state.announced_once = true;
                if state.drives.is_empty() {
                    return Vec::new();
                }
                let now = Instant::now();
                for drive in &mut state.drives {
                    drive.announced_at = Some(now);
                }
                vec![encode_devicelist_announce(&state.drives)]
            }
            PAKID_CORE_DEVICE_REPLY => {
                if let (Some(id), Some(code), Ok(mut state)) =
                    (body.get(..4), body.get(4..8), self.state.lock())
                {
                    let id = u32::from_le_bytes(id.try_into().unwrap());
                    let code = u32::from_le_bytes(code.try_into().unwrap());
                    if let Some(drive) = state
                        .drives
                        .iter_mut()
                        .find(|drive| drive.device_id == id && drive.announced_at.is_some())
                    {
                        drive.result = Some(code);
                        if code != 0 {
                            state.fs.remove_device_handles(id);
                        }
                    }
                }
                Vec::new()
            }
            PAKID_CORE_DEVICE_IOREQUEST => self.handle_io_request(body),
            _ => Vec::new(),
        }
    }

    fn handle_io_request(&self, body: &[u8]) -> Vec<Vec<u8>> {
        if body.len() < 20 {
            return Vec::new();
        }
        let device_id = u32::from_le_bytes(body[0..4].try_into().unwrap());
        let file_id = u32::from_le_bytes(body[4..8].try_into().unwrap());
        let completion_id = u32::from_le_bytes(body[8..12].try_into().unwrap());
        let major = u32::from_le_bytes(body[12..16].try_into().unwrap());
        let minor = u32::from_le_bytes(body[16..20].try_into().unwrap());
        let irp_body = &body[20..];

        let Ok(mut state) = self.state.lock() else {
            return Vec::new();
        };
        let Some((share_name, root, read_only)) = state
            .drives
            .iter()
            .find(|drive| {
                drive.device_id == device_id
                    && drive.announced_at.is_some()
                    && drive.result.is_none_or(|code| code == 0)
            })
            .map(|drive| {
                (
                    drive.folder.name.clone(),
                    drive.root.clone(),
                    drive.folder.read_only,
                )
            })
        else {
            return vec![encode_io_completion(
                device_id,
                completion_id,
                fs::STATUS_INVALID_HANDLE,
                &fs::empty_io_reply(major, minor, irp_body),
            )];
        };
        let (status, mut payload) = state.fs.handle_irp(
            device_id,
            &share_name,
            &root,
            read_only,
            file_id,
            major,
            minor,
            irp_body,
        );
        if payload.is_empty() && status != fs::STATUS_SUCCESS {
            payload = fs::empty_io_reply(major, minor, irp_body);
        }
        vec![encode_io_completion(
            device_id,
            completion_id,
            status,
            &payload,
        )]
    }
}

impl_as_any!(RdpdrClient);

impl SvcProcessor for RdpdrClient {
    fn channel_name(&self) -> ChannelName {
        ChannelName::from_static(b"rdpdr\0\0\0")
    }

    fn process(&mut self, payload: &[u8]) -> PduResult<Vec<SvcMessage>> {
        if payload.len() < 4 {
            return Err(pdu_other_err!("RDPDR PDU shorter than 4 bytes"));
        }
        let component = u16::from_le_bytes([payload[0], payload[1]]);
        let packet_id = u16::from_le_bytes([payload[2], payload[3]]);
        if component != RDPDR_CTYP_CORE {
            return Ok(Vec::new());
        }
        let mut replies = self.process_core_packet(packet_id, &payload[4..]);
        while let Some(extra) = self.deferred.pop_front() {
            replies.push(extra);
        }
        Ok(replies.into_iter().map(SvcMessage::from).collect())
    }
}

impl SvcClientProcessor for RdpdrClient {}

fn header(packet_id: u16, capacity: usize) -> Vec<u8> {
    let mut out = Vec::with_capacity(4 + capacity);
    out.extend_from_slice(&RDPDR_CTYP_CORE.to_le_bytes());
    out.extend_from_slice(&packet_id.to_le_bytes());
    out
}

fn encode_client_id_confirm(major: u16, minor: u16, client_id: u32) -> Vec<u8> {
    let mut out = header(PAKID_CORE_CLIENTID_CONFIRM, 8);
    out.extend_from_slice(&major.to_le_bytes());
    out.extend_from_slice(&minor.to_le_bytes());
    out.extend_from_slice(&client_id.to_le_bytes());
    out
}

fn encode_client_name_request(name: &str) -> Vec<u8> {
    let mut utf16 = fs::encode_utf16le(name);
    utf16.extend_from_slice(&[0, 0]);
    let mut out = header(PAKID_CORE_CLIENT_NAME_REQ, 12 + utf16.len());
    out.extend_from_slice(&1_u32.to_le_bytes()); // UnicodeFlag
    out.extend_from_slice(&0_u32.to_le_bytes()); // CodePage
    out.extend_from_slice(&(utf16.len() as u32).to_le_bytes());
    out.extend_from_slice(&utf16);
    out
}

fn encode_client_capability() -> Vec<u8> {
    let mut out = header(PAKID_CORE_CLIENT_CAPABILITY, 56);
    out.extend_from_slice(&2_u16.to_le_bytes()); // numCapabilities
    out.extend_from_slice(&0_u16.to_le_bytes()); // padding

    // CAP_GENERAL_TYPE (44 bytes total)
    out.extend_from_slice(&CAP_GENERAL_TYPE.to_le_bytes());
    out.extend_from_slice(&44_u16.to_le_bytes());
    out.extend_from_slice(&2_u32.to_le_bytes()); // version 2
    out.extend_from_slice(&2_u32.to_le_bytes()); // osType
    out.extend_from_slice(&0_u32.to_le_bytes()); // osVersion
    out.extend_from_slice(&1_u16.to_le_bytes()); // protocolMajor
    out.extend_from_slice(&13_u16.to_le_bytes()); // protocolMinor
    out.extend_from_slice(&0xFFFF_u32.to_le_bytes()); // ioCode1
    out.extend_from_slice(&0_u32.to_le_bytes()); // ioCode2
    out.extend_from_slice(&(RDPDR_DEVICE_REMOVE_PDUS | RDPDR_USER_LOGGEDON_PDU).to_le_bytes());
    out.extend_from_slice(&0_u32.to_le_bytes()); // extraFlags1
    out.extend_from_slice(&0_u32.to_le_bytes()); // extraFlags2
    out.extend_from_slice(&0_u32.to_le_bytes()); // specialTypeDeviceCap

    // CAP_DRIVE_TYPE (8 bytes total)
    out.extend_from_slice(&CAP_DRIVE_TYPE.to_le_bytes());
    out.extend_from_slice(&8_u16.to_le_bytes());
    out.extend_from_slice(&2_u32.to_le_bytes()); // version 2
    out
}

fn encode_dos_name(name: &str) -> [u8; 8] {
    let mut out = [0_u8; 8];
    out[..name.len()].copy_from_slice(name.as_bytes());
    out
}

fn encode_devicelist_announce(drives: &[DriveEntry]) -> Vec<u8> {
    let mut out = header(PAKID_CORE_DEVICELIST_ANNOUNCE, 4 + drives.len() * 48);
    out.extend_from_slice(&(drives.len() as u32).to_le_bytes());
    for drive in drives {
        let mut device_data = fs::encode_utf16le(&drive.folder.name);
        device_data.extend_from_slice(&[0, 0]);
        out.extend_from_slice(&RDPDR_DTYP_FILESYSTEM.to_le_bytes());
        out.extend_from_slice(&drive.device_id.to_le_bytes());
        out.extend_from_slice(&encode_dos_name(&drive.folder.short_name));
        out.extend_from_slice(&(device_data.len() as u32).to_le_bytes());
        out.extend_from_slice(&device_data);
    }
    out
}

fn encode_devicelist_remove(ids: &[u32]) -> Vec<u8> {
    let mut out = header(PAKID_CORE_DEVICELIST_REMOVE, 4 + ids.len() * 4);
    out.extend_from_slice(&(ids.len() as u32).to_le_bytes());
    for id in ids {
        out.extend_from_slice(&id.to_le_bytes());
    }
    out
}

fn encode_io_completion(
    device_id: u32,
    completion_id: u32,
    io_status: u32,
    output: &[u8],
) -> Vec<u8> {
    let mut out = header(PAKID_CORE_DEVICE_IOCOMPLETION, 12 + output.len());
    out.extend_from_slice(&device_id.to_le_bytes());
    out.extend_from_slice(&completion_id.to_le_bytes());
    out.extend_from_slice(&io_status.to_le_bytes());
    out.extend_from_slice(output);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_path_traversal_outside_shared_folder_jail() {
        let root =
            std::env::temp_dir().join(format!("fileterm-rdpdr-jail-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(root.join("sub")).unwrap();
        let root = std::fs::canonicalize(root).unwrap();
        assert!(fs::resolve_jailed_path(&root, "\\..\\etc\\passwd").is_err());
        assert!(fs::resolve_jailed_path(&root, "sub\\..\\..\\secret").is_err());
        assert!(fs::resolve_jailed_path(&root, "C:\\Windows").is_err());
        assert!(fs::resolve_jailed_path(&root, "\\sub\\ok.txt").is_ok());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn handshake_and_file_crud_over_rdpdr_irps() {
        let root = std::env::temp_dir().join(format!("fileterm-rdpdr-io-{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&root).unwrap();
        let second_root = root.join("Notes");
        std::fs::create_dir_all(&second_root).unwrap();
        let (mut client, handle) = RdpdrClient::new(vec![
            RdpSharedFolder {
                id: "f1".into(),
                name: "Work".into(),
                path: std::fs::canonicalize(&root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                read_only: false,
                short_name: String::new(),
            },
            RdpSharedFolder {
                id: "f2".into(),
                name: "Notes".into(),
                path: std::fs::canonicalize(&second_root)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned(),
                read_only: false,
                short_name: String::new(),
            },
        ]);

        let mut announce = header(PAKID_CORE_SERVER_ANNOUNCE, 8);
        announce.extend_from_slice(&1_u16.to_le_bytes());
        announce.extend_from_slice(&13_u16.to_le_bytes());
        announce.extend_from_slice(&42_u32.to_le_bytes());
        assert_eq!(client.process(&announce).unwrap().len(), 2);

        let capability = header(PAKID_CORE_SERVER_CAPABILITY, 0);
        let capability_pdu = client.process(&capability).unwrap()[0]
            .encode_unframed_pdu()
            .unwrap();
        assert_eq!(&capability_pdu[36..40], &[0x05, 0, 0, 0]);

        let confirm = header(PAKID_CORE_CLIENTID_CONFIRM, 0);
        assert!(client.process(&confirm).unwrap().is_empty());
        assert!(!client.state.lock().unwrap().announced_once);

        let logged_on = header(PAKID_CORE_USER_LOGGEDON, 0);
        let device_announce = client.process(&logged_on).unwrap();
        assert_eq!(device_announce.len(), 1);
        let announce_pdu = device_announce[0].encode_unframed_pdu().unwrap();
        assert_eq!(
            u16::from_le_bytes(announce_pdu[2..4].try_into().unwrap()),
            PAKID_CORE_DEVICELIST_ANNOUNCE
        );
        assert_eq!(
            u32::from_le_bytes(announce_pdu[4..8].try_into().unwrap()),
            2
        );
        let first_data_len = u32::from_le_bytes(announce_pdu[24..28].try_into().unwrap()) as usize;
        let second_id_offset = 32 + first_data_len;
        assert_eq!(handle.statuses()[0].state, "pending");
        let device_reply = |device_id: u32, status: u32| {
            let mut reply = header(PAKID_CORE_DEVICE_REPLY, 8);
            reply.extend_from_slice(&device_id.to_le_bytes());
            reply.extend_from_slice(&status.to_le_bytes());
            reply
        };
        let first_id = u32::from_le_bytes(announce_pdu[12..16].try_into().unwrap());
        let second_id = u32::from_le_bytes(
            announce_pdu[second_id_offset..second_id_offset + 4]
                .try_into()
                .unwrap(),
        );
        client.process(&device_reply(first_id, 0)).unwrap();
        client
            .process(&device_reply(second_id, fs::STATUS_ACCESS_DENIED))
            .unwrap();
        assert_eq!(handle.statuses()[0].state, "accepted");
        assert_eq!(handle.statuses()[1].state, "rejected");
        assert_eq!(handle.statuses()[1].code, Some(fs::STATUS_ACCESS_DENIED));
        assert_ne!(
            &announce_pdu[12..16],
            &announce_pdu[second_id_offset..second_id_offset + 4]
        );

        // Create file \note.txt (FILE_CREATE = 2)
        let utf16_name = {
            let mut v = fs::encode_utf16le("\\note.txt");
            v.extend_from_slice(&[0, 0]);
            v
        };
        let mut create_body = Vec::new();
        create_body.extend_from_slice(&0x4000_0000_u32.to_le_bytes()); // GENERIC_WRITE
        create_body.extend_from_slice(&0_u64.to_le_bytes());
        create_body.extend_from_slice(&0_u32.to_le_bytes());
        create_body.extend_from_slice(&0_u32.to_le_bytes());
        create_body.extend_from_slice(&2_u32.to_le_bytes()); // FILE_CREATE
        create_body.extend_from_slice(&0x0000_0040_u32.to_le_bytes()); // NON_DIRECTORY
        create_body.extend_from_slice(&(utf16_name.len() as u32).to_le_bytes());
        create_body.extend_from_slice(&utf16_name);

        let device_id = client.state.lock().unwrap().drives[0].device_id;
        let mut irp = header(PAKID_CORE_DEVICE_IOREQUEST, 20 + create_body.len());
        irp.extend_from_slice(&device_id.to_le_bytes());
        irp.extend_from_slice(&0_u32.to_le_bytes());
        irp.extend_from_slice(&1_u32.to_le_bytes());
        irp.extend_from_slice(&0_u32.to_le_bytes()); // IRP_MJ_CREATE
        irp.extend_from_slice(&0_u32.to_le_bytes());
        irp.extend_from_slice(&create_body);
        let resp = client.process(&irp).unwrap()[0]
            .encode_unframed_pdu()
            .unwrap();
        assert_eq!(
            u32::from_le_bytes(resp[12..16].try_into().unwrap()),
            fs::STATUS_SUCCESS
        );
        let file_id = u32::from_le_bytes(resp[16..20].try_into().unwrap());

        // Write "hello"
        let mut write_irp = header(PAKID_CORE_DEVICE_IOREQUEST, 57);
        write_irp.extend_from_slice(&device_id.to_le_bytes());
        write_irp.extend_from_slice(&file_id.to_le_bytes());
        write_irp.extend_from_slice(&2_u32.to_le_bytes());
        write_irp.extend_from_slice(&4_u32.to_le_bytes()); // IRP_MJ_WRITE
        write_irp.extend_from_slice(&0_u32.to_le_bytes()); // minor
        write_irp.extend_from_slice(&5_u32.to_le_bytes()); // length
        write_irp.extend_from_slice(&0_u64.to_le_bytes()); // offset
        write_irp.extend_from_slice(&[0_u8; 20]); // padding
        write_irp.extend_from_slice(b"hello");
        let wresp = client.process(&write_irp).unwrap()[0]
            .encode_unframed_pdu()
            .unwrap();
        assert_eq!(
            u32::from_le_bytes(wresp[12..16].try_into().unwrap()),
            fs::STATUS_SUCCESS
        );

        // Close & verify file contents on disk
        let mut close_irp = header(PAKID_CORE_DEVICE_IOREQUEST, 20);
        close_irp.extend_from_slice(&device_id.to_le_bytes());
        close_irp.extend_from_slice(&file_id.to_le_bytes());
        close_irp.extend_from_slice(&3_u32.to_le_bytes());
        close_irp.extend_from_slice(&2_u32.to_le_bytes()); // IRP_MJ_CLOSE
        close_irp.extend_from_slice(&0_u32.to_le_bytes());
        assert_eq!(client.process(&close_irp).unwrap().len(), 1);
        assert_eq!(std::fs::read(root.join("note.txt")).unwrap(), b"hello");

        // Changing the live share to read only applies to subsequent remote requests.
        let mut folders: Vec<_> = client
            .state
            .lock()
            .unwrap()
            .drives
            .iter()
            .map(|drive| drive.folder.clone())
            .collect();
        folders[0].read_only = true;
        handle.update_folders(folders);
        let denied = client.process(&irp).unwrap()[0]
            .encode_unframed_pdu()
            .unwrap();
        assert_eq!(&denied[12..16], &0xC000_00A2_u32.to_le_bytes());
        let mut read_open = irp.clone();
        read_open[24..28].copy_from_slice(&0x8000_0000_u32.to_le_bytes());
        read_open[44..48].copy_from_slice(&1_u32.to_le_bytes());
        let opened = client.process(&read_open).unwrap()[0]
            .encode_unframed_pdu()
            .unwrap();
        assert_eq!(&opened[12..16], &[0; 4]);
        let mut blocked_write = write_irp.clone();
        blocked_write[8..12].copy_from_slice(&opened[16..20]);
        let denied = client.process(&blocked_write).unwrap()[0]
            .encode_unframed_pdu()
            .unwrap();
        assert_eq!(&denied[12..16], &0xC000_00A2_u32.to_le_bytes());
        assert_eq!(std::fs::read(root.join("note.txt")).unwrap(), b"hello");

        // Removing one drive leaves the other registered.
        let second = client.state.lock().unwrap().drives[1].clone();
        handle.update_folders(vec![second.folder]);
        let state = client.state.lock().unwrap();
        assert_eq!(state.pending_remove, vec![device_id]);
        assert_eq!(state.drives[0].device_id, second.device_id);
        drop(state);

        let _ = std::fs::remove_dir_all(&root);
    }
}
