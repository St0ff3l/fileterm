use sha2::Digest;
use std::{
    env, fs,
    os::windows::ffi::{OsStrExt, OsStringExt},
    path::{Path, PathBuf},
    sync::{
        atomic::{AtomicU64, Ordering},
        Mutex, OnceLock,
    },
};
#[cfg(feature = "desktop")]
use tauri::{AppHandle, Manager, WebviewWindow};
#[cfg(feature = "desktop")]
use windows::{
    core::Owned,
    Win32::{
        Foundation::{HWND, LPARAM, WPARAM},
        UI::WindowsAndMessaging::{
            CreateIconFromResourceEx, SendMessageW, SetClassLongPtrW, GCLP_HICON, GCLP_HICONSM,
            HICON, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, WM_SETICON,
        },
    },
};
use windows::{
    core::{Interface, HSTRING},
    Win32::{
        System::Com::{
            CoCreateInstance, CoInitializeEx, CoUninitialize, IPersistFile, CLSCTX_INPROC_SERVER,
            COINIT_APARTMENTTHREADED, STGM_READWRITE,
        },
        UI::Shell::{
            IShellLinkW, SHChangeNotify, ShellLink, SHCNE_UPDATEITEM, SHCNF_FLUSHNOWAIT,
            SHCNF_PATHW, SLGP_RAWPATH,
        },
    },
};

static SHORTCUT_ICON_REFRESH_REQUEST: AtomicU64 = AtomicU64::new(0);
static SHORTCUT_ICON_REFRESH_LOCK: OnceLock<Mutex<()>> = OnceLock::new();

#[cfg(feature = "desktop")]
type WindowIcons = [Owned<HICON>; 2];

#[cfg(feature = "desktop")]
thread_local! {
    // WM_SETICON borrows both handles. Keep each selected pair on the UI thread.
    static ICONS: [std::cell::OnceCell<Result<WindowIcons, String>>; crate::commands::APP_ICON_VARIANTS.len()] =
        const { [const { std::cell::OnceCell::new() }; crate::commands::APP_ICON_VARIANTS.len()] };
}

#[cfg(feature = "desktop")]
fn load_icons(variant: &str) -> Result<WindowIcons, String> {
    let bytes = super::icon_bytes(variant);
    let load = || {
        let icon = unsafe {
            CreateIconFromResourceEx(bytes, true, 0x0003_0000, 1024, 1024, LR_DEFAULTCOLOR)
        }
        .map_err(|error| error.to_string())?;
        Ok::<_, String>(unsafe { Owned::new(icon) })
    };
    Ok([load()?, load()?])
}

#[cfg(feature = "desktop")]
fn apply_window_icon(hwnd: HWND, variant: &str) -> Result<(), String> {
    let variants = crate::commands::APP_ICON_VARIANTS;
    let index = variants
        .iter()
        .position(|name| *name == variant)
        .unwrap_or(0);
    ICONS.with(|icons| {
        let [small_icon, big_icon] = icons[index]
            .get_or_init(|| load_icons(variants[index]))
            .as_ref()
            .map_err(Clone::clone)?;
        // The taskbar may use the window-class icon when its button was
        // created from a pinned shortcut. Set both class handles using the
        // full-bleed 1024px artwork and let Windows scale each surface.
        unsafe {
            SetClassLongPtrW(hwnd, GCLP_HICON, big_icon.0 as isize);
            SetClassLongPtrW(hwnd, GCLP_HICONSM, small_icon.0 as isize);
        }
        for (kind, icon) in [(ICON_SMALL, small_icon), (ICON_BIG, big_icon)] {
            // Tauri's set_icon currently sends only ICON_SMALL on Windows.
            // Explicitly update ICON_BIG for the taskbar and Alt+Tab as well.
            unsafe {
                SendMessageW(
                    hwnd,
                    WM_SETICON,
                    Some(WPARAM(kind as usize)),
                    Some(LPARAM(icon.0 as isize)),
                );
            }
        }
        Ok(())
    })
}

#[cfg(feature = "desktop")]
pub(super) fn refresh_shortcut_icons(app: &AppHandle, variant: &str) {
    let Ok(cache) = app.path().app_cache_dir() else {
        crate::services::logging::warn(
            &crate::runtime_app(app),
            "app-icon",
            "Windows icon cache unavailable",
        );
        return;
    };
    queue_refresh(
        crate::runtime_app(app),
        variant,
        cache,
        app.path().desktop_dir().ok(),
    );
}

