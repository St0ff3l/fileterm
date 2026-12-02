use std::{
    net::SocketAddr,
    sync::{
        atomic::{AtomicU16, AtomicU8, Ordering},
        Arc,
    },
    time::Duration,
};

use ironrdp_connector::{
    ClientConnector, Config, ConnectorError, ConnectorErrorKind, Credentials, DesktopSize,
};
use ironrdp_displaycontrol::{client::DisplayControlClient, pdu::DeviceScaleFactor};
use ironrdp_dvc::DrdynvcClient;
use ironrdp_egfx::{
    client::{BitmapUpdate, GraphicsPipelineClient, GraphicsPipelineHandler},
    pdu::{CapabilitySet, Codec1Type, WireToSurface2Pdu},
};
use ironrdp_pdu::{
    gcc::{ConnectionType, KeyboardType},
    rdp::capability_sets::MajorPlatformType,
};
use ironrdp_tokio::TokioFramed;
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::{sync::Notify, time::timeout};
use tokio_native_tls::TlsStream;
use x509_cert::{der::Decode, Certificate};

use super::{
    audio::{AudioPlaybackDvcClient, RdpsndSvcClient, SharedAudioQueue},
    egfx_passthrough::EgfxPassthroughClient,
    h264::{self, HW_UNKNOWN},
    monitors,
    rdpdr::{RdpdrClient, RdpdrHandle},
};
use crate::{
    runtime::AppHandle,
    services::rdp_shared_folders::RdpSharedFolder,
    sessions::{
        desktop::{field, valid_rdp_scale, DesktopStream, SharedGpuQueue},
        reconnect::port_from_profile,
    },
};

pub(super) type Wire = TokioFramed<TlsStream<DesktopStream>>;

pub(super) const CODEC_UNCOMPRESSED: u8 = 1;
pub(super) const CODEC_REMOTEFX: u8 = 2;
pub(super) const CODEC_CLEARCODEC: u8 = 3;
pub(super) const CODEC_PLANAR: u8 = 4;
pub(super) const CODEC_AVC420: u8 = 5;
const CODEC_ALPHA: u8 = 6;
pub(super) const CODEC_AVC444: u8 = 7;
pub(super) const CODEC_AVC444V2: u8 = 8;
pub(super) const CODEC_PROGRESSIVE: u8 = 9;

pub(super) const fn codec_bit(code: u8) -> u16 {
    if code == 0 || code >= 16 {
        0
    } else {
        1_u16 << code
    }
}

fn encode_codec(codec: Codec1Type) -> u8 {
    match codec {
        Codec1Type::Uncompressed => CODEC_UNCOMPRESSED,
        Codec1Type::RemoteFx => CODEC_REMOTEFX,
        Codec1Type::ClearCodec => CODEC_CLEARCODEC,
        Codec1Type::Planar => CODEC_PLANAR,
        Codec1Type::Avc420 => CODEC_AVC420,
        Codec1Type::Alpha => CODEC_ALPHA,
        Codec1Type::Avc444 => CODEC_AVC444,
        Codec1Type::Avc444v2 => CODEC_AVC444V2,
    }
}

pub(super) fn codec_label(code: u8) -> Option<&'static str> {
    match code {
        CODEC_UNCOMPRESSED => Some("Uncompressed"),
        CODEC_REMOTEFX => Some("RemoteFX"),
        CODEC_CLEARCODEC => Some("ClearCodec"),
        CODEC_PLANAR => Some("Planar"),
        CODEC_AVC420 => Some("AVC420"),
        CODEC_ALPHA => Some("Alpha"),
        CODEC_AVC444 => Some("AVC444"),
        CODEC_AVC444V2 => Some("AVC444v2"),
        CODEC_PROGRESSIVE => Some("RFX Progressive"),
        _ => None,
    }
}

struct GraphicsHandler {
    seen_codecs: Arc<AtomicU16>,
    prefer_smooth_avc: bool,
}

impl GraphicsPipelineHandler for GraphicsHandler {
    fn capabilities(&self) -> Vec<CapabilitySet> {
        super::egfx_passthrough::egfx_capability_sets(self.prefer_smooth_avc)
    }

