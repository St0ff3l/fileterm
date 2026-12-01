use std::{net::SocketAddr, time::Duration};

use ironrdp_connector::{
    connection_activation::ConnectionActivationState, ClientConnector, Config, ConnectionOutcome,
    Credentials, DesktopSize,
};
use ironrdp_displaycontrol::{client::DisplayControlClient, pdu::MonitorLayoutEntry};
use ironrdp_dvc::DrdynvcClient;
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
use tokio::{sync::mpsc, time::timeout};
use tokio_native_tls::TlsStream;
use x509_cert::{der::Decode, Certificate};

use super::DesktopStream;
use super::{field, DesktopInput, Rect, Session};

type Wire = TokioFramed<TlsStream<DesktopStream>>;

fn config(profile: &Value) -> Config {
    let tls_only = profile.get("rdpTlsOnly").and_then(Value::as_bool) == Some(true);
    let username = field(profile, "username").trim();
    let explicit_domain = field(profile, "rdpDomain").trim();
    let (domain, username) = username
        .split_once('\\')
        .unwrap_or((explicit_domain, username));
    Config {
        desktop_size: DesktopSize {
            width: 1280,
            height: 800,
        },
        monitor_layout: None,
        desktop_scale_factor: 0,
        desktop_physical_size: None,
        desktop_orientation: None,
        device_scale_factor: None,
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
        support_dyn_vc_gfx_protocol: false,
    }
}

async fn negotiate(
    profile: &Value,
    stream: DesktopStream,
    probe: bool,
    clipboard: Option<super::clipboard::Clipboard>,
) -> Result<(Wire, ClientConnector, ironrdp_tokio::Upgraded, Vec<u8>), String> {
    let host = field(profile, "host").trim();
    let config = config(profile);
    // The connector only uses this address for client metadata, not for dialing.
    let client_address = SocketAddr::from(([127, 0, 0, 1], 0));
    let mut connector = ClientConnector::new(config, client_address).with_static_channel(
        DrdynvcClient::new().with_dynamic_channel(DisplayControlClient::new(|_| Ok(Vec::new()))),
    );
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

    let pin: String = field(profile, "rdpFingerprint")
        .chars()
        .filter(|c| !c.is_whitespace() && *c != ':')
        .collect();
    if !pin.is_empty() && (pin.len() != 64 || !pin.bytes().all(|b| b.is_ascii_hexdigit())) {
        return Err("RDP certificate fingerprint must be a SHA-256 hex digest".into());
    }
    // Only an explicit pin or a credential-free identity probe may bypass PKI.
    let tls = native_tls::TlsConnector::builder()
        .danger_accept_invalid_certs(probe || !pin.is_empty())
        .danger_accept_invalid_hostnames(probe || !pin.is_empty())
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
    let fingerprint = format!("{:x}", Sha256::digest(&cert));
    if !pin.is_empty() && !pin.eq_ignore_ascii_case(&fingerprint) {
        return Err(format!(
            "RDP certificate changed. Presented SHA-256: {fingerprint}"
        ));
    }
    if probe && pin.is_empty() {
        return Err(format!(
            "RDP server certificate SHA-256: {fingerprint}. Verify it before adding a pin."
        ));
    }
    let certificate = Certificate::from_der(&cert).map_err(|e| e.to_string())?;
    let public_key = certificate
        .tbs_certificate
        .subject_public_key_info
        .subject_public_key
        .as_bytes()
        .ok_or("RDP server certificate contains an invalid public key")?
        .to_vec();
    let upgraded = ironrdp_tokio::mark_as_upgraded(upgrade, &mut connector);
    Ok((TokioFramed::new(stream), connector, upgraded, public_key))
}

pub(super) async fn probe(profile: &Value, stream: DesktopStream) -> Result<(), String> {
    negotiate(profile, stream, true, None).await.map(|_| ())
}

pub(super) async fn run(
    session: Session<'_>,
    stream: DesktopStream,
    commands: &mut mpsc::Receiver<DesktopInput>,
) -> Result<(), String> {
    let clipboard = session
        .clipboard
        .cloned()
        .map(super::clipboard::Clipboard::new);
    let (mut framed, result) = timeout(Duration::from_secs(30), async {
        let (mut framed, connector, upgraded, key) =
            negotiate(session.profile, stream, false, clipboard.clone()).await?;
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
        .map_err(|e| format!("RDP authentication or activation failed: {e}"))?;
        let ConnectionOutcome::Connected(result) = result else {
            return Err("RDP server redirection is unsupported".to_string());
        };
        Ok((framed, result))
    })
    .await
    .map_err(|_| "RDP connection timed out".to_string())??;

    let size = result.desktop_size;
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
    loop {
        let outputs = tokio::select! {
            received = framed.read_pdu() => {
                let (action, bytes) = received.map_err(|e| e.to_string())?;
                stage.process(&mut image, action, &bytes, None).map_err(|e| e.to_string())?
            }
            cmd = commands.recv() => {
                match cmd {
                    Some(DesktopInput::Resize { width, height }) => {
                        let (width, height) = MonitorLayoutEntry::adjust_display_size(u32::from(width), u32::from(height));
                        if let Some(frame) = stage.encode_resize(width, height, None, None) {
                            write(&mut framed, &frame.map_err(|e| e.to_string())?).await?;
                        }
                        continue;
                    }
                    Some(DesktopInput::Clipboard { text }) => {
                        if let Some(clipboard) = &clipboard { clipboard.send_text(text); }
                        Vec::new()
                    }
                    Some(input) => {
                        let events = map_input(input, &mut buttons);
                        if events.is_empty() { continue; }
                        input_path.encode(&mut stage, &mut image, &events)?
                    }
                    None => return Ok(()),
                }
            }
        };
        for output in outputs {
            match output {
                ActiveStageOutput::ResponseFrame(frame) => write(&mut framed, &frame).await?,
                ActiveStageOutput::GraphicsUpdate(r) => {
                    let rect = Rect {
                        x: r.left,
                        y: r.top,
                        w: r.right.saturating_sub(r.left).saturating_add(1),
                        h: r.bottom.saturating_sub(r.top).saturating_add(1),
                    };
                    if r.right < image.width()
                        && r.bottom < image.height()
                        && r.left <= r.right
                        && r.top <= r.bottom
                    {
                        session.frame.lock().await.patch(
                            rect,
                            image.data_for_rect(&r),
                            image.stride(),
                        )?;
                    }
                }
                ActiveStageOutput::DeactivateAll => {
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
                                enable_server_pointer,
                                pointer_software_rendering,
                                ..
                            } = sequence.connection_activation_state()
                            {
                                session
                                    .frame
                                    .lock()
                                    .await
                                    .resize(desktop_size.width, desktop_size.height)?;
                                image = DecodedImage::new(
                                    PixelFormat::RgbA32,
                                    desktop_size.width,
                                    desktop_size.height,
                                );
                                if !stage.reactivate(
                                    sequence.io_channel_id(),
                                    sequence.user_channel_id(),
                                    share_id,
                                    enable_server_pointer,
                                    pointer_software_rendering,
                                    stage.static_channel_chunk_size(),
                                ) {
                                    return Err("RDP reactivation failed".into());
                                }
                                input_path = InputPath {
                                    flags: input_flags,
                                    user: sequence.user_channel_id(),
                                    io: sequence.io_channel_id(),
                                    share: share_id,
                                };
                                return Ok::<(), String>(());
                            }
                        }
                    })
                    .await
                    .map_err(|_| "RDP reactivation timed out".to_owned())??;
                }
                ActiveStageOutput::Terminate(_) => return Ok(()),
                _ => {}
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
