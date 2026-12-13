use std::{
    future::Future,
    io::{self, Cursor},
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use tokio::{
    io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, ReadBuf},
    sync::mpsc,
    time::{sleep_until, timeout, Instant},
};
use vnc::{PixelFormat, VncClient, VncConnector, VncEncoding, VncEvent, VncVersion, X11Event};

use super::DesktopStream;
use super::{field, lock_frame, DesktopInput, Frame, Rect, Session, Surface};

const MIN_REFRESH_INTERVAL: Duration = Duration::from_millis(16);
const MAX_JPEG_SCRATCH_BYTES: usize = 4 * 1024 * 1024;
const TIGHT_JPEG_QUALITY_7: i32 = -25;
const TIGHT_COMPRESS_LEVEL_1: i32 = -255;

const VNC_ENCODINGS: &[VncEncoding] = &[
    VncEncoding::Tight,
    VncEncoding::Zrle,
    VncEncoding::Trle,
    VncEncoding::CopyRect,
    VncEncoding::Raw,
    VncEncoding::DesktopSizePseudo,
    VncEncoding::ExtendedDesktopSizePseudo,
    VncEncoding::LastRectPseudo,
];

fn build_set_encodings(encodings: &[VncEncoding], extra: &[i32]) -> Vec<u8> {
    let total = encodings.len() + extra.len();
    let mut payload = Vec::with_capacity(4 + total * 4);
    payload.extend_from_slice(&[2, 0]);
    payload.extend_from_slice(&(total as u16).to_be_bytes());
    for &encoding in encodings {
        payload.extend_from_slice(&u32::from(encoding).to_be_bytes());
    }
    for &pseudo in extra {
        payload.extend_from_slice(&(pseudo as u32).to_be_bytes());
    }
    payload
}

pub(super) async fn probe(mut stream: DesktopStream) -> Result<(), String> {
    let mut banner = [0; 12];
    stream
        .read_exact(&mut banner)
        .await
        .map_err(|error| error.to_string())?;
    if &banner[..4] != b"RFB " || banner[11] != b'\n' {
        return Err("The server did not send an RFB banner".into());
    }
    Ok(())
}

pub(super) async fn run(
    session: Session<'_>,
    stream: DesktopStream,
    commands: &mut mpsc::Receiver<DesktopInput>,
) -> Result<(), String> {
    let password = field(session.profile, "password").to_owned();
    let client = timeout(Duration::from_secs(30), connect(stream, password))
        .await
        .map_err(|_| "VNC handshake timed out".to_string())??;

    session.connected(false).await;
    let result = pump(&session, &client, commands).await;
    let _ = client.close().await;
    result
}

async fn connect<S>(stream: S, password: String) -> Result<VncClient, String>
where
    S: AsyncRead + AsyncWrite + Unpin + Send + Sync + 'static,
{
    if password.len() > 8 {
        return Err("Classic VNC passwords are limited to eight bytes".into());
    }
    let stream = select_auth(stream, !password.is_empty()).await?;
    let mut connector = VncConnector::new(stream)
        .set_auth_method(async move { Ok(password) })
        .allow_shared(true)
        .set_pixel_format(PixelFormat::rgba());
    for &encoding in VNC_ENCODINGS {
        connector = connector.add_encoding(encoding);
    }
    connector
        .build()
        .map_err(|error| error.to_string())?
        .try_start()
        .await
        .and_then(|state| state.finish())
        .map_err(|error| format!("VNC negotiation failed: {error}"))
}