    fn on_bitmap_updated(&mut self, update: &BitmapUpdate) {
        self.seen_codecs
            .fetch_or(codec_bit(encode_codec(update.codec_id)), Ordering::Relaxed);
    }

    fn on_wire_to_surface2(&mut self, _pdu: &WireToSurface2Pdu) {
        self.seen_codecs
            .fetch_or(codec_bit(CODEC_PROGRESSIVE), Ordering::Relaxed);
    }
}

pub(super) struct NegotiatedRdp {
    pub framed: Wire,
    pub connector: ClientConnector,
    pub upgraded: ironrdp_tokio::Upgraded,
    pub key: Vec<u8>,
    pub seen_codecs: Arc<AtomicU16>,
    pub hw_accelerated: Arc<AtomicU8>,
    pub rdpdr: RdpdrHandle,
}

struct WireOpen {
    framed: Wire,
    connector: ClientConnector,
    upgraded: ironrdp_tokio::Upgraded,
    key: Vec<u8>,
    fingerprint: String,
    seen_codecs: Arc<AtomicU16>,
    hw_accelerated: Arc<AtomicU8>,
    rdpdr: RdpdrHandle,
}

impl WireOpen {
    fn into_negotiated(self) -> NegotiatedRdp {
        NegotiatedRdp {
            framed: self.framed,
            connector: self.connector,
            upgraded: self.upgraded,
            key: self.key,
            seen_codecs: self.seen_codecs,
            hw_accelerated: self.hw_accelerated,
            rdpdr: self.rdpdr,
        }
    }
}

pub(super) fn desktop_scale(profile: &Value) -> Option<u32> {
    profile["rdpDesktopScale"]
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
        .filter(|&value| value != 0 && valid_rdp_scale(value))
}

fn config(profile: &Value) -> Config {
    let tls_only = profile.get("rdpTlsOnly").and_then(Value::as_bool) == Some(true);
    let username = field(profile, "username").trim();
    let explicit_domain = field(profile, "rdpDomain").trim();
    let (domain, username) = username
        .split_once('\\')
        .unwrap_or((explicit_domain, username));
    let (width, height) =
        crate::sessions::desktop::parse_resolution(field(profile, "desktopResolution"))
            .unwrap_or((1280, 800));
    let scale = desktop_scale(profile);
    Config {
        desktop_size: DesktopSize { width, height },
        monitor_layout: monitors::initial_gcc_monitor_layout(profile, width, height),
        desktop_scale_factor: scale.unwrap_or(0),
        desktop_physical_size: None,
        desktop_orientation: None,
        device_scale_factor: scale
            .map(|value| DeviceScaleFactor::from_desktop_scale_factor(value).value()),
        monitor_extended_layout: None,
        relative_mouse_input: false,
        enable_tls: tls_only,
        enable_credssp: !tls_only,
        enable_standard_rdp_security: false,
        credentials: Credentials::UsernamePassword {
            username: username.to_owned(),
            password: field(profile, "password").to_owned(),
        },
        domain: (!domain.is_empty() && !username.contains('@')).then(|| domain.to_owned()),
        client_build: 0,
        client_name: "FileTerm".into(),
        keyboard_type: KeyboardType::IBM_ENHANCED,
        keyboard_subtype: 0,
        keyboard_functional_keys_count: 12,
        keyboard_layout: 0,
        connection_type: ConnectionType::Lan,
        ime_file_name: String::new(),
        bitmap: None,
        dig_product_id: String::new(),
        client_dir: String::new(),
        alternate_shell: String::new(),
        work_dir: String::new(),
        remote_application_mode: false,
        rail_support_level: ironrdp_pdu::rdp::capability_sets::RailSupportLevel::empty(),
        platform: if cfg!(target_os = "macos") {
            MajorPlatformType::MACINTOSH
        } else if cfg!(windows) {
            MajorPlatformType::WINDOWS
        } else {
            MajorPlatformType::UNIX
        },
        hardware_id: None,
        request_data: None,
        autologon: tls_only && !username.is_empty() && !field(profile, "password").is_empty(),
        enable_audio_playback: true,
        enable_audio_capture: false,
        performance_flags: Default::default(),
        license_cache: None,
        timezone_info: Default::default(),
        compression_type: None,
        enable_server_pointer: false,
        pointer_software_rendering: false,
        multitransport_flags: None,
        support_dyn_vc_gfx_protocol: true,
    }
}

