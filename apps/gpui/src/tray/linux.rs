use crate::Workspace;
use crate::window_icon::{self, xid};
use gpui_kit::{AnyWindowHandle, App, Entity, Global, Window};
use ksni::{TrayMethods, menu::StandardItem};
use tokio::sync::{mpsc, watch};
use x11rb::protocol::xproto::{ConnectionExt, MapState};

struct Indicator {
    available: std::cell::Cell<bool>,
    zh: bool,
    icon: ksni::Icon,
    events: mpsc::UnboundedSender<String>,
}

fn icon(index: usize) -> image::ImageResult<ksni::Icon> {
    let mut rgba = image::load_from_memory(window_icon::TRAY[index])?.into_rgba8();
    for pixel in rgba.pixels_mut() {
        pixel.0.rotate_right(1);
    }
    Ok(ksni::Icon {
        width: rgba.width() as i32,
        height: rgba.height() as i32,
        data: rgba.into_raw(),
    })
}

impl ksni::Tray for Indicator {
    fn id(&self) -> String {
        "fileterm".into()
    }
    fn title(&self) -> String {
        "FileTerm".into()
    }
    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![self.icon.clone()]
    }
    fn activate(&mut self, _: i32, _: i32, _: Option<String>) {
        let _ = self.events.send("toggle".into());
    }
    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        let mut items = Vec::new();
        for (action, label) in super::labels(self.zh) {
            if matches!(action, "connections" | "quit") {
                items.push(ksni::MenuItem::Separator);
            }
            items.push(
                StandardItem {
                    label: label.into(),
                    activate: Box::new(move |tray: &mut Self, _| {
                        let _ = tray.events.send(action.into());
                    }),
                    ..Default::default()
                }
                .into(),
            );
        }
        items
    }
    fn tray_unavailable(&self, _: ksni::Error) -> bool {
        self.available.set(false);
        let _ = self.events.send("offline".into());
        true
    }
    fn tray_available(&self) {
        self.available.set(true);
        let _ = self.events.send("online".into());
    }
}

impl Drop for Indicator {
    fn drop(&mut self) {
        let _ = self.events.send("offline".into());
    }
}

struct Tray {
    appearance: watch::Sender<(bool, usize)>,
    online: bool,
    hidden: Vec<AnyWindowHandle>,
}
impl Global for Tray {}

pub fn install(view: &Entity<Workspace>, cx: &mut App) {
    let ws = view.read(cx);
    let index = window_icon::index(&ws.store.preferences["appIcon"]);
    let initial = match icon(index) {
        Ok(icon) => icon,
        Err(e) => {
            eprintln!("FileTerm tray icon: {e}");
            return;
        }
    };
    let (events, rx) = mpsc::unbounded_channel();
    let (appearance, mut changes) = watch::channel((ws.zh, index));
    let indicator = Indicator {
        zh: ws.zh,
        icon: initial,
        events,
        available: true.into(),
    };
    ws.store.runtime.spawn(async move {
        match indicator.assume_sni_available(true).spawn().await {
            Ok(handle) => {
                // A missing watcher is reported during spawn, before the handle exists.
                handle
                    .update(|tray| {
                        if tray.available.get() {
                            let _ = tray.events.send("online".into());
                        }
                    })
                    .await;
                while changes.changed().await.is_ok() {
                    let (zh, index) = *changes.borrow_and_update();
                    if handle
                        .update(|tray| {
                            tray.zh = zh;
                            match icon(index) {
                                Ok(icon) => tray.icon = icon,
                                Err(e) => eprintln!("FileTerm tray icon: {e}"),
                            }
                        })
                        .await
                        .is_none()
                    {
                        break;
                    }
                }
                handle.shutdown().await;
            }
            Err(e) => eprintln!("FileTerm tray unavailable: {e}"),
        }
    });
    cx.set_global(Tray {
        appearance,
        online: false,
        hidden: Vec::new(),
    });
    super::listen(view, rx, cx);
}

pub fn sync(zh: bool, prefs: &serde_json::Value, cx: &mut App) {
    if let Some(tray) = cx.try_global::<Tray>() {
        let next = (zh, window_icon::index(&prefs["appIcon"]));
        tray.appearance
            .send_if_modified(|old| std::mem::replace(old, next) != next);
    }
}