// vnc-rs prefers None when a server also offers VNC Authentication. Replay
// the selected security type so the connector can only use the profile's mode.
async fn select_auth<S>(mut stream: S, password: bool) -> Result<SelectedAuth<S>, String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut banner = [0; 12];
    stream
        .read_exact(&mut banner)
        .await
        .map_err(|error| error.to_string())?;
    if &banner[..4] != b"RFB " || banner[11] != b'\n' {
        return Err("The server did not send an RFB banner".into());
    }
    let version = VncVersion::from(banner);
    let response: &[u8; 12] = version.into();
    stream
        .write_all(response)
        .await
        .map_err(|error| error.to_string())?;
    let selected = if password { 2 } else { 1 };
    let mut replay = banner.to_vec();
    let offered = if version == VncVersion::RFB33 {
        let security = stream.read_u32().await.map_err(|error| error.to_string())?;
        replay.extend_from_slice(&security.to_be_bytes());
        security == u32::from(selected)
    } else {
        let count = stream.read_u8().await.map_err(|error| error.to_string())?;
        let mut security = vec![0; usize::from(count)];
        stream
            .read_exact(&mut security)
            .await
            .map_err(|error| error.to_string())?;
        replay.extend_from_slice(&[1, selected]);
        security.contains(&selected)
    };
    if !offered {
        return Err(if password {
            "Server did not offer classic VNC password authentication"
        } else {
            "VNC server requires authentication or an unsupported security method"
        }
        .into());
    }
    Ok(SelectedAuth {
        stream,
        replay: Cursor::new(replay),
        version_bytes: response.len(),
        expected_encodings: build_set_encodings(VNC_ENCODINGS, &[]),
        patched_encodings: build_set_encodings(
            VNC_ENCODINGS,
            &[TIGHT_JPEG_QUALITY_7, TIGHT_COMPRESS_LEVEL_1],
        ),
        patched_pos: 0,
        encodings_patched: false,
    })
}

struct SelectedAuth<S> {
    stream: S,
    replay: Cursor<Vec<u8>>,
    version_bytes: usize,
    expected_encodings: Vec<u8>,
    patched_encodings: Vec<u8>,
    patched_pos: usize,
    encodings_patched: bool,
}

impl<S: AsyncRead + Unpin> AsyncRead for SelectedAuth<S> {
    fn poll_read(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &mut ReadBuf<'_>,
    ) -> Poll<io::Result<()>> {
        if self.replay.position() < self.replay.get_ref().len() as u64 {
            return Pin::new(&mut self.replay).poll_read(cx, buffer);
        }
        Pin::new(&mut self.stream).poll_read(cx, buffer)
    }
}

impl<S: AsyncWrite + Unpin> AsyncWrite for SelectedAuth<S> {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buffer: &[u8],
    ) -> Poll<io::Result<usize>> {
        if self.version_bytes > 0 {
            let len = self.version_bytes.min(buffer.len());
            self.version_bytes -= len;
            return Poll::Ready(Ok(len));
        }
        if !self.encodings_patched && buffer == self.expected_encodings.as_slice() {
            while self.patched_pos < self.patched_encodings.len() {
                let this = &mut *self;
                let remaining = &this.patched_encodings[this.patched_pos..];
                match Pin::new(&mut this.stream).poll_write(cx, remaining) {
                    Poll::Ready(Ok(0)) => {
                        return Poll::Ready(Err(io::Error::new(
                            io::ErrorKind::WriteZero,
                            "failed to write patched VNC SetEncodings",
                        )));
                    }
                    Poll::Ready(Ok(written)) => {
                        this.patched_pos += written;
                    }
                    Poll::Ready(Err(err)) => return Poll::Ready(Err(err)),
                    Poll::Pending => return Poll::Pending,
                }
            }
            self.encodings_patched = true;
            let expected_len = buffer.len();
            self.expected_encodings = Vec::new();
            self.patched_encodings = Vec::new();
            return Poll::Ready(Ok(expected_len));
        }
        Pin::new(&mut self.stream).poll_write(cx, buffer)
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_flush(cx)
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<io::Result<()>> {
        Pin::new(&mut self.stream).poll_shutdown(cx)
    }
}