#[cfg(feature = "windows-shortcuts")]
pub fn refresh_windows_shortcuts(app: &crate::runtime::AppHandle, variant: &str) {
    if cfg!(debug_assertions) || env::var_os("FILETERM_DATA_DIR").is_some_and(|dir| !dir.is_empty())
    {
        return;
    }
    if let Some(cache) = dirs::cache_dir() {
        queue_refresh(
            app.clone(),
            variant,
            cache.join("com.fileterm.desktop"),
            dirs::desktop_dir(),
        );
    }
}

fn queue_refresh(
    app: crate::runtime::AppHandle,
    variant: &str,
    cache: PathBuf,
    desktop: Option<PathBuf>,
) {
    let requested_variant = variant.to_string();
    let request = SHORTCUT_ICON_REFRESH_REQUEST.fetch_add(1, Ordering::AcqRel) + 1;

    std::thread::spawn(move || {
        let _guard = SHORTCUT_ICON_REFRESH_LOCK
            .get_or_init(|| Mutex::new(()))
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if request != SHORTCUT_ICON_REFRESH_REQUEST.load(Ordering::Acquire) {
            return;
        }

        // A user can change the selection more than once while a refresh is
        // queued. Resolve the persisted value after serializing the workers so
        // the most recent choice wins.
        let variant = crate::commands::app_get_ui_preferences(app.clone())
            .map(|preferences| preferences.app_icon)
            .unwrap_or(requested_variant);
        if let Err(error) = refresh_shortcut_icons_now(&app, &variant, cache, desktop) {
            crate::services::logging::warn(
                &app,
                "app-icon",
                format!("failed to refresh Windows shortcut icons: {error}"),
            );
        }
    });
}

fn refresh_shortcut_icons_now(
    app: &crate::runtime::AppHandle,
    variant: &str,
    cache: PathBuf,
    desktop: Option<PathBuf>,
) -> Result<(), String> {
    let executable = env::current_exe().map_err(|error| error.to_string())?;
    if !crate::commands::APP_ICON_VARIANTS.contains(&variant) {
        return Err("Invalid icon variant".into());
    }
    let icon_directory = cache.join("windows-icons");
    fs::create_dir_all(&icon_directory).map_err(|error| error.to_string())?;

    let icon_bytes = shell_icon_bytes(variant);
    let digest = sha2::Sha256::digest(&icon_bytes);
    let digest = digest
        .iter()
        .take(8)
        .map(|byte| format!("{byte:02x}"))
        .collect::<String>();
    let version = env!("CARGO_PKG_VERSION");
    let icon_path = icon_directory.join(format!("fileterm-{version}-{variant}-{digest}.ico"));
    let icon_matches = fs::read(&icon_path).is_ok_and(|current| current == icon_bytes);
    if !icon_matches {
        fs::write(&icon_path, &icon_bytes).map_err(|error| error.to_string())?;
    }

    let shortcut_directories = shortcut_directories(desktop);
    let updated = refresh_shortcuts_in_directories(
        app,
        &executable,
        &icon_directory,
        &icon_path,
        &shortcut_directories,
    )?;
    if updated > 0 {
        crate::services::logging::info(
            app,
            "app-icon",
            format!("refreshed {updated} Windows FileTerm shortcut icon(s)"),
        );
    }

    Ok(())
}

fn shell_icon_bytes(variant: &str) -> Vec<u8> {
    super::windows_icon_bytes(variant).to_vec()
}

fn shortcut_directories(desktop: Option<PathBuf>) -> Vec<PathBuf> {
    let mut directories = Vec::new();
    if let Some(desktop) = desktop {
        directories.push(desktop);
    }
    if let Some(app_data) = env::var_os("APPDATA").map(PathBuf::from) {
        directories.push(app_data.join("Microsoft/Windows/Start Menu/Programs"));
        directories
            .push(app_data.join("Microsoft/Internet Explorer/Quick Launch/User Pinned/TaskBar"));
    }

    directories.sort();
    directories.dedup();
    directories
}

fn refresh_shortcuts_in_directories(
    app: &crate::runtime::AppHandle,
    executable: &Path,
    icon_directory: &Path,
    icon_path: &Path,
    directories: &[PathBuf],
) -> Result<usize, String> {
    let _apartment = ComApartment::initialize()?;
    let executable = normalized_path(executable);
    let icon_directory = normalized_path(icon_directory);
    let mut updated = 0;

    for directory in directories {
        let entries = match fs::read_dir(directory) {
            Ok(entries) => entries,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
            Err(error) => return Err(error.to_string()),
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path
                .extension()
                .is_none_or(|extension| !extension.eq_ignore_ascii_case("lnk"))
            {
                continue;
            }
            match refresh_shortcut_icon(&path, &executable, &icon_directory, icon_path) {
                Ok(true) => updated += 1,
                Ok(false) => {}
                Err(error)
                    if path
                        .file_stem()
                        .is_some_and(|name| name.eq_ignore_ascii_case("FileTerm")) =>
                {
                    crate::services::logging::warn(
                        app,
                        "app-icon",
                        format!("failed to refresh shortcut {}: {error}", path.display()),
                    );
                }
                Err(_) => {}
            }
        }
    }

    Ok(updated)
}