fn client_connector(
    profile: &Value,
    gpu_pipeline: Option<(SharedGpuQueue, Arc<Notify>)>,
    audio_pipeline: Option<(SharedAudioQueue, Arc<Notify>)>,
    shared_folders: Vec<RdpSharedFolder>,
) -> (ClientConnector, Arc<AtomicU16>, Arc<AtomicU8>, RdpdrHandle) {
    let seen_codecs = Arc::new(AtomicU16::new(0));
    let hw_accelerated = Arc::new(AtomicU8::new(HW_UNKNOWN));
    // The connector only uses this address for client metadata, not for dialing.
    let client_address = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut drdynvc = DrdynvcClient::new()
        .with_dynamic_channel(DisplayControlClient::new(|_| Ok(Vec::new())));
    if let Some((audio_queue, audio_ready)) = audio_pipeline.as_ref() {
        drdynvc = drdynvc.with_dynamic_channel(AudioPlaybackDvcClient::new(
            audio_queue.clone(),
            audio_ready.clone(),
        ));
    }
    let prefer_smooth_avc = field(profile, "rdpGraphicsMode") == "smooth";
    drdynvc = match gpu_pipeline {
        Some((gpu_queue, frame_ready)) => drdynvc.with_dynamic_channel(
            EgfxPassthroughClient::new(gpu_queue, frame_ready, seen_codecs.clone(), prefer_smooth_avc),
        ),
        None => {
            let handler = GraphicsHandler {
                seen_codecs: seen_codecs.clone(),
                prefer_smooth_avc,
            };
            drdynvc.with_dynamic_channel(GraphicsPipelineClient::new(
                Box::new(handler),
                h264::create_decoder(hw_accelerated.clone()),
            ))
        }
    };
    let (rdpdr_client, rdpdr_handle) = RdpdrClient::new(shared_folders);
    let mut connector = ClientConnector::new(config(profile), client_address)
        .with_static_channel(drdynvc)
        .with_static_channel(rdpdr_client);
    if let Some((audio_queue, audio_ready)) = audio_pipeline {
        connector =
            connector.with_static_channel(RdpsndSvcClient::new(audio_queue, audio_ready));
    }
    (connector, seen_codecs, hw_accelerated, rdpdr_handle)
}

