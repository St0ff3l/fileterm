use std::{net::SocketAddr, time::Duration};

use ironrdp_connector::{
    connection_activation::ConnectionActivationState, ClientConnector, Config, ConnectionOutcome,
    ConnectorError, ConnectorErrorKind, Credentials, DesktopSize,
};
use ironrdp_displaycontrol::{
    client::DisplayControlClient,
    pdu::{DeviceScaleFactor, MonitorLayoutEntry},
};
use ironrdp_dvc::DrdynvcClient;
use ironrdp_egfx::client::{GraphicsPipelineClient, GraphicsPipelineHandler};
use ironrdp_graphics::image_processing::PixelFormat;
use ironrdp_pdu::{
    gcc::{ConnectionType, KeyboardType},
    input::{
        fast_path::{FastPathInputEvent, KeyboardFlags},
        mouse::PointerFlags,
        scan_code, unicode, InputEvent, InputEventPdu, MousePdu, ScanCodePdu, UnicodePdu,
    },
    rdp::{
        capability_sets::{InputFlags, MajorPlatformType},
        headers::{encode_share_data, ShareDataPdu},
    },
};
use ironrdp_session::{image::DecodedImage, ActiveStageBuilder, ActiveStageOutput};
use ironrdp_tokio::{reqwest::ReqwestNetworkClient, FramedWrite, TokioFramed};
use serde_json::Value;
use sha2::{Digest, Sha256};
use tokio::{
    sync::mpsc,
    time::{sleep_until, timeout, Instant},
};
use tokio_native_tls::TlsStream;
use x509_cert::{der::Decode, Certificate};

use super::DesktopStream;
use super::{field, DesktopInput, Session};
use crate::{runtime::AppHandle, sessions::reconnect::port_from_profile};

mod frame_updates;
use frame_updates::FrameUpdates;

type Wire = TokioFramed<TlsStream<DesktopStream>>;

fn desktop_scale(profile: &Value) -> Option<u32> {
    profile["rdpDesktopScale"]
        .as_u64()
        .and_then(|value| u32::try_from(value).ok())
        .filter(|&value| value != 0 && super::valid_rdp_scale(value))
}

