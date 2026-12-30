mod standard;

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
use tokio_util::either::Either;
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
        desktop::{field, is_standard_rdp, valid_rdp_scale, DesktopStream, SharedGpuQueue},
        reconnect::port_from_profile,
    },
};

pub(super) type Wire = TokioFramed<Either<TlsStream<DesktopStream>, DesktopStream>>;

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
    pub rdpdr: Option<RdpdrHandle>,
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
            rdpdr: Some(self.rdpdr),
        }
    }
}

pub(super) fn desktop_scale(profile: &Value) -> Option<u32> {
    profile["rdpDesktopScale"]
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
        .filter(|&value| value != 0 && valid_rdp_scale(value))
}

fn prompts_for_remote_login(profile: &Value, tls_only: bool) -> bool {
    tls_only && profile["rdpPromptForLogin"].as_bool() == Some(true)
}

#[allow(deprecated)] // IronRDP still requires the legacy audio field in Config literals.
fn config(profile: &Value, tls_only: bool) -> Config {
    let standard = is_standard_rdp(profile);
    let password = if standard || prompts_for_remote_login(profile, tls_only) {
        ""
    } else {
        field(profile, "password")
    };
    let (domain, username) = if standard {
        ("", "")
    } else {
        let username = field(profile, "username").trim();
        username
            .split_once('\\')
            .unwrap_or((field(profile, "rdpDomain").trim(), username))
    };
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
        enable_tls: tls_only && !standard,
        enable_credssp: !tls_only && !standard,
        enable_standard_rdp_security: standard,
        credentials: Credentials::UsernamePassword {
            username: username.to_owned(),
            password: password.to_owned(),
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
        autologon: tls_only && !username.is_empty() && !password.is_empty(),
        enable_audio_playback: !standard,
        audio_playback_mode: Some(if standard {
            ironrdp_connector::AudioPlaybackMode::Disabled
        } else {
            ironrdp_connector::AudioPlaybackMode::Client
        }),
        redirect_multiple_audio_devices: false,
        dynamic_time_zone: None,
        rdp_version: ironrdp_pdu::gcc::RdpVersion::V5_PLUS,
        enable_audio_capture: false,
        performance_flags: Default::default(),
        license_cache: None,
        timezone_info: Default::default(),
        compression_type: None,
        enable_server_pointer: false,
        pointer_software_rendering: false,
        multitransport_flags: None,
        support_dyn_vc_gfx_protocol: !standard,
    }
}

pub(super) fn uses_compatible_graphics(profile: &Value, tls_only: bool) -> bool {
    tls_only
        && (profile["rdpTlsOnly"].as_bool().is_none()
            || prompts_for_remote_login(profile, tls_only))
}

fn client_connector(
    profile: &Value,
    tls_only: bool,
    gpu_pipeline: Option<(SharedGpuQueue, Arc<Notify>)>,
    audio_pipeline: Option<(SharedAudioQueue, Arc<Notify>)>,
    shared_folders: Vec<RdpSharedFolder>,
) -> (ClientConnector, Arc<AtomicU16>, Arc<AtomicU8>, RdpdrHandle) {
    let seen_codecs = Arc::new(AtomicU16::new(0));
    let hw_accelerated = Arc::new(AtomicU8::new(HW_UNKNOWN));
    // The connector only uses this address for client metadata, not for dialing.
    let client_address = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut drdynvc =
        DrdynvcClient::new().with_dynamic_channel(DisplayControlClient::new(|_| Ok(Vec::new())));
    if let Some((audio_queue, audio_ready)) = audio_pipeline.as_ref() {
        drdynvc = drdynvc.with_dynamic_channel(AudioPlaybackDvcClient::new(
            audio_queue.clone(),
            audio_ready.clone(),
        ));
    }
    let prefer_smooth_avc = field(profile, "rdpGraphicsMode") == "smooth";
    // Peers that need the TLS fallback also use the browser client's non-AVC graphics path.
    let compatibility = uses_compatible_graphics(profile, tls_only);
    drdynvc = match gpu_pipeline.filter(|_| !compatibility) {
        Some((gpu_queue, frame_ready)) => drdynvc.with_dynamic_channel(EgfxPassthroughClient::new(
            gpu_queue,
            frame_ready,
            seen_codecs.clone(),
            prefer_smooth_avc,
        )),
        None => {
            let handler = GraphicsHandler {
                seen_codecs: seen_codecs.clone(),
                prefer_smooth_avc,
            };
            let decoder = if compatibility {
                None
            } else {
                h264::create_decoder(hw_accelerated.clone())
            };
            drdynvc.with_dynamic_channel(GraphicsPipelineClient::new(Box::new(handler), decoder))
        }
    };
    let (rdpdr_client, rdpdr_handle) = RdpdrClient::new(shared_folders);
    let mut connector = ClientConnector::new(config(profile, tls_only), client_address)
        .with_static_channel(drdynvc)
        .with_static_channel(rdpdr_client);
    if let Some((audio_queue, audio_ready)) = audio_pipeline {
        connector = connector.with_static_channel(RdpsndSvcClient::new(audio_queue, audio_ready));
    }
    (connector, seen_codecs, hw_accelerated, rdpdr_handle)
}