async fn open_wire(
    profile: &Value,
    stream: DesktopStream,
    allow_unverified_tls: bool,
    clipboard: Option<crate::sessions::desktop::clipboard::Clipboard>,
    gpu_pipeline: Option<(SharedGpuQueue, Arc<Notify>)>,
    audio_pipeline: Option<(SharedAudioQueue, Arc<Notify>)>,
    shared_folders: Vec<RdpSharedFolder>,
) -> Result<WireOpen, String> {
    let host = field(profile, "host").trim();
    let (mut connector, seen_codecs, hw_accelerated, rdpdr) =
        client_connector(profile, gpu_pipeline, audio_pipeline, shared_folders);
    if let Some(clipboard) = clipboard {
        connector =
            connector.with_static_channel(ironrdp_cliprdr::CliprdrClient::new(Box::new(clipboard)));
    }
    let mut framed = TokioFramed::new(stream);
    let upgrade = ironrdp_tokio::connect_begin(&mut framed, &mut connector)
        .await
        .map_err(|e| format!("RDP negotiation failed: {e}"))?;
    let (stream, leftover) = framed.into_inner();
    if !leftover.is_empty() {
        return Err("Unexpected data before RDP TLS handshake".into());
    }

    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(allow_unverified_tls)
        .danger_accept_invalid_hostnames(allow_unverified_tls)
        .build()
        .map_err(|e| e.to_string())?;
    let stream = tokio_native_tls::TlsConnector::from(tls)
        .connect(host, stream)
        .await
        .map_err(|e| format!("RDP TLS failed: {e}"))?;
    let cert = stream
        .get_ref()
        .peer_certificate()
        .map_err(|e| e.to_string())?
        .ok_or("RDP server did not provide a certificate")?
        .to_der()
        .map_err(|e| e.to_string())?;
    let certificate = Certificate::from_der(&cert).map_err(|e| e.to_string())?;
    let public_key = certificate
        .tbs_certificate
        .subject_public_key_info
        .subject_public_key
        .as_bytes()
        .ok_or("RDP server certificate contains an invalid public key")?
        .to_vec();
    let upgraded = ironrdp_tokio::mark_as_upgraded(upgrade, &mut connector);
    Ok(WireOpen {
        framed: TokioFramed::new(stream),
        connector,
        upgraded,
        key: public_key,
        fingerprint: format!("{:x}", Sha256::digest(&cert)),
        seen_codecs,
        hw_accelerated,
        rdpdr,
    })
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn negotiate(
    app: &AppHandle,
    profile: &Value,
    tab_id: &str,
    window_label: String,
    probe: bool,
    clipboard: Option<crate::sessions::desktop::clipboard::Clipboard>,
    gpu_pipeline: Option<(SharedGpuQueue, Arc<Notify>)>,
    audio_pipeline: Option<(SharedAudioQueue, Arc<Notify>)>,
    shared_folders: Vec<RdpSharedFolder>,
) -> Result<NegotiatedRdp, String> {
    let pin: String = field(profile, "rdpFingerprint")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':')
        .collect();
    if !pin.is_empty() && (pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("RDP certificate fingerprint must be a SHA-256 hex digest".into());
    }

    let dial = |allow_unverified_tls| {
        let window_label = window_label.clone();
        let clipboard = clipboard.clone();
        let gpu_pipeline = gpu_pipeline.clone();
        let audio_pipeline = audio_pipeline.clone();
        let shared_folders = shared_folders.clone();
        async move {
            let stream =
                crate::sessions::desktop::connect(app, profile, tab_id, window_label).await?;
            timeout(
                Duration::from_secs(30),
                open_wire(
                    profile,
                    stream,
                    allow_unverified_tls,
                    clipboard,
                    gpu_pipeline,
                    audio_pipeline,
                    shared_folders,
                ),
            )
            .await
            .map_err(|_| "RDP handshake timed out".to_string())?
        }
    };

    if !pin.is_empty() {
        let opened = dial(true).await?;
        if !pin.eq_ignore_ascii_case(&opened.fingerprint) {
            return Err(format!(
                "RDP certificate changed. Presented SHA-256: {}",
                opened.fingerprint
            ));
        }
        return Ok(opened.into_negotiated());
    }

    let opened = match dial(false).await {
        Ok(opened) => return Ok(opened.into_negotiated()),
        Err(error) if error.starts_with("RDP TLS failed:") => {
            dial(true).await.map_err(|_| error)?
        }
        Err(error) => return Err(error),
    };

    // Continue on the exact TLS stream whose certificate the user reviewed.
    // No RDP authentication or activation has been performed at this point.
    let save = crate::sessions::ssh::request_rdp_certificate_trust(
        app,
        profile,
        tab_id,
        window_label,
        &opened.fingerprint,
    )
    .await?;
    if save && !probe {
        save_fingerprint(app, profile, &opened.fingerprint).await?;
    }
    Ok(opened.into_negotiated())
}

