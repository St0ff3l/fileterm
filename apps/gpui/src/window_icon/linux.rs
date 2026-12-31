use gpui_kit::{App, Window};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use x11rb::{
    connection::RequestConnection,
    protocol::xproto::{AtomEnum, ConnectionExt, PropMode},
    wrapper::ConnectionExt as _,
};

pub(crate) fn app_id(compositor: &str) -> &'static str {
    match compositor {
        "X11" => "fileterm-gpui",
        _ => "com.fileterm.gpui",
    }
}

pub(crate) fn xid(w: &Window) -> Option<u32> {
    match HasWindowHandle::window_handle(w).ok()?.as_raw() {
        RawWindowHandle::Xcb(handle) => Some(handle.window.get()),
        _ => None,
    }
}

fn property(index: usize) -> image::ImageResult<Vec<u32>> {
    let rgba = image::load_from_memory(super::ICONS[index].1)?.into_rgba8();
    let mut data = Vec::with_capacity(2 + rgba.len() / 4);
    data.extend([rgba.width(), rgba.height()]);
    data.extend(rgba.pixels().map(|pixel| {
        let [r, g, b, a] = pixel.0;
        u32::from_be_bytes([a, r, g, b])
    }));
    Ok(data)
}

fn apply(id: u32, data: &[u32]) -> Result<(), Box<dyn std::error::Error>> {
    let (conn, _) = x11rb::connect(None)?;
    let atom = conn.intern_atom(false, b"_NET_WM_ICON")?.reply()?.atom;
    // The 1024px master exceeds the standard X11 request limit without BIG-REQUESTS.
    let words = (conn.maximum_request_bytes() - 28) / 4;
    for (i, chunk) in data.chunks(words).enumerate() {
        let mode = if i == 0 {
            PropMode::REPLACE
        } else {
            PropMode::APPEND
        };
        conn.change_property32(mode, id, atom, AtomEnum::CARDINAL, chunk)?
            .check()?;
    }
    Ok(())
}

pub fn sync(value: &serde_json::Value, w: &mut Window, cx: &mut App) {
    let Some(id) = xid(w) else { return };
    let index = super::index(value);
    let state = w.use_state(cx, |_, _| None);
    if *state.read(cx) == Some(index) {
        return;
    }
    state.update(cx, |s, _| *s = Some(index));
    let window = Window::window_handle(w);
    let decode = cx
        .background_executor()
        .spawn(async move { property(index) });
    cx.spawn(async move |cx| {
        let decoded = decode.await;
        let _ = window.update(cx, |_, w, cx| {
            if *state.read(cx) != Some(index) || xid(w) != Some(id) {
                return;
            }
            match decoded {
                Ok(data) => {
                    if let Err(e) = apply(id, &data) {
                        eprintln!("FileTerm X11 window icon: {e}");
                    }
                }
                Err(e) => eprintln!("FileTerm window icon: {e}"),
            }
        });
    })
    .detach();
}

#[test]
fn linux_icons_match_master_assets() {
    assert_eq!(app_id("Wayland"), "com.fileterm.gpui");
    assert_eq!(super::index(&serde_json::json!("unknown")), 0);
    for (i, (key, _)) in super::ICONS.iter().enumerate() {
        assert_eq!(super::index(&serde_json::json!(key)), i);
        let data = property(i).unwrap();
        assert_eq!(&data[..2], &[1024, 1024]);
        assert_eq!(data.len(), 2 + 1024 * 1024);
        assert!(data[2..].iter().any(|pixel| pixel >> 24 == 255));
        let tray = image::load_from_memory(super::TRAY[i]).unwrap();
        assert_eq!((tray.width(), tray.height()), (32, 32));
    }
}

fn packaged_executable<'a>(
    current: &'a std::path::Path,
    appdir: Option<&std::path::Path>,
    appimage: Option<&'a std::path::Path>,
) -> Option<&'a std::path::Path> {
    if matches!(
        current.to_str(),
        Some(
            "/usr/bin/fileterm-gpui"
                | "/usr/lib/fileterm-gpui/fileterm-gpui"
                | "/usr/lib/fileterm-gpui/runtime/fileterm-gpui"
                | "/opt/FileTerm GPUI/fileterm-gpui"
        )
    ) {
        return Some(current);
    }
    // APPIMAGE can be inherited from an unrelated parent process.
    let root = appdir?;
    let image = appimage?;
    (root.is_absolute() && image.is_absolute() && current == root.join("usr/bin/fileterm-gpui"))
        .then_some(image)
}