pub fn can_hide(w: &Window, cx: &App) -> bool {
    cx.try_global::<Tray>().is_some_and(|tray| tray.online) && xid(w).is_some()
}

fn visibility(w: &Window, show: bool) -> bool {
    let Some(id) = xid(w) else { return false };
    let Ok((conn, _)) = x11rb::connect(None) else {
        return false;
    };
    if !show
        && !conn
            .get_window_attributes(id)
            .ok()
            .and_then(|cookie| cookie.reply().ok())
            .is_some_and(|attrs| attrs.map_state == MapState::VIEWABLE)
    {
        return false;
    }
    let result = if show {
        conn.map_window(id)
    } else {
        conn.unmap_window(id)
    };
    result.is_ok_and(|cookie| cookie.check().is_ok())
}

pub fn hide(w: &Window, cx: &mut App) {
    if !can_hide(w, cx) || !visibility(w, false) {
        w.minimize_window();
        return;
    }
    let mut hidden = vec![w.window_handle()];
    for child in cx.windows() {
        if child != w.window_handle()
            && child
                .update(cx, |_, w, _| visibility(w, false))
                .unwrap_or(false)
        {
            hidden.push(child);
        }
    }
    cx.global_mut::<Tray>().hidden = hidden;
}

pub fn reveal_child(w: &Window, cx: &mut App) {
    if cx.has_global::<Tray>() {
        let hidden = &mut cx.global_mut::<Tray>().hidden;
        if let Some(index) = hidden.iter().position(|h| *h == w.window_handle())
            && visibility(w, true)
        {
            hidden.swap_remove(index);
        }
    }
}

pub fn restore(w: &Window, cx: &mut App) {
    if cx.has_global::<Tray>() {
        let mut hidden = std::mem::take(&mut cx.global_mut::<Tray>().hidden);
        hidden.retain(|handle| {
            if *handle == w.window_handle() {
                !visibility(w, true)
            } else {
                !handle
                    .update(cx, |_, child, _| visibility(child, true))
                    .unwrap_or(true)
            }
        });
        cx.global_mut::<Tray>().hidden = hidden;
    }
    w.activate_window();
}

pub fn prepare_close(w: &Window, quit: bool, cx: &mut App) {
    if quit
        || cx
            .try_global::<Tray>()
            .is_some_and(|tray| !tray.hidden.is_empty())
    {
        restore(w, cx);
    }
}

pub(super) fn before_action(action: &str, w: &mut Window, cx: &mut App) -> bool {
    match action {
        "online" | "offline" => {
            let tray = cx.global_mut::<Tray>();
            tray.online = action == "online";
            w.refresh();
            if !tray.online && !tray.hidden.is_empty() {
                restore(w, cx);
            }
            true
        }
        "toggle" if w.is_window_active() && cx.global::<Tray>().hidden.is_empty() => {
            hide(w, cx);
            true
        }
        "connections" | "commands" => {
            restore(w, cx);
            false
        }
        _ => false,
    }
}

#[test]
fn linux_indicator_routes_menu_and_watcher_events() {
    use ksni::Tray as _;
    let (events, mut rx) = mpsc::unbounded_channel();
    let mut tray = Indicator {
        available: true.into(),
        zh: false,
        icon: icon(0).unwrap(),
        events,
    };
    assert_eq!((tray.icon.width, tray.icon.height), (32, 32));
    assert_eq!(tray.icon.data.len(), 32 * 32 * 4);
    assert!(tray.tray_unavailable(ksni::Error::NoHost));
    assert!(!tray.available.get());
    assert_eq!(rx.try_recv().unwrap(), "offline");
    tray.tray_available();
    assert!(tray.available.get());
    tray.activate(0, 0, None);
    for zh in [false, true] {
        tray.zh = zh;
        let items = tray.menu();
        assert_eq!(items.len(), 7);
        for item in items {
            if let ksni::MenuItem::Standard(item) = item {
                (item.activate)(&mut tray, None);
            }
        }
    }
    drop(tray);
    for action in [
        "online",
        "toggle",
        "show",
        "connections",
        "commands",
        "quit",
        "force",
        "show",
        "connections",
        "commands",
        "quit",
        "force",
        "offline",
    ] {
        assert_eq!(rx.try_recv().unwrap(), action);
    }
}