async fn save_fingerprint(
    app: &AppHandle,
    profile: &Value,
    fingerprint: &str,
) -> Result<(), String> {
    let state = app.state::<crate::services::workspace::WorkspaceState>();
    let _guard = state.library_mutation.lock().await;
    let mut profiles =
        crate::storage::read_json_array(app, "profiles.json").map_err(|error| error.to_string())?;
    let stored = profiles
        .iter_mut()
        .find(|entry| entry["id"] == profile["id"] && entry["type"] == "rdp")
        .ok_or("RDP connection configuration no longer exists")?;
    let same_route = [
        "host",
        "desktopSshProfileId",
        "proxyProfileId",
        "rdpFingerprint",
    ]
    .iter()
    .all(|key| field(stored, key) == field(profile, key));
    let same_inline_proxy = !field(profile, "proxyProfileId").is_empty()
        || ["type", "host", "port", "username"].iter().all(|key| {
            let left = &stored["proxy"][*key];
            let right = &profile["proxy"][*key];
            left == right || (*key == "type" && left.is_null() && right == "none")
        });
    if !same_route
        || !same_inline_proxy
        || port_from_profile(stored, 3389, "RDP")? != port_from_profile(profile, 3389, "RDP")?
    {
        return Err("RDP connection configuration changed during certificate confirmation".into());
    }
    stored["rdpFingerprint"] = Value::String(fingerprint.to_owned());
    crate::storage::write_json_array(app, "profiles.json", &profiles)
        .map_err(|error| error.to_string())
}

pub(crate) async fn probe(
    app: &AppHandle,
    profile: &Value,
    tab_id: &str,
    window_label: String,
) -> Result<(), String> {
    negotiate(
        app,
        profile,
        tab_id,
        window_label,
        true,
        None,
        None,
        None,
        Vec::new(),
    )
    .await
    .map(|_| ())
}

