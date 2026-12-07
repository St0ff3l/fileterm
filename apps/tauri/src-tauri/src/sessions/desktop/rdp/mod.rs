use std::{collections::VecDeque, sync::atomic::Ordering, time::Duration};

use ironrdp_connector::{connection_activation::ConnectionActivationState, ConnectionOutcome};
use ironrdp_displaycontrol::pdu::MonitorLayoutEntry;
use ironrdp_egfx::client::GraphicsPipelineClient;
use ironrdp_graphics::image_processing::PixelFormat;
use ironrdp_session::{image::DecodedImage, ActiveStageBuilder, ActiveStageOutput};
use ironrdp_tokio::{reqwest::ReqwestNetworkClient, FramedWrite};
use tokio::{
    sync::mpsc,
    time::{sleep_until, timeout, Instant},
};

use super::{field, lock_frame, lock_gpu_queue, DesktopInput, Session};

pub(super) mod audio;
mod egfx_passthrough;
mod egfx_wire;
mod frame_updates;
mod h264;
mod handshake;
mod input;
pub(super) mod monitors;
mod rdpdr;

pub(crate) use audio::{lock_audio_queue, SharedAudioQueue};
use egfx_passthrough::EgfxPassthroughClient;
use frame_updates::FrameUpdates;
use h264::{HW_ACCELERATED, HW_UNKNOWN};
use handshake::{codec_label, connection_failure, desktop_scale, negotiate, NegotiatedRdp, Wire};
use input::{batch_input, InputPath};
pub use monitors::LocalMonitorSpec;
pub(crate) use rdpdr::{RdpShareStatus, RdpdrHandle};

pub(super) use handshake::probe;