async fn pump(
    session: &Session<'_>,
    client: &VncClient,
    commands: &mut mpsc::Receiver<DesktopInput>,
) -> Result<(), String> {
    let mut buttons = 0;
    let mut deferred_input = None;
    let mut framebuffer = VncFramebuffer::default();
    // The connector sends the initial full request. Incremental requests can
    // remain outstanding while the desktop is idle.
    let mut refresh_due = false;
    let mut last_refresh_sent = Instant::now();
    type ResizeRequest<'a> = Pin<Box<dyn Future<Output = ()> + Send + 'a>>;
    let mut resize: Option<ResizeRequest<'_>> = None;
    loop {
        tokio::select! {
            // The resize request completes while the event branch consumes server updates.
            _ = std::future::poll_fn(|cx| match &mut resize {
                Some(request) => Pin::as_mut(request).poll(cx),
                None => Poll::Pending,
            }) => {
                resize = None;
            }
            event = client.recv_event() => {
                let mut event = event.map_err(|error| error.to_string())?;
                for index in 0..64 {
                    match event {
                        VncEvent::FramebufferUpdateEnd => {
                            if framebuffer.publish(session.frame)? {
                                session.notify_frame();
                            }
                            refresh_due = true;
                        }
                        VncEvent::Text(text) if text.len() <= super::clipboard::LIMIT => {
                            if let Some(clipboard) = session.clipboard {
                                if let Ok(mut snapshot) = clipboard.lock() {
                                    snapshot.text = Some(text);
                                    snapshot.version = snapshot.version.saturating_add(1);
                                }
                            }
                        }
                        VncEvent::Error(error) => return Err(error),
                        other => framebuffer.stage(other)?,
                    }
                    if index == 63 {
                        break;
                    }
                    let Some(next) = client.poll_event().await.map_err(|error| error.to_string())? else {
                        break;
                    };
                    event = next;
                }
            }
            () = sleep_until(last_refresh_sent + MIN_REFRESH_INTERVAL), if refresh_due => {
                input(client, X11Event::Refresh).await?;
                refresh_due = false;
                last_refresh_sent = Instant::now();
            }
            command = async {
                match deferred_input.take() {
                    Some(cmd) => Some(cmd),
                    None => commands.recv().await,
                }
            } => match command {
                Some(DesktopInput::Clipboard { text }) if session.clipboard.is_some() => {
                    input(client, X11Event::CopyText(text)).await?;
                }
                Some(DesktopInput::SetMonitorLayout { completion, .. }) => {
                    let _ = completion.send(false);
                }
                Some(DesktopInput::OfferClipboardFiles { completion, .. }) => {
                    let _ = completion.send(Err("Clipboard file transfer requires RDP".into()));
                }
                Some(DesktopInput::DownloadClipboardFile { completion, .. }) => {
                    let _ = completion.send(Err("Clipboard file transfer requires RDP".into()));
                }
                Some(DesktopInput::ReloadSharedFolders) => {}
                Some(DesktopInput::Resize { width, height, .. }) if resize.is_none() => {
                    resize = Some(Box::pin(async move {
                        let applied = client.resize_desktop(width, height).await.is_ok();
                        crate::services::logging::session(
                            session.app, "INFO", "vnc", session.tab_id,
                            format!("display-size requested={width}x{height} applied={applied}"),
                        );
                    }));
                }
                Some(first) => {
                    let events = batch_vnc_input(first, commands, &mut deferred_input, &mut buttons);
                    for event in events {
                        input(client, event).await?;
                    }
                }
                None => return Ok(()),
            }
        }
    }
}

#[derive(Default)]
struct VncFramebuffer {
    staged: Frame,
    resized: bool,
    jpeg_scratch: Vec<u8>,
}

impl VncFramebuffer {
    fn resize(&mut self, width: u16, height: u16) -> Result<(), String> {
        self.resized |= self.staged.dimensions() != (width, height);
        self.staged.resize(width, height)
    }

    fn stage(&mut self, event: VncEvent) -> Result<(), String> {
        match event {
            VncEvent::SetResolution(size) => self.resize(size.width, size.height)?,
            VncEvent::DesktopUpdate(update) => {
                if let Some(layout) = update.layout {
                    self.resize(layout.width, layout.height)?;
                }
            }
            VncEvent::RawImage(region, pixels) => {
                self.staged
                    .patch(rect(region), &pixels, usize::from(region.width) * 4)?;
            }
            VncEvent::Copy(dst, src) => self.staged.copy(rect(dst), rect(src))?,
            VncEvent::JpegImage(region, bytes) => {
                let needed = decode_jpeg_into(region, &bytes, &mut self.jpeg_scratch)?;
                self.staged.patch(
                    rect(region),
                    &self.jpeg_scratch[..needed],
                    usize::from(region.width) * 4,
                )?;
            }
            _ => {}
        }
        Ok(())
    }