fn config(profile: &Value) -> Config {
    let tls_only = profile.get("rdpTlsOnly").and_then(Value::as_bool) == Some(true);
    let username = field(profile, "username").trim();
    let explicit_domain = field(profile, "rdpDomain").trim();
    let (domain, username) = username
        .split_once('\\')
        .unwrap_or((explicit_domain, username));
    let (width, height) =
        super::parse_resolution(field(profile, "desktopResolution")).unwrap_or((1280, 800));
    let scale = desktop_scale(profile);
    Config {
        desktop_size: DesktopSize { width, height },
        monitor_layout: None,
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
        enable_audio_playback: false,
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

fn client_connector(profile: &Value) -> ClientConnector {
    struct GraphicsHandler;
    impl GraphicsPipelineHandler for GraphicsHandler {}

    // The connector only uses this address for client metadata, not for dialing.
    let client_address = SocketAddr::from(([127, 0, 0, 1], 0));
    ClientConnector::new(config(profile), client_address).with_static_channel(
        DrdynvcClient::new()
            .with_dynamic_channel(DisplayControlClient::new(|_| Ok(Vec::new())))
            .with_dynamic_channel(GraphicsPipelineClient::new(Box::new(GraphicsHandler), None)),
    )
}

async fn open_wire(
    profile: &Value,
    stream: DesktopStream,
    allow_unverified_tls: bool,
    clipboard: Option<super::clipboard::Clipboard>,
) -> Result<
    (
        Wire,
        ClientConnector,
        ironrdp_tokio::Upgraded,
        Vec<u8>,
        String,
    ),
    String,
> {
    let host = field(profile, "host").trim();
    let mut connector = client_connector(profile);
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
    Ok((
        TokioFramed::new(stream),
        connector,
        upgraded,
        public_key,
        format!("{:x}", Sha256::digest(&cert)),
    ))
}

async fn negotiate(
    app: &AppHandle,
    profile: &Value,
    tab_id: &str,
    window_label: String,
    probe: bool,
    clipboard: Option<super::clipboard::Clipboard>,
) -> Result<(Wire, ClientConnector, ironrdp_tokio::Upgraded, Vec<u8>), String> {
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
        async move {
            let stream = super::connect(app, profile, tab_id, window_label).await?;
            timeout(
                Duration::from_secs(30),
                open_wire(profile, stream, allow_unverified_tls, clipboard),
            )
            .await
            .map_err(|_| "RDP handshake timed out".to_string())?
        }
    };

    if !pin.is_empty() {
        let (wire, connector, upgraded, key, fingerprint) = dial(true).await?;
        if !pin.eq_ignore_ascii_case(&fingerprint) {
            return Err(format!(
                "RDP certificate changed. Presented SHA-256: {fingerprint}"
            ));
        }
        return Ok((wire, connector, upgraded, key));
    }

    let (wire, connector, upgraded, key, fingerprint) = match dial(false).await {
        Ok((wire, connector, upgraded, key, _)) => return Ok((wire, connector, upgraded, key)),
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
        &fingerprint,
    )
    .await?;
    if save && !probe {
        save_fingerprint(app, profile, &fingerprint).await?;
    }
    Ok((wire, connector, upgraded, key))
}

async fn save_fingerprint(
    app: &AppHandle,
    profile: &Value,
    fingerprint: &str,
) -> Result<(), String> {
    let state = app.state::<super::WorkspaceState>();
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

pub(super) async fn probe(
    app: &AppHandle,
    profile: &Value,
    tab_id: &str,
    window_label: String,
) -> Result<(), String> {
    negotiate(app, profile, tab_id, window_label, true, None)
        .await
        .map(|_| ())
}

fn connection_failure(error: &ConnectorError) -> String {
    match error.kind() {
        ConnectorErrorKind::Credssp(cause) => match cause.nstatus {
            Some(status) => format!("RDP NLA failed: Windows status 0x{:08X}", status.0),
            None => format!("RDP NLA failed: {:?}", cause.error_type),
        },
        ConnectorErrorKind::AccessDenied => "RDP NLA failed: access denied".into(),
        _ => format!("RDP session activation failed: {error}"),
    }
}

pub(super) async fn run(
    session: Session<'_>,
    commands: &mut mpsc::Receiver<DesktopInput>,
) -> Result<(), String> {
    let clipboard = session
        .clipboard
        .cloned()
        .map(super::clipboard::Clipboard::new);
    let (mut framed, connector, upgraded, key) = negotiate(
        session.app,
        session.profile,
        session.tab_id,
        "main".into(),
        false,
        clipboard.clone(),
    )
    .await?;
    let result = timeout(Duration::from_secs(30), async {
        let result = ironrdp_tokio::connect_finalize(
            upgraded,
            connector,
            &mut framed,
            &mut ReqwestNetworkClient::new(),
            field(session.profile, "host").trim().to_owned().into(),
            key,
            None,
        )
        .await
        .map_err(|error| {
            let message = connection_failure(&error);
            crate::services::logging::session(session.app, "WARN", "rdp", session.tab_id, &message);
            message
        })?;
        let ConnectionOutcome::Connected(result) = result else {
            return Err("RDP server redirection is unsupported".to_string());
        };
        Ok(result)
    })
    .await
    .map_err(|_| "RDP connection timed out".to_string())??;

    let size = result.desktop_size;
    let mut scale = desktop_scale(session.profile);
    let mut pending_scale: Option<(u32, tokio::sync::oneshot::Sender<bool>)> = None;
    let mut scale_awaiting_frame: Option<(u32, tokio::sync::oneshot::Sender<bool>)> = None;
    let trace_scale = |stage: &str, scale: u32| {
        crate::services::logging::session(
            session.app,
            "INFO",
            "rdp",
            session.tab_id,
            format!("display-scale {stage} scale={scale}"),
        );
    };
    let activation = result.activation_factory;
    let mut input_path = InputPath {
        flags: result.input_flags,
        user: result.user_channel_id,
        io: result.io_channel_id,
        share: result.share_id,
    };
    session.frame.lock().await.resize(size.width, size.height)?;
    let mut image = DecodedImage::new(PixelFormat::RgbA32, size.width, size.height);
    let mut stage = ActiveStageBuilder {
        static_channels: result.static_channels,
        user_channel_id: result.user_channel_id,
        io_channel_id: result.io_channel_id,
        message_channel_id: result.message_channel_id,
        share_id: result.share_id,
        compression_type: result.compression_type,
        enable_server_pointer: result.enable_server_pointer,
        pointer_software_rendering: result.pointer_software_rendering,
    }
    .build();
    session.connected().await;
    let mut buttons = 0;
    let mut deferred_input = None;
    let mut last_input_warning = Instant::now();
    let mut frame_updates = FrameUpdates::default();
    let mut egfx_active = false;
    let complete_scale = |requested, completion: tokio::sync::oneshot::Sender<bool>| {
        trace_scale("new-frame-received", requested);
        let _ = completion.send(true);
    };
    loop {
        if frame_updates
            .publish_due(Instant::now(), session.frame, &image)
            .await?
        {
            if let Some((requested, completion)) = scale_awaiting_frame.take() {
                complete_scale(requested, completion);
            }
        }
        let deadline = frame_updates.deadline();
        let previous_size = (image.width(), image.height());
        let outputs = tokio::select! {
            () = async {
                if let Some(deadline) = deadline {
                    sleep_until(deadline).await;
                }
            }, if deadline.is_some() => continue,
            received = framed.read_pdu() => {
                let (action, bytes) = received.map_err(|e| e.to_string())?;
                let received_at = framed.last_read_at();
                let started = Instant::now();
                let outputs = stage.process(&mut image, action, &bytes, received_at).map_err(|e| e.to_string())?;
                let elapsed = started.elapsed();
                let queued = commands.len();
                if last_input_warning.elapsed() >= Duration::from_secs(2)
                    && (elapsed >= Duration::from_millis(80) || queued >= 48)
                {
                    last_input_warning = Instant::now();
                    crate::services::logging::session(
                        session.app, "INFO", "rdp", session.tab_id,
                        format!("graphics PDU processing {}ms; {} bytes; {} queued inputs", elapsed.as_millis(), bytes.len(), queued),
                    );
                }
                outputs
            }
            cmd = async {
                match deferred_input.take() {
                    Some(input) => Some(input),
                    None => commands.recv().await,
                }
            } => {
                match cmd {
                    Some(DesktopInput::ApplyRdpScale { scale: requested, completion }) => {
                        if completion.is_closed() {
                            continue;
                        }
                        if pending_scale.as_ref().is_some_and(|(_, reply)| reply.is_closed()) {
                            pending_scale = None;
                        }
                        if scale_awaiting_frame.as_ref().is_some_and(|(_, reply)| reply.is_closed()) {
                            scale_awaiting_frame = None;
                        }
                        let requested_scale = (requested != 0).then_some(requested);
                        if pending_scale.is_some() || scale_awaiting_frame.is_some() {
                            trace_scale("request-in-progress", requested);
                            let _ = completion.send(false);
                        } else if requested_scale == scale {
                            trace_scale("already-active", requested);
                            let _ = completion.send(true);
                        } else if let Some(requested) = requested_scale {
                            let size = (u32::from(image.width()), u32::from(image.height()));
                            let (width, height) = size;
                            // A scale-only request must retain the existing desktop dimensions.
                            let can_keep_size = MonitorLayoutEntry::adjust_display_size(width, height) == size
                                && stage.display_control_capabilities().is_some_and(|caps| {
                                    u64::from(width) * u64::from(height) <= caps.max_monitor_area()
                                });
                            if !can_keep_size {
                                trace_scale("display-control-unavailable-or-size-rejected", requested);
                                let _ = completion.send(false);
                            } else if let Some(Ok(frame)) = stage.encode_resize(width, height, Some(requested), None) {
                                write(&mut framed, &frame).await?;
                                trace_scale("layout-sent", requested);
                                pending_scale = Some((requested, completion));
                            } else {
                                trace_scale("layout-encode-failed", requested);
                                let _ = completion.send(false);
                            }
                        } else {
                            // Zero requests the server default at login; Display Control requires an explicit DPI.
                            trace_scale("default-requires-reconnect", requested);
                            let _ = completion.send(false);
                        }
                        continue;
                    }
                    Some(DesktopInput::Resize { width, height }) => {
                        let (width, height) = MonitorLayoutEntry::adjust_display_size(u32::from(width), u32::from(height));
                        if let Some(frame) = stage.encode_resize(width, height, scale, None) {
                            write(&mut framed, &frame.map_err(|e| e.to_string())?).await?;
                        }
                        continue;
                    }
                    Some(DesktopInput::Clipboard { text }) => {
                        if let Some(clipboard) = &clipboard { clipboard.send_text(text); }
                        Vec::new()
                    }
                    Some(input) => {
                        let events = batch_input(input, commands, &mut deferred_input, &mut buttons);
                        if events.is_empty() { continue; }
                        input_path.encode(&mut stage, &mut image, &events)?
                    }
                    None => return Ok(()),
                }
            }
        };
        let decoded_size = (image.width(), image.height());
        if decoded_size != previous_size {
            // EGFX ResetGraphics can resize the image without DeactivateAll.
            frame_updates
                .resize(session.frame, decoded_size.0, decoded_size.1)
                .await?;
        }
        let negotiated_egfx = stage
            .get_dvc::<GraphicsPipelineClient>()
            .is_some_and(|channel| channel.processor().is_active());
        if negotiated_egfx != egfx_active {
            egfx_active = negotiated_egfx;
            if egfx_active {
                frame_updates = FrameUpdates::default();
            }
            let egfx_status = if egfx_active {
                match stage
                    .get_dvc::<GraphicsPipelineClient>()
                    .and_then(|channel| channel.processor().negotiated_capabilities().cloned())
                {
                    Some(caps) => format!("graphics pipeline EGFX active ({caps:?})"),
                    None => "graphics pipeline EGFX active".to_string(),
                }
            } else {
                "graphics pipeline returned to legacy bitmap".to_string()
            };
            crate::services::logging::session(
                session.app,
                "INFO",
                "rdp",
                session.tab_id,
                egfx_status,
            );
        }
        let regions = stage.take_damage_regions();
        let now = Instant::now();
        let has_exact_regions = !regions.is_empty();
        for region in regions {
            frame_updates.queue(region, &image, now);
        }
        let mut graphics_updated = false;
        for output in outputs {
            match output {
                ActiveStageOutput::ResponseFrame(frame) => {
                    write(&mut framed, &frame).await?;
                }
                ActiveStageOutput::GraphicsUpdate(rect) => {
                    if !has_exact_regions {
                        frame_updates.queue(rect, &image, now);
                    }
                    graphics_updated = true;
                }
                ActiveStageOutput::DeactivateAll => {
                    if frame_updates.publish(session.frame, &image).await? {
                        if let Some((requested, completion)) = scale_awaiting_frame.take() {
                            complete_scale(requested, completion);
                        }
                    }
                    if let Some((requested, _)) = &pending_scale {
                        trace_scale("server-deactivated-display", *requested);
                    }
                    let previous_size = (image.width(), image.height());
                    let mut sequence = activation.create();
                    let mut buf = ironrdp_core::WriteBuf::new();
                    timeout(Duration::from_secs(15), async {
                        loop {
                            ironrdp_tokio::single_sequence_step(
                                &mut framed,
                                &mut sequence,
                                &mut buf,
                            )
                            .await
                            .map_err(|e| e.to_string())?;
                            if let ConnectionActivationState::Finalized {
                                desktop_size,
                                share_id,
                                input_flags,
                                static_channel_chunk_size,
                                enable_server_pointer,
                                pointer_software_rendering,
                                refresh_rect_support,
                                suppress_output_support,
                                ..
                            } = sequence.connection_activation_state()
                            {
                                session
                                    .frame
                                    .lock()
                                    .await
                                    .resize(desktop_size.width, desktop_size.height)?;
                                // Same-size reactivation must preserve pixels between dirty rectangles.
                                if previous_size != (desktop_size.width, desktop_size.height) {
                                    image = DecodedImage::new(
                                        PixelFormat::RgbA32,
                                        desktop_size.width,
                                        desktop_size.height,
                                    );
                                }
                                if !stage.reactivate(
                                    sequence.io_channel_id(),
                                    sequence.user_channel_id(),
                                    share_id,
                                    enable_server_pointer,
                                    pointer_software_rendering,
                                    static_channel_chunk_size,
                                ) {
                                    return Err("RDP reactivation failed".into());
                                }
                                input_path = InputPath {
                                    flags: input_flags,
                                    user: sequence.user_channel_id(),
                                    io: sequence.io_channel_id(),
                                    share: share_id,
                                };
                                // Some servers wait for an explicit redraw after reactivation,
                                // even when the desktop dimensions have not changed.
                                for frame in stage
                                    .request_full_redraw(
                                        desktop_size.width,
                                        desktop_size.height,
                                        refresh_rect_support,
                                        suppress_output_support,
                                    )
                                    .map_err(|error| error.to_string())?
                                {
                                    write(&mut framed, &frame).await?;
                                }
                                return Ok::<(), String>(());
                            }
                        }
                    })
                    .await
                    .map_err(|_| "RDP reactivation timed out".to_owned())??;
                    if let Some((requested, completion)) = pending_scale.take() {
                        // Display Control has no separate acknowledgement. An unchanged-size
                        // reactivation is the signal for a scale-only update.
                        let applied = previous_size == (image.width(), image.height());
                        if applied {
                            scale = Some(requested);
                            trace_scale("display-reactivated", requested);
                            scale_awaiting_frame = Some((requested, completion));
                        } else {
                            trace_scale("unexpected-desktop-size", requested);
                            let _ = completion.send(false);
                        }
                    }
                }
                ActiveStageOutput::Terminate(_) => return Ok(()),
                _ => {}
            }
        }
        // IronRDP composites EGFX updates at EndFrame, before emitting GraphicsUpdate.
        if egfx_active && graphics_updated && frame_updates.publish(session.frame, &image).await? {
            if let Some((requested, completion)) = scale_awaiting_frame.take() {
                complete_scale(requested, completion);
            }
        }
        if let Some(clipboard) = &clipboard {
            for frame in clipboard.take_messages(&mut stage)? {
                write(&mut framed, &frame).await?;
            }
        }
    }
}

struct InputPath {
    flags: InputFlags,
    user: u16,
    io: u16,
    share: u32,
}

impl InputPath {
    fn encode(
        &self,
        stage: &mut ironrdp_session::ActiveStage,
        image: &mut DecodedImage,
        events: &[FastPathInputEvent],
    ) -> Result<Vec<ActiveStageOutput>, String> {
        if self
            .flags
            .intersects(InputFlags::FASTPATH_INPUT | InputFlags::FASTPATH_INPUT_2)
        {
            let mut output = Vec::new();
            for batch in events.chunks(100) {
                output.extend(
                    stage
                        .process_fastpath_input(image, batch)
                        .map_err(|e| e.to_string())?,
                );
            }
            return Ok(output);
        }

        let events = events
            .iter()
            .filter_map(|event| match *event {
                FastPathInputEvent::KeyboardEvent(flags, code) => {
                    let mut slow = scan_code::KeyboardFlags::empty();
                    slow.set(
                        scan_code::KeyboardFlags::EXTENDED,
                        flags.contains(KeyboardFlags::EXTENDED),
                    );
                    slow.set(
                        scan_code::KeyboardFlags::RELEASE,
                        flags.contains(KeyboardFlags::RELEASE),
                    );
                    slow.set(
                        scan_code::KeyboardFlags::DOWN,
                        !flags.contains(KeyboardFlags::RELEASE),
                    );
                    Some(InputEvent::ScanCode(ScanCodePdu {
                        flags: slow,
                        key_code: u16::from(code),
                    }))
                }
                FastPathInputEvent::UnicodeKeyboardEvent(flags, code) => {
                    let mut slow = unicode::KeyboardFlags::empty();
                    slow.set(
                        unicode::KeyboardFlags::RELEASE,
                        flags.contains(KeyboardFlags::RELEASE),
                    );
                    Some(InputEvent::Unicode(UnicodePdu {
                        flags: slow,
                        unicode_code: code,
                    }))
                }
                FastPathInputEvent::MouseEvent(mouse) => Some(InputEvent::Mouse(mouse)),
                _ => None,
            })
            .collect();
        let mut frame = ironrdp_core::WriteBuf::new();
        encode_share_data(
            self.user,
            self.io,
            self.share,
            ShareDataPdu::Input(InputEventPdu(events)),
            &mut frame,
        )
        .map_err(|e| e.to_string())?;
        Ok(vec![ActiveStageOutput::ResponseFrame(
            frame.filled().to_vec(),
        )])
    }
}

async fn write(wire: &mut Wire, data: &[u8]) -> Result<(), String> {
    timeout(Duration::from_secs(3), wire.write_all(data))
        .await
        .map_err(|_| "RDP write timed out".to_owned())?
        .map_err(|e| e.to_string())
}

fn mouse(x: u16, y: u16, flags: PointerFlags, delta: i16) -> FastPathInputEvent {
    FastPathInputEvent::MouseEvent(MousePdu {
        flags,
        number_of_wheel_rotation_units: delta,
        x_position: x,
        y_position: y,
    })
}

fn batch_input(
    first: DesktopInput,
    commands: &mut mpsc::Receiver<DesktopInput>,
    deferred: &mut Option<DesktopInput>,
    buttons: &mut u8,
) -> Vec<FastPathInputEvent> {
    let is_discrete_text = matches!(first, DesktopInput::Text { .. });
    let mut events = map_input(first, buttons);
    if is_discrete_text {
        return events;
    }
    for _ in 1..16 {
        match commands.try_recv() {
            Ok(
                input @ (DesktopInput::Key { .. }
                | DesktopInput::Pointer { .. }
                | DesktopInput::Scroll { .. }),
            ) => {
                events.extend(map_input(input, buttons));
            }
            Ok(input) => {
                *deferred = Some(input);
                break;
            }
            Err(_) => break,
        }
    }
    events
}

fn map_input(input: DesktopInput, buttons: &mut u8) -> Vec<FastPathInputEvent> {
    match input {
        DesktopInput::Key {
            code,
            extended,
            down,
            ..
        } if code != 0 => {
            let mut flags = KeyboardFlags::empty();
            flags.set(KeyboardFlags::EXTENDED, extended);
            flags.set(KeyboardFlags::RELEASE, !down);
            vec![FastPathInputEvent::KeyboardEvent(flags, code as u8)]
        }
        DesktopInput::Pointer {
            x,
            y,
            buttons: next,
        } => {
            let mut out = Vec::new();
            for (bit, mut flag) in [
                (1, PointerFlags::LEFT_BUTTON),
                (2, PointerFlags::MIDDLE_BUTTON_OR_WHEEL),
                (4, PointerFlags::RIGHT_BUTTON),
            ] {
                if (*buttons ^ next) & bit != 0 {
                    flag.set(PointerFlags::DOWN, next & bit != 0);
                    out.push(mouse(x, y, flag, 0));
                }
            }
            if out.is_empty() {
                out.push(mouse(x, y, PointerFlags::MOVE, 0));
            }
            *buttons = next;
            out
        }
        DesktopInput::Scroll {
            x,
            y,
            delta,
            horizontal,
        } => vec![mouse(
            x,
            y,
            if horizontal {
                PointerFlags::HORIZONTAL_WHEEL
            } else {
                PointerFlags::VERTICAL_WHEEL
            },
            delta,
        )],
        DesktopInput::Text { text } => text
            .encode_utf16()
            .flat_map(|c| {
                [
                    FastPathInputEvent::UnicodeKeyboardEvent(KeyboardFlags::empty(), c),
                    FastPathInputEvent::UnicodeKeyboardEvent(KeyboardFlags::RELEASE, c),
                ]
            })
            .collect(),
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::runtime::WebRuntime;
    use serde_json::json;

    #[test]
    fn input_batch_preserves_button_transitions_and_stops_at_control_commands() {
        let (sender, mut commands) = mpsc::channel(8);
        let pointer = |buttons| DesktopInput::Pointer {
            x: 5,
            y: 8,
            buttons,
        };
        sender.try_send(pointer(0)).unwrap();
        sender
            .try_send(DesktopInput::Resize {
                width: 1280,
                height: 800,
            })
            .unwrap();
        sender.try_send(pointer(0)).unwrap();
        let mut buttons = 0;
        let mut deferred = None;
        let events = batch_input(pointer(1), &mut commands, &mut deferred, &mut buttons);
        assert!(matches!(&events[..], [
            FastPathInputEvent::MouseEvent(down),
            FastPathInputEvent::MouseEvent(up),
        ] if down.flags.contains(PointerFlags::LEFT_BUTTON | PointerFlags::DOWN)
            && up.flags == PointerFlags::LEFT_BUTTON));
        assert!(matches!(deferred, Some(DesktopInput::Resize { .. })));
        assert_eq!(buttons, 0);
        assert!(matches!(
            commands.try_recv(),
            Ok(DesktopInput::Pointer { .. })
        ));
    }

    #[test]
    fn connector_advertises_egfx_and_registers_both_display_channels() {
        let mut connector = client_connector(&json!({}));
        assert!(connector.config.support_dyn_vc_gfx_protocol);
        assert!(connector.config.bitmap.is_none());
        let channels = connector
            .get_static_channel_processor::<DrdynvcClient>()
            .unwrap();
        assert!(channels.has_registered_dvc::<GraphicsPipelineClient>());
        assert!(channels.has_registered_dvc::<DisplayControlClient>());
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