pub(super) fn connection_failure(error: &ConnectorError) -> String {
    match error.kind() {
        ConnectorErrorKind::Credssp(cause) => match cause.nstatus {
            Some(status) => format!("RDP NLA failed: Windows status 0x{:08X}", status.0),
            None => format!("RDP NLA failed: {:?}", cause.error_type),
        },
        ConnectorErrorKind::AccessDenied => "RDP NLA failed: access denied".into(),
        _ => format!("RDP session activation failed: {error}"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::WebRuntime;
    use serde_json::json;

    #[test]
    fn connector_advertises_egfx_full_cache_and_h264_on_macos() {
        let (mut connector, _, hw, _) = client_connector(&json!({}), None, None, Vec::new());
        assert!(connector.config.support_dyn_vc_gfx_protocol);
        assert!(connector.config.bitmap.is_none());
        let channels = connector
            .get_static_channel_processor::<DrdynvcClient>()
            .unwrap();
        assert!(channels.has_registered_dvc::<GraphicsPipelineClient>());
        assert!(channels.has_registered_dvc::<DisplayControlClient>());

        let handler = GraphicsHandler {
            seen_codecs: Arc::new(AtomicU16::new(0)),
            prefer_smooth_avc: false,
        };
        let caps = handler.capabilities();
        assert!(matches!(
            caps.first(),
            Some(CapabilitySet::V10_7 { flags })
                if !flags.contains(ironrdp_egfx::pdu::CapabilitiesV107Flags::SMALL_CACHE)
                    && !flags.contains(ironrdp_egfx::pdu::CapabilitiesV107Flags::AVC_THIN_CLIENT)
        ));
        let smooth_handler = GraphicsHandler {
            seen_codecs: Arc::new(AtomicU16::new(0)),
            prefer_smooth_avc: true,
        };
        assert!(matches!(
            smooth_handler.capabilities().first(),
            Some(CapabilitySet::V10_7 { flags })
                if flags.contains(ironrdp_egfx::pdu::CapabilitiesV107Flags::AVC_THIN_CLIENT)
        ));
        #[cfg(target_os = "macos")]
        assert!(h264::create_decoder(hw).is_some());
        #[cfg(not(target_os = "macos"))]
        let _ = hw;
    }

    #[test]
    fn smooth_graphics_mode_profile_enables_avc_thin_client_passthrough() {
        use ironrdp_dvc::DvcProcessor as _;
        let queue = Arc::new(std::sync::Mutex::new(
            crate::sessions::desktop::GpuQueue::default(),
        ));
        let notify = Arc::new(Notify::new());
        let (mut connector, _, _, _) = client_connector(
            &json!({"rdpGraphicsMode": "smooth"}),
            Some((queue.clone(), notify.clone())),
            None,
            Vec::new(),
        );
        let channels = connector
            .get_static_channel_processor::<DrdynvcClient>()
            .unwrap();
        assert!(channels.has_registered_dvc::<EgfxPassthroughClient>());

        let mut client =
            EgfxPassthroughClient::new(queue, notify, Arc::new(AtomicU16::new(0)), true);
        let start = client.start(1).unwrap();
        let advertised = ironrdp_core::decode::<ironrdp_egfx::pdu::GfxPdu>(
            &ironrdp_core::encode_vec(start[0].as_ref()).unwrap(),
        )
        .unwrap();
        let ironrdp_egfx::pdu::GfxPdu::CapabilitiesAdvertise(adv) = advertised else {
            panic!("expected CapabilitiesAdvertise");
        };
        assert!(matches!(
            adv.0.first().and_then(|c| c.parsed().ok().flatten()),
            Some(CapabilitySet::V10_7 { flags })
                if flags.contains(ironrdp_egfx::pdu::CapabilitiesV107Flags::AVC_THIN_CLIENT)
        ));
    }

    #[test]
    fn connector_selects_egfx_passthrough_when_webcodecs_supported() {
        let queue = Arc::new(std::sync::Mutex::new(
            crate::sessions::desktop::GpuQueue::default(),
        ));
        let notify = Arc::new(Notify::new());
        let (mut connector, _, _, _) =
            client_connector(&json!({}), Some((queue, notify)), None, Vec::new());
        let channels = connector
            .get_static_channel_processor::<DrdynvcClient>()
            .unwrap();
        assert!(channels.has_registered_dvc::<EgfxPassthroughClient>());
        assert!(!channels.has_registered_dvc::<GraphicsPipelineClient>());
    }

    #[test]
    fn initial_display_keeps_resolution_and_windows_scale_independent() {
        let selected = config(&json!({"desktopResolution": "2560x1440", "rdpDesktopScale": 150}));
        assert_eq!(
            (selected.desktop_size.width, selected.desktop_size.height),
            (2560, 1440)
        );
        assert_eq!(selected.desktop_scale_factor, 150);
        assert_eq!(selected.device_scale_factor, Some(140));

        for value in [json!(0), json!(42), json!(null)] {
            let fallback = config(&json!({"rdpDesktopScale": value}));
            assert_eq!(fallback.desktop_scale_factor, 0);
            assert_eq!(fallback.device_scale_factor, None);
        }
    }

    #[tokio::test]
    async fn rdp_certificate_prompt_carries_identity_and_distinguishes_decisions() {
        let root = std::env::temp_dir();
        let runtime = WebRuntime::new(root.clone(), root.clone(), root);
        let app = AppHandle::from_web(runtime.clone());
        let mut events = runtime.subscribe_events();
        let profile =
            json!({"type": "rdp", "host": "example.test", "password": "fixture-password"});
        let fingerprint = "a1".repeat(32);

        for (decision, expected) in [
            ("accept-once", Ok(false)),
            ("accept-and-save", Ok(true)),
            ("cancel", Err("RDP certificate was not trusted".to_string())),
        ] {
            let ask = crate::sessions::ssh::request_rdp_certificate_trust(
                &app,
                &profile,
                "connection-test-fixture",
                "main".into(),
                &fingerprint,
            );
            let answer = async {
                let prompt = loop {
                    let event = events.recv().await.unwrap();
                    if event.event == "ssh:interaction" {
                        break event.payload;
                    }
                };
                assert_eq!(prompt["protocol"], "rdp");
                assert_eq!(prompt["fingerprint"], fingerprint);
                assert_eq!(prompt["host"], profile["host"]);
                assert!(prompt.get("password").is_none());
                assert_eq!(prompt["port"], 3389);
                let id = prompt["requestId"].as_str().unwrap().to_owned();
                crate::commands::app_resolve_ssh_interaction(
                    app.clone(),
                    id,
                    json!({"kind": "host-verification", "decision": decision}),
                )
                .await
                .unwrap();
            };
            let (result, ()) = timeout(Duration::from_secs(3), async { tokio::join!(ask, answer) })
                .await
                .unwrap();
            assert_eq!(result, expected);
        }
    }
}