    fn publish(&mut self, surface: &Surface) -> Result<bool, String> {
        if self.jpeg_scratch.capacity() > MAX_JPEG_SCRATCH_BYTES {
            self.jpeg_scratch.clear();
            self.jpeg_scratch.shrink_to(MAX_JPEG_SCRATCH_BYTES);
        }
        if !self.staged.has_pending_packet(false) {
            // A resize announcement can arrive alone. Keep the old frame until
            // the server sends pixels in the new geometry.
            return Ok(false);
        }
        self.staged
            .publish_to(&mut lock_frame(surface), self.resized)?;
        self.resized = false;
        Ok(true)
    }
}

fn batch_vnc_input(
    first: DesktopInput,
    commands: &mut mpsc::Receiver<DesktopInput>,
    deferred: &mut Option<DesktopInput>,
    buttons: &mut u8,
) -> Vec<X11Event> {
    let is_discrete_text = matches!(first, DesktopInput::Text { .. });
    let mut events = map_vnc_input(first, buttons);
    if is_discrete_text {
        return events;
    }
    for _ in 1..64 {
        match commands.try_recv() {
            Ok(
                next @ (DesktopInput::Key { .. }
                | DesktopInput::Pointer { .. }
                | DesktopInput::Scroll { .. }),
            ) => {
                let mut mapped = map_vnc_input(next, buttons);
                if let (Some(X11Event::PointerEvent(prev)), [X11Event::PointerEvent(curr)]) =
                    (events.last_mut(), mapped.as_slice())
                {
                    if prev.bottons == curr.bottons {
                        prev.position_x = curr.position_x;
                        prev.position_y = curr.position_y;
                        continue;
                    }
                }
                events.append(&mut mapped);
            }
            Ok(control) => {
                *deferred = Some(control);
                break;
            }
            Err(_) => break,
        }
    }
    events
}

fn map_vnc_input(command: DesktopInput, buttons: &mut u8) -> Vec<X11Event> {
    match command {
        DesktopInput::Key { keysym, down, .. } if keysym != 0 => {
            vec![X11Event::KeyEvent((keysym, down).into())]
        }
        DesktopInput::Pointer {
            x,
            y,
            buttons: next,
        } => {
            *buttons = next;
            vec![X11Event::PointerEvent((x, y, next).into())]
        }
        DesktopInput::Scroll {
            x,
            y,
            delta,
            horizontal,
        } => {
            let bit = match (horizontal, delta > 0) {
                (false, true) => 8,
                (false, false) => 16,
                (true, true) => 32,
                (true, false) => 64,
            };
            vec![
                X11Event::PointerEvent((x, y, *buttons | bit).into()),
                X11Event::PointerEvent((x, y, *buttons).into()),
            ]
        }
        DesktopInput::Text { text } => text
            .chars()
            .flat_map(|c| {
                let value = u32::from(c);
                let key = if c == '\n' {
                    0xff0d
                } else if value > 255 {
                    0x01000000 | value
                } else {
                    value
                };
                [
                    X11Event::KeyEvent((key, true).into()),
                    X11Event::KeyEvent((key, false).into()),
                ]
            })
            .collect(),
        _ => Vec::new(),
    }
}

async fn input(client: &VncClient, event: X11Event) -> Result<(), String> {
    timeout(Duration::from_secs(3), client.input(event))
        .await
        .map_err(|_| "VNC input timed out".to_string())?
        .map_err(|e| e.to_string())
}

fn rect(r: vnc::Rect) -> Rect {
    Rect {
        x: r.x,
        y: r.y,
        w: r.width,
        h: r.height,
    }
}