pub(super) async fn run(
    session: Session<'_>,
    webcodecs_h264: bool,
    commands: &mut mpsc::Receiver<DesktopInput>,
) -> Result<(), String> {
    let clipboard = session
        .clipboard
        .cloned()
        .map(super::clipboard::Clipboard::new);
    let profile_id = field(session.profile, "id");
    let initial_folders = if profile_id.is_empty() {
        Vec::new()
    } else {
        crate::services::rdp_shared_folders::list_for_profile(session.app, profile_id)
            .unwrap_or_default()
    };
    let NegotiatedRdp {
        mut framed,
        connector,
        upgraded,
        key,
        seen_codecs,
        hw_accelerated,
        rdpdr,
    } = negotiate(
        session.app,
        session.profile,
        session.tab_id,
        "main".into(),
        false,
        clipboard.clone(),
        webcodecs_h264.then(|| (session.gpu_queue.clone(), session.frame_ready.clone())),
        Some((session.audio.clone(), session.audio_ready.clone())),
        initial_folders,
    )
    .await?;
    let resize_on_reconnect =
        handshake::uses_compatible_graphics(session.profile, connector.config.enable_tls);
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
    let mut refresh_rect_support = result.refresh_rect_support;
    let mut suppress_output_support = result.suppress_output_support;
    let mut input_path = InputPath {
        flags: result.input_flags,
        user: result.user_channel_id,
        io: result.io_channel_id,
        share: result.share_id,
    };
    lock_frame(session.frame).resize(size.width, size.height)?;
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
    rdpdr.connected();
    if let Ok(mut shares) = session.rdp_shares.lock() {
        *shares = Some(rdpdr.clone());
    }
    // Changes saved during the connection handshake must also reach this session.
    if let Ok(folders) =
        crate::services::rdp_shared_folders::list_for_profile(session.app, profile_id)
    {
        rdpdr.update_folders(folders);
    }
    if resize_on_reconnect {
        crate::services::logging::session(
            session.app,
            "INFO",
            "rdp",
            session.tab_id,
            format!(
                "display-size negotiated={}x{} resize=on-reconnect",
                size.width, size.height
            ),
        );
    }
    session.connected(resize_on_reconnect).await;
    let mut buttons = 0;
    let mut deferred_input = None;
    let mut deferred_responses: VecDeque<Vec<u8>> = VecDeque::new();
    let mut last_input_warning = Instant::now();
    let mut last_egfx_stats = Instant::now();
    let mut window_max_pdu_ms = 0_u128;
    let mut frame_updates = FrameUpdates::default();
    let mut egfx_active = false;
    let mut passthrough_active = false;
    let mut observed_codecs = 0_u16;
    let mut observed_hw = HW_UNKNOWN;
    let mut observed_drops = 0_u64;
    let complete_scale = |requested, completion: tokio::sync::oneshot::Sender<bool>| {
        trace_scale("new-frame-received", requested);
        let _ = completion.send(true);
    };
    loop {
        if !deferred_responses.is_empty() && !lock_gpu_queue(session.gpu_queue).is_backpressured() {
            while let Some(frame) = deferred_responses.pop_front() {
                write(&mut framed, &frame).await?;
            }
        }
        if frame_updates.publish_due(Instant::now(), session.frame, &image)? {
            session.notify_frame();
            if let Some((requested, completion)) = scale_awaiting_frame.take() {
                complete_scale(requested, completion);
            }
        }
        let deadline = frame_updates.deadline();
        let previous_size = (image.width(), image.height());
        let outputs = tokio::select! {
            biased;
            () = async {
                if let Some(deadline) = deadline {
                    sleep_until(deadline).await;
                }
            }, if deadline.is_some() => continue,
            () = session.gpu_drained.notified(), if !deferred_responses.is_empty() => {
                if !lock_gpu_queue(session.gpu_queue).is_backpressured() {
                    while let Some(frame) = deferred_responses.pop_front() {
                        write(&mut framed, &frame).await?;
                    }
                }
                continue;
            }
            received = framed.read_pdu() => {
                let (action, bytes) = match received {
                    Ok(packet) => packet,
                    Err(error)
                        if error.kind() == std::io::ErrorKind::UnexpectedEof && framed.peek().is_empty() =>
                    {
                        return Ok(());
                    }
                    Err(error) => return Err(format!("RDP packet read failed: {error}")),
                };
                let received_at = framed.last_read_at();
                let started = Instant::now();
                let outputs = stage.process(&mut image, action, &bytes, received_at).map_err(|error| {
                    let detail = format!("RDP session update failed: {}", error.report());
                    crate::services::logging::session(session.app, "WARN", "rdp", session.tab_id, &detail);
                    detail
                })?;
                let elapsed = started.elapsed();
                window_max_pdu_ms = window_max_pdu_ms.max(elapsed.as_millis());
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
                        if resize_on_reconnect {
                            let _ = completion.send(false);
                            continue;
                        }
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
                    Some(DesktopInput::SetMonitorLayout {
                        mode,
                        monitors,
                        width,
                        height,
                        completion,
                    }) => {
                        if resize_on_reconnect {
                            let _ = completion.send(false);
                            continue;
                        }
                        let applied = match monitors::build_monitor_layout(
                            &mode,
                            u32::from(width),
                            u32::from(height),
                            scale,
                            &monitors,
                        ) {
                            Ok(layout) => {
                                let fitted = match stage.display_control_capabilities() {
                                    Some(caps) => layout.fit_to_capabilities(&caps).ok(),
                                    None => Some(layout),
                                };
                                match fitted.and_then(|item| stage.encode_monitor_layout(&item)) {
                                    Some(Ok(frame)) => {
                                        write(&mut framed, &frame).await?;
                                        true
                                    }
                                    _ => false,
                                }
                            }
                            Err(_) => false,
                        };
                        let _ = completion.send(applied);
                        continue;
                    }
                    Some(DesktopInput::Resize {
                        width,
                        height,
                        scale: requested_scale,
                    }) => {
                        if resize_on_reconnect {
                            continue;
                        }
                        let (width, height) = MonitorLayoutEntry::adjust_display_size(
                            u32::from(width),
                            u32::from(height),
                        );
                        let effective_scale = requested_scale
                            .filter(|&value| super::valid_rdp_scale(value))
                            .or(scale);
                        match stage.encode_resize(width, height, effective_scale, None) {
                            Some(Ok(frame)) => {
                                crate::services::logging::session(
                                    session.app, "INFO", "rdp", session.tab_id,
                                    format!("display-size requested={width}x{height}"),
                                );
                                write(&mut framed, &frame).await?;
                            }
                            Some(Err(error)) => {
                                crate::services::logging::session(
                                    session.app, "WARN", "rdp", session.tab_id,
                                    format!("display-size request rejected: {}", error.report()),
                                );
                            }
                            None => {}
                        }
                        continue;
                    }
                    Some(DesktopInput::Refresh) => {
                        for frame in stage
                            .request_full_redraw(
                                image.width(),
                                image.height(),
                                refresh_rect_support || !suppress_output_support,
                                suppress_output_support,
                            )
                            .map_err(|e| e.to_string())?
                        {
                            write(&mut framed, &frame).await?;
                        }
                        continue;
                    }
                    Some(DesktopInput::Clipboard { text }) => {
                        if let Some(clipboard) = &clipboard { clipboard.send_text(text); }
                        Vec::new()
                    }
                    Some(DesktopInput::OfferClipboardFiles { paths, completion }) => {
                        let result = match &clipboard {
                            Some(clipboard) => clipboard.send_files(paths),
                            None => Err("Remote clipboard is unavailable".into()),
                        };
                        let _ = completion.send(result);
                        Vec::new()
                    }
                    Some(DesktopInput::DownloadClipboardFile {
                        index,
                        target_path,
                        completion,
                    }) => {
                        match &clipboard {
                            Some(clipboard) => clipboard.start_download(index, target_path, completion),
                            None => {
                                let _ = completion.send(Err("Remote clipboard is unavailable".into()));
                            }
                        }
                        Vec::new()
                    }
                    Some(DesktopInput::ReloadSharedFolders) => {
                        if let Ok(folders) = crate::services::rdp_shared_folders::list_for_profile(session.app, profile_id) {
                            rdpdr.update_folders(folders);
                        }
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

        let mut passthrough_committed = false;
        let mut drops_now = observed_drops;
        if let Some(mut channel) = stage.get_dvc_mut::<EgfxPassthroughClient>() {
            let proc = channel.processor_mut();
            let active_now = proc.is_active();
            if active_now != passthrough_active {
                passthrough_active = active_now;
                if passthrough_active {
                    frame_updates = FrameUpdates::default();
                    last_egfx_stats = Instant::now();
                    let status = match proc.negotiated_capabilities() {
                        Some(caps) => {
                            format!("graphics pipeline EGFX passthrough active ({caps:?})")
                        }
                        None => "graphics pipeline EGFX passthrough active".to_string(),
                    };
                    crate::services::logging::session(
                        session.app,
                        "INFO",
                        "rdp",
                        session.tab_id,
                        status,
                    );
                }
            }
            if let Some((w, h)) = proc.take_output_reset() {
                if image.width() != w || image.height() != h {
                    image = DecodedImage::new(PixelFormat::RgbA32, w, h);
                }
            }
            if proc.take_frame_committed() {
                passthrough_committed = true;
                if let Some((requested, completion)) = scale_awaiting_frame.take() {
                    complete_scale(requested, completion);
                }
            }
            drops_now = proc.dropped_updates();
            if passthrough_active && last_egfx_stats.elapsed() >= Duration::from_secs(5) {
                let elapsed_stats = last_egfx_stats.elapsed().as_secs_f64();
                last_egfx_stats = Instant::now();
                let max_pdu_ms = std::mem::take(&mut window_max_pdu_ms);
                let stats = proc.take_stats();
                if stats.frames > 0 {
                    crate::services::logging::session(
                        session.app,
                        "INFO",
                        "rdp",
                        session.tab_id,
                        format!(
                            "egfx stats server_fps={:.1} frames={} avc420={} avc444_luma={} avc444_aux={} other={} h264_kib_s={:.1} backpressure={} max_pdu_ms={max_pdu_ms}",
                            f64::from(stats.frames) / elapsed_stats,
                            stats.frames,
                            stats.avc420,
                            stats.avc444_luma,
                            stats.avc444_aux,
                            stats.other,
                            (stats.h264_bytes as f64) / 1024.0 / elapsed_stats,
                            stats.backpressure,
                        ),
                    );
                }
            }
        } else if let Some(channel) = stage.get_dvc::<GraphicsPipelineClient>() {
            let proc = channel.processor();
            let negotiated_egfx = proc.is_active();
            if negotiated_egfx != egfx_active {
                egfx_active = negotiated_egfx;
                if egfx_active {
                    frame_updates = FrameUpdates::default();
                }
                let egfx_status = if egfx_active {
                    match proc.negotiated_capabilities() {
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
            drops_now = proc.dropped_updates();
        }
        if drops_now > observed_drops {
            observed_drops = drops_now;
            crate::services::logging::session(
                session.app,
                "WARN",
                "rdp",
                session.tab_id,
                format!("EGFX dropped {drops_now} undecodable surface update(s)"),
            );
        }

        let decoded_size = (image.width(), image.height());
        if !passthrough_active && decoded_size != previous_size {
            // EGFX ResetGraphics can resize the image without DeactivateAll.
            frame_updates.resize(session.frame, decoded_size.0, decoded_size.1)?;
        }

        let codecs_now = seen_codecs.load(Ordering::Relaxed);
        if codecs_now != observed_codecs {
            let newly_seen = codecs_now & !observed_codecs;
            observed_codecs = codecs_now;
            for code in 1..=9_u8 {
                if newly_seen & handshake::codec_bit(code) != 0 {
                    if let Some(label) = codec_label(code) {
                        crate::services::logging::session(
                            session.app,
                            "INFO",
                            "rdp",
                            session.tab_id,
                            format!("graphics pipeline codec={label}"),
                        );
                    }
                }
            }
        }
        let hw_now = hw_accelerated.load(Ordering::Relaxed);
        if hw_now != HW_UNKNOWN && hw_now != observed_hw {
            observed_hw = hw_now;
            crate::services::logging::session(
                session.app,
                "INFO",
                "rdp",
                session.tab_id,
                format!(
                    "graphics pipeline H.264 decoder=VideoToolbox hardware={}",
                    hw_now == HW_ACCELERATED
                ),
            );
        }

        let gpu_backpressured =
            passthrough_committed && lock_gpu_queue(session.gpu_queue).is_backpressured();
        let regions = stage.take_damage_regions();
        let now = Instant::now();
        let has_exact_regions = !regions.is_empty();
        if !passthrough_active {
            for region in regions {
                frame_updates.queue(region, &image, now);
            }
        }
        let mut graphics_updated = false;
        for output in outputs {
            match output {
                ActiveStageOutput::ResponseFrame(frame) => {
                    if gpu_backpressured {
                        deferred_responses.push_back(frame);
                    } else {
                        if !deferred_responses.is_empty()
                            && !lock_gpu_queue(session.gpu_queue).is_backpressured()
                        {
                            while let Some(queued_frame) = deferred_responses.pop_front() {
                                write(&mut framed, &queued_frame).await?;
                            }
                        }
                        write(&mut framed, &frame).await?;
                    }
                }
                ActiveStageOutput::GraphicsUpdate(rect) => {
                    if !passthrough_active && !has_exact_regions {
                        frame_updates.queue(rect, &image, now);
                    }
                    graphics_updated = true;
                }
                ActiveStageOutput::DeactivateAll => {
                    while let Some(queued_frame) = deferred_responses.pop_front() {
                        write(&mut framed, &queued_frame).await?;
                    }
                    if frame_updates.publish(session.frame, &image)? {
                        session.notify_frame();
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
                            .map_err(|error| {
                                format!("RDP desktop reactivation failed: {}", error.report())
                            })?;
                            if let ConnectionActivationState::Finalized {
                                desktop_size,
                                share_id,
                                input_flags,
                                static_channel_chunk_size,
                                enable_server_pointer,
                                pointer_software_rendering,
                                refresh_rect_support: new_refresh_rect_support,
                                suppress_output_support: new_suppress_output_support,
                                ..
                            } = sequence.connection_activation_state()
                            {
                                refresh_rect_support = new_refresh_rect_support;
                                suppress_output_support = new_suppress_output_support;
                                lock_frame(session.frame)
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
        if !passthrough_active
            && egfx_active
            && graphics_updated
            && frame_updates.publish(session.frame, &image)?
        {
            session.notify_frame();
            if let Some((requested, completion)) = scale_awaiting_frame.take() {
                complete_scale(requested, completion);
            }
        }
        if let Some(clipboard) = &clipboard {
            for frame in clipboard.take_messages(&mut stage)? {
                write(&mut framed, &frame).await?;
            }
        }
        for frame in rdpdr.take_messages(&mut stage)? {
            write(&mut framed, &frame).await?;
        }
    }
}

async fn write(wire: &mut Wire, data: &[u8]) -> Result<(), String> {
    timeout(Duration::from_secs(3), wire.write_all(data))
        .await
        .map_err(|_| "RDP write timed out".to_owned())?
        .map_err(|e| e.to_string())
}