fn refresh_shortcut_icon(
    shortcut_path: &Path,
    executable: &str,
    icon_directory: &str,
    icon_path: &Path,
) -> Result<bool, String> {
    let link: IShellLinkW = unsafe {
        CoCreateInstance(&ShellLink, None, CLSCTX_INPROC_SERVER)
            .map_err(|error| error.to_string())?
    };
    let persist: IPersistFile = link.cast().map_err(|error| error.to_string())?;
    let shortcut_name = HSTRING::from(shortcut_path.to_string_lossy().as_ref());
    unsafe {
        persist
            .Load(&shortcut_name, STGM_READWRITE)
            .map_err(|error| error.to_string())?;
    }

    let mut target = [0u16; 32768];
    unsafe {
        link.GetPath(&mut target, std::ptr::null_mut(), SLGP_RAWPATH.0 as u32)
            .map_err(|error| error.to_string())?;
    }
    let target = wide_path(&target);
    if normalized_path(Path::new(&target)) != executable {
        return Ok(false);
    }

    let mut current_icon = [0u16; 32768];
    let mut current_icon_index = 0;
    unsafe {
        link.GetIconLocation(&mut current_icon, &mut current_icon_index)
            .map_err(|error| error.to_string())?;
    }
    let current_icon = wide_path(&current_icon);
    let current_icon = current_icon.trim();
    let current_icon_path = normalized_path(Path::new(current_icon));
    let managed_icon_prefix = format!("{}\\", icon_directory.trim_end_matches('\\'));
    let icon_is_managed = current_icon_path.starts_with(&managed_icon_prefix);
    if !current_icon.is_empty() && current_icon_path != executable && !icon_is_managed {
        return Ok(false);
    }

    let next_icon_path = normalized_path(icon_path);
    if current_icon_path == next_icon_path {
        return Ok(false);
    }

    let next_icon = HSTRING::from(icon_path.to_string_lossy().as_ref());
    unsafe {
        link.SetIconLocation(&next_icon, 0)
            .map_err(|error| error.to_string())?;
        persist
            .Save(&shortcut_name, true)
            .map_err(|error| error.to_string())?;
        let path = shortcut_path
            .as_os_str()
            .encode_wide()
            .chain(Some(0))
            .collect::<Vec<_>>();
        SHChangeNotify(
            SHCNE_UPDATEITEM,
            SHCNF_PATHW | SHCNF_FLUSHNOWAIT,
            Some(path.as_ptr().cast()),
            None,
        );
    }

    Ok(true)
}

fn normalized_path(path: &Path) -> String {
    let resolved = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let path = resolved.to_string_lossy().replace('/', "\\");
    let path = path.strip_prefix("\\\\?\\").unwrap_or(&path);
    path.to_lowercase()
}

fn wide_path(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(buffer.len());
    std::ffi::OsString::from_wide(&buffer[..end])
        .to_string_lossy()
        .into_owned()
}

struct ComApartment;

impl ComApartment {
    fn initialize() -> Result<Self, String> {
        unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED) }
            .ok()
            .map_err(|error| error.to_string())?;
        Ok(Self)
    }
}

impl Drop for ComApartment {
    fn drop(&mut self) {
        unsafe { CoUninitialize() };
    }
}

#[cfg(feature = "desktop")]
pub(super) fn set_window_icon(window: &WebviewWindow, variant: &str) -> Result<(), String> {
    let target = window.clone();
    let variant = variant.to_string();
    window
        .run_on_main_thread(move || {
            let result = target
                .hwnd()
                .map_err(|error| error.to_string())
                .and_then(|hwnd| apply_window_icon(HWND(hwnd.0), &variant));
            if let Err(error) = result {
                crate::services::logging::warn(
                    &crate::runtime_app(target.app_handle()),
                    "app-icon",
                    format!("failed to update Windows window/taskbar icon: {error}"),
                );
            }
        })
        .map_err(|error| error.to_string())
}

#[cfg(all(test, feature = "desktop"))]
mod tests;