fn decode_jpeg_into(rect: vnc::Rect, bytes: &[u8], scratch: &mut Vec<u8>) -> Result<usize, String> {
    use zune_core::{bytestream::ZCursor, colorspace::ColorSpace, options::DecoderOptions};
    let options = DecoderOptions::default().jpeg_set_out_colorspace(ColorSpace::RGBA);
    let mut decoder = zune_jpeg::JpegDecoder::new_with_options(ZCursor::new(bytes), options);
    decoder.decode_headers().map_err(|e| e.to_string())?;
    let info = decoder.info().ok_or("VNC JPEG has no dimensions")?;
    if info.width != rect.width || info.height != rect.height {
        return Err("VNC JPEG dimensions do not match the rectangle".into());
    }
    let needed = decoder
        .output_buffer_size()
        .ok_or("VNC JPEG output buffer size overflow")?;
    if scratch.len() < needed {
        scratch.resize(needed, 0);
    }
    decoder
        .decode_into(&mut scratch[..needed])
        .map_err(|e| e.to_string())?;
    Ok(needed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn negotiates_rfb_and_exchanges_pixels_and_input() {
        let (client, mut server) = tokio::io::duplex(4096);
        let (received, acknowledge) = tokio::sync::oneshot::channel();
        let fixture = async {
            server.write_all(b"RFB 003.008\n").await.unwrap();
            let mut version = [0; 12];
            server.read_exact(&mut version).await.unwrap();
            assert_eq!(&version, b"RFB 003.008\n");
            // Unauthenticated access is listed first. The saved password
            // must make FileTerm choose security type 2.
            server.write_all(&[2, 1, 2]).await.unwrap();
            assert_eq!(server.read_u8().await.unwrap(), 2);
            let mut answer = [0; 16];
            server.write_all(&[7; 16]).await.unwrap();
            server.read_exact(&mut answer).await.unwrap();
            assert_ne!(answer, [7; 16]);
            server.write_u32(0).await.unwrap();
            assert_eq!(server.read_u8().await.unwrap(), 1);
            server.write_u16(2).await.unwrap();
            server.write_u16(1).await.unwrap();
            server
                .write_all(&Vec::<u8>::from(PixelFormat::rgba()))
                .await
                .unwrap();
            server.write_u32(0).await.unwrap();
            let mut format = [0; 20];
            server.read_exact(&mut format).await.unwrap();
            assert_eq!(format[0], 0);
            assert_eq!(server.read_u16().await.unwrap(), 0x0200);
            let encodings = server.read_u16().await.unwrap();
            assert_eq!(usize::from(encodings), VNC_ENCODINGS.len() + 2);
            let mut negotiated_encodings = Vec::with_capacity(usize::from(encodings));
            for _ in 0..encodings {
                negotiated_encodings.push(server.read_i32().await.unwrap());
            }
            assert!(negotiated_encodings.contains(&TIGHT_JPEG_QUALITY_7));
            assert!(negotiated_encodings.contains(&TIGHT_COMPRESS_LEVEL_1));
            let mut request = [0; 10];
            server.read_exact(&mut request).await.unwrap();
            assert_eq!(request[0], 3);
            server
                .write_all(&[
                    0, 0, 0, 1, 0, 0, 0, 0, 0, 2, 0, 1, 0, 0, 0, 0, 1, 2, 3, 0, 4, 5, 6, 0,
                ])
                .await
                .unwrap();
            let mut key = [0; 8];
            server.read_exact(&mut key).await.unwrap();
            assert_eq!(key, [4, 1, 0, 0, 0, 0, 0, 97]);
            received.send(()).unwrap();
        };

        let fileterm = async {
            let client = connect(client, "secret".into()).await.unwrap();
            loop {
                if let VncEvent::RawImage(rect, rgba) = client.recv_event().await.unwrap() {
                    assert_eq!((rect.width, rect.height), (2, 1));
                    assert_eq!(&rgba[..3], [1, 2, 3]);
                    assert_eq!(&rgba[4..7], [4, 5, 6]);
                    break;
                }
            }
            input(&client, X11Event::KeyEvent((97, true).into()))
                .await
                .unwrap();
            acknowledge.await.unwrap();
        };

        timeout(Duration::from_secs(5), async {
            tokio::join!(fixture, fileterm)
        })
        .await
        .unwrap();
    }

    #[tokio::test]
    async fn fragmented_updates_leave_the_previous_frame_readable_until_the_boundary() {
        for last_rect in [false, true] {
            let (stream, mut server) = tokio::io::duplex(4096);
            let (resume, paused) = tokio::sync::oneshot::channel();
            let fixture = async {
                server.write_all(b"RFB 003.008\n").await.unwrap();
                server.read_exact(&mut [0; 12]).await.unwrap();
                server.write_all(&[1, 1]).await.unwrap();
                assert_eq!(server.read_u8().await.unwrap(), 1);
                server.write_u32(0).await.unwrap();
                assert_eq!(server.read_u8().await.unwrap(), 1);
                server.write_u16(1).await.unwrap();
                server.write_u16(2).await.unwrap();
                server
                    .write_all(&Vec::<u8>::from(PixelFormat::rgba()))
                    .await
                    .unwrap();
                server.write_u32(0).await.unwrap();
                server.read_exact(&mut [0; 22]).await.unwrap();
                let encodings = usize::from(server.read_u16().await.unwrap());
                server
                    .read_exact(&mut vec![0; encodings * 4])
                    .await
                    .unwrap();
                server.read_exact(&mut [0; 10]).await.unwrap();

                let rect = |y: u16, height: u16, encoding: i32| {
                    let mut header = Vec::new();
                    for value in [0, y, 1, height] {
                        header.extend(value.to_be_bytes());
                    }
                    header.extend(encoding.to_be_bytes());
                    header
                };
                server.write_all(&[0, 0, 0, 1]).await.unwrap();
                server.write_all(&rect(0, 2, 0)).await.unwrap();
                server.write_all(&[1, 2, 3, 0].repeat(2)).await.unwrap();
                server
                    .write_all(&[
                        0,
                        0,
                        if last_rect { 255 } else { 0 },
                        if last_rect { 255 } else { 2 },
                    ])
                    .await
                    .unwrap();
                server.write_all(&rect(0, 1, 0)).await.unwrap();
                server.write_all(&[4, 5, 6, 0]).await.unwrap();
                paused.await.unwrap();
                server.write_all(&rect(1, 1, 1)).await.unwrap();
                server.write_all(&[0; 4]).await.unwrap();
                if last_rect {
                    server.write_all(&[0; 8]).await.unwrap();
                    server.write_i32(-224).await.unwrap();
                }
            };
            let fileterm = async {
                let client = connect(stream, String::new()).await.unwrap();
                let mut framebuffer = VncFramebuffer::default();
                let surface = Surface::default();
                framebuffer
                    .stage(client.recv_event().await.unwrap())
                    .unwrap();
                framebuffer
                    .stage(client.recv_event().await.unwrap())
                    .unwrap();
                assert!(matches!(
                    client.recv_event().await.unwrap(),
                    VncEvent::FramebufferUpdateEnd
                ));
                assert!(framebuffer.publish(&surface).unwrap());
                let previous = lock_frame(&surface).packet(42, true);
                assert_eq!(&previous[20..], [1, 2, 3, 0].repeat(2));

                let top = client.recv_event().await.unwrap();
                assert!(matches!(top, VncEvent::RawImage(..)));
                framebuffer.stage(top).unwrap();
                tokio::time::sleep(Duration::from_millis(25)).await;
                assert!(client.poll_event().await.unwrap().is_none());
                assert!(lock_frame(&surface).packet(42, false).is_empty());
                assert_eq!(lock_frame(&surface).packet(42, true), previous);
                resume.send(()).unwrap();

                let bottom = client.recv_event().await.unwrap();
                assert!(matches!(bottom, VncEvent::Copy(..)));
                framebuffer.stage(bottom).unwrap();
                assert!(matches!(
                    client.recv_event().await.unwrap(),
                    VncEvent::FramebufferUpdateEnd
                ));
                assert!(framebuffer.publish(&surface).unwrap());
                assert_eq!(
                    &lock_frame(&surface).packet(42, false)[20..],
                    [4, 5, 6, 0].repeat(2)
                );
                assert!(!framebuffer.publish(&surface).unwrap());
            };
            timeout(Duration::from_secs(5), async {
                tokio::join!(fixture, fileterm)
            })
            .await
            .unwrap();
        }
    }

    #[test]
    fn resize_without_pixels_preserves_the_last_committed_frame() {
        let mut framebuffer = VncFramebuffer::default();
        let surface = Surface::default();
        let pixel = vnc::Rect {
            x: 0,
            y: 0,
            width: 1,
            height: 1,
        };
        framebuffer.resize(1, 1).unwrap();
        framebuffer
            .stage(VncEvent::RawImage(pixel, vec![1, 2, 3, 0]))
            .unwrap();
        assert!(framebuffer.publish(&surface).unwrap());
        let original = lock_frame(&surface).packet(42, true);

        framebuffer.resize(2, 1).unwrap();
        assert!(!framebuffer.publish(&surface).unwrap());
        assert_eq!(lock_frame(&surface).packet(42, true), original);

        framebuffer
            .stage(VncEvent::RawImage(pixel, vec![4, 5, 6, 0]))
            .unwrap();
        assert!(framebuffer.publish(&surface).unwrap());
        let resized = lock_frame(&surface).packet(42, false);
        assert_eq!(&resized[4..8], &[2, 0, 1, 0]);
        assert_eq!(&resized[20..], &[4, 5, 6, 0, 0, 0, 0, 0]);
    }

    #[tokio::test]
    async fn rejects_an_offered_mode_when_it_does_not_match_the_profile() {
        let (client, mut server) = tokio::io::duplex(64);
        let fixture = async {
            server.write_all(b"RFB 003.008\n").await.unwrap();
            server.read_exact(&mut [0; 12]).await.unwrap();
            server.write_all(&[1, 1]).await.unwrap();
            assert_eq!(
                server.read_u8().await.unwrap_err().kind(),
                io::ErrorKind::UnexpectedEof
            );
        };
        let fileterm = async {
            let result = connect(client, "secret".into()).await;
            assert!(matches!(result, Err(error) if error.contains("did not offer")));
        };
        timeout(Duration::from_secs(2), async {
            tokio::join!(fixture, fileterm)
        })
        .await
        .unwrap();
    }

    #[test]
    fn vnc_input_batch_coalesces_pointer_motion_and_defers_control_commands() {
        let (sender, mut commands) = mpsc::channel(8);
        let pointer = |x, y, buttons| DesktopInput::Pointer { x, y, buttons };
        sender.try_send(pointer(15, 20, 0)).unwrap();
        sender.try_send(pointer(30, 40, 0)).unwrap();
        sender.try_send(pointer(30, 40, 1)).unwrap();
        sender
            .try_send(DesktopInput::Resize {
                width: 1280,
                height: 800,
                scale: None,
            })
            .unwrap();
        sender.try_send(pointer(50, 60, 1)).unwrap();

        let mut buttons = 0;
        let mut deferred = None;
        let events = batch_vnc_input(
            pointer(10, 10, 0),
            &mut commands,
            &mut deferred,
            &mut buttons,
        );
        assert!(matches!(
            &events[..],
            [
                X11Event::PointerEvent(move_evt),
                X11Event::PointerEvent(down_evt),
            ] if move_evt.position_x == 30
                && move_evt.position_y == 40
                && move_evt.bottons == 0
                && down_evt.bottons == 1
        ));
        assert!(matches!(deferred, Some(DesktopInput::Resize { .. })));
        assert_eq!(buttons, 1);
        assert!(matches!(
            commands.try_recv(),
            Ok(DesktopInput::Pointer {
                x: 50,
                y: 60,
                buttons: 1
            })
        ));
    }
}