pub fn sync_launcher(value: &serde_json::Value, w: &mut Window, cx: &mut App) {
    if cfg!(any(test, debug_assertions)) {
        return;
    }
    let index = super::index(value);
    let state = w.use_state(cx, |_, cx| {
        if std::env::var_os("FILETERM_DATA_DIR").is_some_and(|dir| !dir.is_empty()) {
            return None;
        }
        let current = std::env::current_exe().ok()?;
        let appdir = std::env::var_os("APPDIR").map(std::path::PathBuf::from);
        let appimage = std::env::var_os("APPIMAGE").map(std::path::PathBuf::from);
        let executable =
            packaged_executable(&current, appdir.as_deref(), appimage.as_deref())?.to_owned();
        let data = dirs::data_dir()?;
        let desktop = dirs::desktop_dir();
        // Serialize updates so a slower write cannot replace a newer selection.
        let (tx, mut rx) = tokio::sync::watch::channel(index);
        cx.background_executor()
            .spawn(async move {
                loop {
                    let selected = *rx.borrow_and_update();
                    if let Err(error) = fileterm_lib::refresh_packaged_launcher(
                        &data,
                        desktop.as_deref(),
                        &executable,
                        super::ICONS[selected].0,
                    ) {
                        eprintln!("FileTerm launcher icon: {error}");
                    }
                    if rx.changed().await.is_err() {
                        break;
                    }
                }
            })
            .detach();
        Some(tx)
    });
    if let Some(tx) = state.read(cx) {
        tx.send_if_modified(|old| std::mem::replace(old, index) != index);
    }
}

#[test]
fn launcher_only_tracks_installed_fileterm_and_its_own_appimage() {
    use std::path::Path;
    let image = Some(Path::new("/home/test/FileTerm.AppImage"));
    let root = Some(Path::new("/tmp/.mount_FileTerm"));
    let installed = Path::new("/usr/lib/fileterm-gpui/runtime/fileterm-gpui");
    assert_eq!(packaged_executable(installed, root, image), Some(installed));
    for other in [
        "/project/target/release/fileterm-gpui",
        "/tmp/.mount_FileTerm-other/usr/bin/fileterm-gpui",
    ] {
        assert_eq!(packaged_executable(Path::new(other), root, image), None);
    }
    let binary = Path::new("/tmp/.mount_FileTerm/usr/bin/fileterm-gpui");
    assert_eq!(packaged_executable(binary, root, image), image);
    assert_eq!(packaged_executable(binary, root, None), None);
    assert_eq!(
        packaged_executable(binary, root, Some(Path::new("relative"))),
        None
    );
}

#[test]
fn packaged_launcher_updates_both_ids_and_preserves_user_entries() {
    let (_, root) = crate::visual::fixture();
    let refresh = |variant| {
        fileterm_lib::refresh_packaged_launcher(
            &root,
            None,
            std::path::Path::new("/usr/lib/fileterm-gpui/fileterm-gpui"),
            variant,
        )
    };
    refresh("classic").unwrap();
    let visible = root.join("applications/FileTerm GPUI.desktop");
    let companion = root.join("applications/com.fileterm.gpui.desktop");
    for path in [&visible, &companion] {
        let entry = std::fs::read_to_string(path).unwrap();
        // The source template is shared with Tauri. Check the installed GPUI entries.
        assert!(
            entry
                .lines()
                .any(|line| line == format!("StartupWMClass={}", app_id("X11")))
        );
        assert!(entry.contains("TryExec=/usr/lib/fileterm-gpui/fileterm-gpui"));
        assert!(entry.contains("Icon=com.fileterm.gpui.runtime"));
    }
    let art = root.join("icons/com.fileterm.gpui.runtime.png");
    assert_eq!(std::fs::read(&art).unwrap(), super::ICONS[6].1);
    refresh("glass-light").unwrap();
    let default = std::fs::read(&art).unwrap();
    assert_eq!(default, super::ICONS[0].1);
    std::fs::write(&companion, "custom entry").unwrap();
    assert!(refresh("clean").is_err());
    assert_eq!(std::fs::read_to_string(companion).unwrap(), "custom entry");
    assert_eq!(std::fs::read(art).unwrap(), default);
    std::fs::remove_dir_all(root).unwrap();
}