#[derive(Debug, thiserror::Error)]
enum WireError {
    #[error("RDP negotiation failed: {0}")]
    Negotiation(ConnectorError),
    #[error("RDP TLS failed: {0}")]
    Tls(native_tls::Error),
    #[error("{0}")]
    Other(String),
}

fn can_retry_with_tls(error: &ConnectorError) -> bool {
    match error.kind() {
        ConnectorErrorKind::Negotiation(failure) => {
            failure.code() == ironrdp_pdu::nego::FailureCode::SSL_REQUIRED_BY_SERVER
        }
        ConnectorErrorKind::Reason(reason) => {
            reason
                == "client advertised HYBRID | HYBRID_EX, but server selected STANDARD_RDP_SECURITY"
        }
        _ => false,
    }
}

#[allow(clippy::too_many_arguments)]
async fn open_wire(
    profile: &Value,
    stream: DesktopStream,
    allow_unverified_tls: bool,
    tls_only: bool,
    clipboard: Option<crate::sessions::desktop::clipboard::Clipboard>,
    gpu_pipeline: Option<(SharedGpuQueue, Arc<Notify>)>,
    audio_pipeline: Option<(SharedAudioQueue, Arc<Notify>)>,
    shared_folders: Vec<RdpSharedFolder>,
) -> Result<WireOpen, WireError> {
    let host = field(profile, "host").trim();
    let (mut connector, seen_codecs, hw_accelerated, rdpdr) = client_connector(
        profile,
        tls_only,
        gpu_pipeline,
        audio_pipeline,
        shared_folders,
    );
    if let Some(clipboard) = clipboard {
        connector =
            connector.with_static_channel(ironrdp_cliprdr::CliprdrClient::new(Box::new(clipboard)));
    }
    let mut framed = TokioFramed::new(stream);
    let upgrade = ironrdp_tokio::connect_begin(&mut framed, &mut connector)
        .await
        .map_err(WireError::Negotiation)?;
    let (stream, leftover) = framed.into_inner();
    if !leftover.is_empty() {
        return Err(WireError::Other(
            "Unexpected data before RDP TLS handshake".into(),
        ));
    }

    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(allow_unverified_tls)
        .danger_accept_invalid_hostnames(allow_unverified_tls)
        .build()
        .map_err(|e| WireError::Other(e.to_string()))?;
    let stream = tokio_native_tls::TlsConnector::from(tls)
        .connect(host, stream)
        .await
        .map_err(WireError::Tls)?;
    let cert = stream
        .get_ref()
        .peer_certificate()
        .map_err(|e| WireError::Other(e.to_string()))?
        .ok_or_else(|| WireError::Other("RDP server did not provide a certificate".into()))?
        .to_der()
        .map_err(|e| WireError::Other(e.to_string()))?;
    let certificate = Certificate::from_der(&cert).map_err(|e| WireError::Other(e.to_string()))?;
    let public_key = certificate
        .tbs_certificate
        .subject_public_key_info
        .subject_public_key
        .as_bytes()
        .ok_or_else(|| {
            WireError::Other("RDP server certificate contains an invalid public key".into())
        })?
        .to_vec();
    let upgraded = ironrdp_tokio::mark_as_upgraded(upgrade, &mut connector);
    Ok(WireOpen {
        framed: TokioFramed::new(Either::Left(stream)),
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
    latency: Option<&crate::sessions::desktop::latency::Latency>,
) -> Result<NegotiatedRdp, String> {
    let pin: String = field(profile, "rdpFingerprint")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':')
        .collect();
    if !pin.is_empty() && (pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("RDP certificate fingerprint must be a SHA-256 hex digest".into());
    }

    if is_standard_rdp(profile) {
        if !pin.is_empty() || !profile["rdpTlsOnly"].is_null() {
            return Err("RDP standard security conflicts with TLS or a pinned certificate".into());
        }
        let stream =
            crate::sessions::desktop::connect(app, profile, tab_id, window_label, latency).await?;
        return timeout(
            Duration::from_secs(30),
            standard::negotiate(stream, profile),
        )
        .await
        .map_err(|_| "RDP handshake timed out".to_string())?;
    }

    let dial = |allow_unverified_tls, tls_only| {
        let window_label = window_label.clone();
        let clipboard = clipboard.clone();
        let gpu_pipeline = gpu_pipeline.clone();
        let audio_pipeline = audio_pipeline.clone();
        let shared_folders = shared_folders.clone();
        async move {
            let stream =
                crate::sessions::desktop::connect(app, profile, tab_id, window_label, latency)
                    .await
                    .map_err(WireError::Other)?;
            timeout(
                Duration::from_secs(30),
                open_wire(
                    profile,
                    stream,
                    allow_unverified_tls,
                    tls_only,
                    clipboard,
                    gpu_pipeline,
                    audio_pipeline,
                    shared_folders,
                ),
            )
            .await
            .map_err(|_| WireError::Other("RDP handshake timed out".into()))?
        }
    };

    let explicit_mode = profile["rdpTlsOnly"].as_bool();
    let mut tls_only = explicit_mode == Some(true);
    let allow_unverified_tls = !pin.is_empty();
    let mut opened = dial(allow_unverified_tls, tls_only).await;
    if explicit_mode.is_none()
        && matches!(&opened, Err(WireError::Negotiation(error)) if can_retry_with_tls(error))
    {
        crate::services::logging::session(
            app,
            "INFO",
            "rdp",
            tab_id,
            "RDP auto security retrying with TLS after negotiation mismatch",
        );
        tls_only = true;
        opened = dial(allow_unverified_tls, tls_only).await;
    }

    if !pin.is_empty() {
        let opened = opened.map_err(|error| error.to_string())?;
        if !pin.eq_ignore_ascii_case(&opened.fingerprint) {
            return Err(format!(
                "RDP certificate changed. Presented SHA-256: {}",
                opened.fingerprint
            ));
        }
        return Ok(opened.into_negotiated());
    }

    let opened = match opened {
        Ok(opened) => return Ok(opened.into_negotiated()),
        Err(error @ WireError::Tls(_)) => {
            dial(true, tls_only).await.map_err(|_| error.to_string())?
        }
        Err(error) => return Err(error.to_string()),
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
    let (_pair, mut profiles, _) = crate::services::profile_ops::read_profiles_for_update(app)
        .map_err(|error| error.to_string())?;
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
    if is_standard_rdp(stored)
        || !same_route
        || !same_inline_proxy
        || port_from_profile(stored, 3389, "RDP")? != port_from_profile(profile, 3389, "RDP")?
    {
        return Err("RDP connection configuration changed during certificate confirmation".into());
    }
    stored["rdpFingerprint"] = Value::String(fingerprint.to_owned());
    let public: Vec<_> = profiles
        .iter()
        .map(crate::services::profile_ops::strip_secret_fields)
        .collect();
    crate::storage::write_json_array(app, "profiles.json", &public)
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
        None,
    )
    .await
    .map(|_| ())
}

// Drive the TCP-only sequence directly. IronRDP 0.14's multitransport future is not Send.
pub(super) async fn activate(
    _upgraded: ironrdp_tokio::Upgraded,
    mut connector: ClientConnector,
    framed: &mut Wire,
    host: &str,
    public_key: Vec<u8>,
) -> ironrdp_connector::ConnectorResult<ironrdp_connector::ConnectionOutcome> {
    use ironrdp_connector::credssp::{CredsspAuth, CredsspSequence};
    use ironrdp_tokio::reqwest::ReqwestNetworkClient;

    let mut buf = ironrdp_core::WriteBuf::new();
    if connector.should_perform_credssp() {
        let (sequence, request) = CredsspSequence::init_for_connector(
            &connector,
            host.trim().to_owned().into(),
            public_key,
            CredsspAuth::Ntlm,
        )?;
        let authenticated = ironrdp_tokio::perform_credssp_with_context(
            framed,
            &mut ReqwestNetworkClient::new(),
            &mut buf,
            sequence,
            request,
        )
        .await?;
        connector.complete_credssp(authenticated)?;
    }
    loop {
        if connector.should_perform_multitransport() {
            let abort = ironrdp_pdu::rdp::multitransport::MultitransportResponsePdu::E_ABORT;
            ironrdp_tokio::complete_multitransport(
                &mut connector,
                framed,
                ironrdp_connector::MultitransportResult::Failure(abort),
            )
            .await?;
            continue;
        }
        ironrdp_tokio::single_sequence_step(framed, &mut connector, &mut buf).await?;
        if let Some(outcome) = connector.state.take_outcome() {
            return Ok(outcome);
        }
    }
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
    use crate::runtime::StandaloneRuntime;
    use serde_json::json;

    #[tokio::test]
    async fn saving_fingerprint_keeps_all_connection_secrets_out_of_public_profiles() {
        let root = std::env::temp_dir().join(uuid::Uuid::new_v4().to_string());
        let app = AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root.clone(),
        ));
        let profile = json!({"id":"desktop","host":"example.test","type":"rdp","port":3389,"password":"test-login"});
        crate::services::profile_ops::replace_profiles(
            &app,
            &[],
            vec![
                profile.clone(),
                json!({"id":"server","type":"ssh","sudoPassword":"test-sudo"}),
            ],
        )
        .unwrap();
        save_fingerprint(&app, &profile, "new-fingerprint")
            .await
            .unwrap();
        let public = std::fs::read_to_string(root.join("profiles.json")).unwrap();
        assert!(public.contains("new-fingerprint"));
        assert!(!public.contains("test-"));
        assert_eq!(
            crate::services::profile_ops::read_sudo_password(&app, "server")
                .unwrap()
                .as_deref(),
            Some("test-sudo")
        );
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn connector_advertises_egfx_full_cache_and_h264_on_macos() {
        let (mut connector, _, hw, _) = client_connector(&json!({}), false, None, None, Vec::new());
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
            false,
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
            client_connector(&json!({}), false, Some((queue, notify)), None, Vec::new());
        let channels = connector
            .get_static_channel_processor::<DrdynvcClient>()
            .unwrap();
        assert!(channels.has_registered_dvc::<EgfxPassthroughClient>());
        assert!(!channels.has_registered_dvc::<GraphicsPipelineClient>());
    }

    #[test]
    fn initial_display_keeps_resolution_and_windows_scale_independent() {
        let selected = config(
            &json!({"desktopResolution": "2560x1440", "rdpDesktopScale": 150}),
            false,
        );
        assert_eq!(
            (selected.desktop_size.width, selected.desktop_size.height),
            (2560, 1440)
        );
        assert_eq!(selected.desktop_scale_factor, 150);
        assert_eq!(selected.device_scale_factor, Some(140));

        for value in [json!(0), json!(42), json!(null)] {
            let fallback = config(&json!({"rdpDesktopScale": value}), false);
            assert_eq!(fallback.desktop_scale_factor, 0);
            assert_eq!(fallback.device_scale_factor, None);
        }
    }

    #[test]
    fn remote_login_window_does_not_send_the_saved_password_or_set_autologon() {
        let mut profile = json!({"username": "rdp-user", "password": "stored-password"});
        let normal = config(&profile, true);
        assert!(normal.autologon);
        assert!(matches!(
            normal.credentials,
            Credentials::UsernamePassword { password, .. } if password == "stored-password"
        ));

        profile["rdpPromptForLogin"] = json!(true);
        let manual = config(&profile, true);
        assert!(manual.enable_tls);
        assert!(!manual.enable_credssp);
        assert!(!manual.autologon);
        assert!(matches!(
            manual.credentials,
            Credentials::UsernamePassword { username, password } if username == "rdp-user" && password.is_empty()
        ));

        let nla = config(&profile, false);
        assert!(nla.enable_credssp);
        assert!(matches!(
            nla.credentials,
            Credentials::UsernamePassword { password, .. } if password == "stored-password"
        ));
    }

    #[test]
    fn tls_fallback_and_remote_login_use_software_egfx() {
        use ironrdp_dvc::{
            pdu::{CreateRequestPdu, DrdynvcServerPdu},
            DvcProcessor as _,
        };
        use ironrdp_egfx::{pdu::GfxPdu, CHANNEL_NAME};
        use ironrdp_svc::SvcProcessor as _;

        for profile in [
            json!({}),
            json!({"rdpTlsOnly": true, "rdpPromptForLogin": true}),
        ] {
            let mut connector = client_connector(
                &profile,
                true,
                Some((Default::default(), Arc::new(Notify::new()))),
                None,
                Vec::new(),
            )
            .0;
            let channels = connector
                .get_static_channel_processor_mut::<DrdynvcClient>()
                .unwrap();
            assert!(!channels.has_registered_dvc::<EgfxPassthroughClient>());
            let create = DrdynvcServerPdu::Create(CreateRequestPdu::new(1, CHANNEL_NAME.into()));
            channels
                .process(&ironrdp_core::encode_vec(&create).unwrap())
                .unwrap();
            let mut channel = channels.get_dvc_mut::<GraphicsPipelineClient>().unwrap();
            let advertisement = channel.processor_mut().start(1).unwrap();
            let pdu = ironrdp_core::decode::<GfxPdu>(
                &ironrdp_core::encode_vec(advertisement[0].as_ref()).unwrap(),
            )
            .unwrap();
            let GfxPdu::CapabilitiesAdvertise(caps) = pdu else {
                panic!("expected graphics capabilities")
            };
            assert!(
                matches!(caps.0.as_slice(), [cap] if matches!(cap.parsed().unwrap(), Some(CapabilitySet::V8 { .. })))
            );
        }
    }

    #[tokio::test]
    async fn auto_retries_a_protocol_mismatch_with_tls_but_explicit_nla_does_not() {
        use ironrdp_pdu::{
            nego::{ConnectionConfirm, ConnectionRequest, ResponseFlags, SecurityProtocol},
            x224::X224,
        };
        use tokio::{
            io::{AsyncReadExt, AsyncWriteExt},
            net::TcpListener,
        };

        for auto in [true, false] {
            let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
            let mut profile = json!({
                "type": "rdp",
                "host": "127.0.0.1",
                "port": listener.local_addr().unwrap().port(),
                "rdpFingerprint": "00".repeat(32),
            });
            if !auto {
                profile["rdpTlsOnly"] = json!(false);
            }
            let root = std::env::temp_dir();
            let app = AppHandle::from_web(StandaloneRuntime::new(root.clone(), root.clone(), root));
            let fixture = async {
                let protocols = [
                    (
                        SecurityProtocol::HYBRID | SecurityProtocol::HYBRID_EX,
                        SecurityProtocol::empty(),
                    ),
                    (SecurityProtocol::SSL, SecurityProtocol::SSL),
                ];
                for &(offered, selected) in &protocols[..if auto { 2 } else { 1 }] {
                    let (mut stream, _) = listener.accept().await.unwrap();
                    let mut tpkt = vec![0; 4];
                    stream.read_exact(&mut tpkt).await.unwrap();
                    let len = usize::from(u16::from_be_bytes([tpkt[2], tpkt[3]]));
                    tpkt.resize(len, 0);
                    stream.read_exact(&mut tpkt[4..]).await.unwrap();
                    let request = ironrdp_core::decode::<X224<ConnectionRequest>>(&tpkt).unwrap();
                    assert_eq!(request.0.protocol, offered);
                    let response = X224(ConnectionConfirm::Response {
                        flags: ResponseFlags::empty(),
                        protocol: selected,
                    });
                    stream
                        .write_all(&ironrdp_core::encode_vec(&response).unwrap())
                        .await
                        .unwrap();
                    if selected == SecurityProtocol::SSL {
                        assert_eq!(stream.read_u8().await.unwrap(), 22); // TLS ClientHello
                    }
                }
            };
            let check = probe(&app, &profile, "rdp-security-fixture", "main".into());
            let ((), result) = timeout(Duration::from_secs(5), async {
                tokio::join!(fixture, check)
            })
            .await
            .unwrap();
            let error = result.unwrap_err();
            assert!(
                error.starts_with(if auto {
                    "RDP TLS failed:"
                } else {
                    "RDP negotiation failed:"
                }),
                "{error}"
            );
        }
    }

    #[tokio::test]
    async fn rdp_certificate_prompt_carries_identity_and_distinguishes_decisions() {
        let root = std::env::temp_dir();
        let runtime = StandaloneRuntime::new(root.clone(), root.clone(), root);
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
