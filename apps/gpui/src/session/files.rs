mod access;
mod actions;
mod batch;
mod bookmarks;
mod capabilities;
mod classification;
pub(super) mod columns;
mod drop_zone;
mod gesture;
mod loading;
mod menu;
mod model;
mod permissions;
mod table;
#[cfg(test)]
mod tests;
mod toolbar;
pub(super) mod transfer;
mod tree;
mod tunnels;
mod views;

use super::{Workspace, icon, tr};
use crate::Palette;
use crate::commands::layout::Section as View;
use crate::ui::unit;
use actions::Operation;
pub(super) use actions::set_access;
use gpui_kit::{
    AnyWindowHandle, Context, Div, Entity, FocusHandle, MouseButton, MouseDownEvent,
    MouseMoveEvent, Pixels, SharedString, Size, TestSupportExt, UniformListScrollHandle,
    WeakEntity, Window,
    component::input::{InputEvent, InputState},
    div,
    prelude::*,
};
use model::{Entry, Pane, Side, Side::*};
use serde_json::Value;
use std::ops::{Index, IndexMut};

fn remote_path(session: &Value) -> &str {
    session["remotePath"]
        .as_str()
        .filter(|s| !s.is_empty())
        .unwrap_or("/")
}

// The remote namespace stays POSIX even on a Windows desktop.
fn parent_path(path: &str) -> String {
    let path = path.trim_end_matches('/');
    match path {
        "" => "/".into(),
        "." => "..".into(),
        ".." => "../..".into(),
        _ if path.ends_with("/..") => format!("{path}/.."),
        _ => match path.rsplit_once('/') {
            Some(("", _)) => "/".into(),
            Some((parent, _)) => parent.to_owned(),
            None => ".".into(),
        },
    }
}

fn unavailable(session: &Value, zh: bool) -> Option<&str> {
    if session["connected"] != true {
        return Some(tr(zh, "远端连接尚未就绪", "Remote connection is not ready"));
    }
    if let Some(reason) = session["sftpUnavailableReason"]
        .as_str()
        .filter(|s| !s.is_empty())
    {
        return Some(reason);
    }
    (session["capabilities"]["files"] == false).then(|| {
        tr(
            zh,
            "此会话不支持文件访问",
            "File access is unavailable for this session",
        )
    })
}

fn files(session: &Value) -> &[Value] {
    session["remoteFiles"].as_array().map_or(&[], Vec::as_slice)
}

fn is_folder(file: &Value) -> bool {
    matches!(file["type"].as_str(), Some("folder" | "directory")) || file["isDirectory"] == true
}

fn item_path(file: &Value, current: &str) -> Option<String> {
    let name = file["name"].as_str()?;
    if name == ".." && is_folder(file) {
        return Some(parent_path(current));
    }
    if name.is_empty() || matches!(name, "." | "..") || name.contains('/') || name.contains('\0') {
        return None;
    }
    let fallback = || format!("{}/{name}", current.trim_end_matches('/'));
    Some(
        file["path"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map_or_else(fallback, str::to_owned),
    )
}

// file-manager-panes.css uses a compact grid up to 415 design pixels.
fn file_columns(width: f32) -> (f32, f32, f32) {
    let (local, remote): (f32, f32) = if width <= 415. {
        (140., 174.)
    } else {
        (180., 230.)
    };
    (local, local.max(width - remote - 6.), remote)
}

// A modal or a drag may outlive the directory or the connection that created it.
#[derive(Clone, Copy, PartialEq, Eq)]
struct FileScope {
    connection: u64,
    local: u64,
    remote: u64,
}

struct Panel {
    owner: WeakEntity<Workspace>,
    id: String,
    profile: String,
    connection: u64,
    session_revision: Value,
    can_quick_delete: bool,
    bookmark_request: u64,
    bookmark_busy: bool,
    bookmark_confirmation: Option<(AnyWindowHandle, gpui_kit::component::dialog::DialogId)>,
    #[cfg(test)]
    bookmark_hold: bool,
    palette: Palette,
    zh: bool,
    ssh: bool,
    can_tunnel: bool,
    shell_integration: bool,
    version_available: Option<bool>,
    view: View,
    transition_until: std::time::Instant,
    refreshing: bool,
    opening_remote: bool,
    syncing_current_dir: bool,
    local: Pane,
    download_refresh: Option<String>,
    remote: Pane,
    remote_rev: Option<u64>,
    remote_state: Option<String>,
    follow: bool,
    root: bool,
    user: String,
    capabilities: Value,
    panel_height: Pixels,
    incoming: drop_zone::Incoming,
    selection: Option<gesture::Selection>,
    tree_mode: bool,
    tree: tree::Tree,
    tree_focus: FocusHandle,
    tree_scroll: gpui_kit::ScrollHandle,
    column_widths: columns::Columns,
    resizing: Option<(f32, f32, f32, f32)>,
    resizing_column: Option<(usize, f32, [f32; 6])>,
    focus: FocusHandle,
    active: Side,
    busy: bool,
    feedback: Option<Result<String, String>>,
    tunnels: tunnels::Tunnels,
    clipboard: Option<(Side, bool, Vec<Entry>)>,
}

impl Index<Side> for Panel {
    type Output = Pane;
    fn index(&self, side: Side) -> &Self::Output {
        match side {
            Local => &self.local,
            Remote => &self.remote,
        }
    }
}
impl IndexMut<Side> for Panel {
    fn index_mut(&mut self, side: Side) -> &mut Self::Output {
        match side {
            Local => &mut self.local,
            Remote => &mut self.remote,
        }
    }
}

impl Workspace {
    pub(crate) fn command_pane_id(&self) -> Option<&str> {
        self.sessions.pane_id()
    }

    pub(super) fn file_panel(
        &self,
        id: &str,
        session: &Value,
        area: Size<Pixels>,
        terminal: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let owner = cx.weak_entity();
        let panel = w.use_keyed_state(
            SharedString::from(format!("file-panel:{id}")),
            cx,
            |w, cx| Panel::new(owner, self, id, session, w, cx),
        );
        panel.update(cx, |panel, cx| panel.sync(self, session, w, cx));
        let width = crate::ui::design(area.width);
        let commands =
            (panel.read(cx).view == View::Commands).then(|| self.command_center(width, w, cx));
        let connecting = self
            .sessions
            .tabs
            .iter()
            .any(|tab| tab["id"] == id && tab["status"] == "connecting");
        panel.update(cx, |panel, cx| {
            panel.panel_height = area.height;
            let switching = cx.background_executor().now() < panel.transition_until;
            if switching {
                w.request_animation_frame();
            }
            let cover = panel.workspace_cover(switching, connecting);
            let left = self.panel_layout().width;
            let body = div()
                .relative()
                .flex()
                .flex_col()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .child(match panel.view {
                    View::Commands => commands.unwrap(),
                    View::Tunnels => panel.tunnel_view(cx),
                    View::Files => panel.file_panes(width, left, cover, cx),
                })
                .when(cover, |d| {
                    d.child(panel.loading_mask("workspace-loading", cx))
                });
            div()
                .id("session-file-region")
                .test_support()
                .flex()
                .flex_col()
                .min_h_0()
                .min_w_0()
                .overflow_hidden()
                .flex_shrink_0()
                .w(area.width)
                .h(area.height)
                .bg(panel.palette.card)
                .text_color(panel.palette.text)
                .text_size(crate::ui::text(12.))
                .child(panel.toolbar(width, left, terminal, cx))
                .child(body)
        })
    }
}

impl Panel {
    fn new(
        owner: WeakEntity<Workspace>,
        ws: &Workspace,
        id: &str,
        session: &Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zh = ws.zh;
        let profile = session["profileId"].as_str().unwrap_or_default().to_owned();
        let source = ws.store.profiles.iter().find(|v| v["id"] == profile);
        cx.on_release_in(w, |panel, w, cx| panel.tunnels.invalidate(w, cx))
            .detach();
        if let Some(ws) = owner.upgrade() {
            Self::watch_downloads(&ws, cx);
            cx.observe_in(&ws, w, |panel, ws, w, cx| {
                if panel.tunnels.scope_active() && !panel.tunnel_session(ws.read(cx)) {
                    panel.tunnels.invalidate(w, cx);
                    cx.notify();
                }
            })
            .detach();
        }
        let mut panel = Self {
            owner,
            id: id.to_owned(),
            profile,
            connection: 0,
            session_revision: session["aiSessionRevision"].clone(),
            can_quick_delete: false,
            bookmark_request: 0,
            bookmark_busy: false,
            bookmark_confirmation: None,
            #[cfg(test)]
            bookmark_hold: false,
            panel_height: Pixels::default(),
            palette: ws.palette,
            zh,
            local: Pane::new(Local, String::new(), zh, w, cx),
            remote: Pane::new(Remote, remote_path(session).to_owned(), zh, w, cx),
            remote_state: None,
            remote_rev: None,
            ssh: false,
            can_tunnel: false,
            shell_integration: false,
            version_available: None,
            view: ws.panel_layout().section,
            transition_until: cx.background_executor().now() + loading::WORKSPACE_SWITCH,
            refreshing: false,
            opening_remote: false,
            syncing_current_dir: false,
            download_refresh: None,
            follow: false,
            root: false,
            user: String::new(),
            capabilities: Value::Null,
            incoming: Default::default(),
            selection: None,
            tree_mode: source.is_some_and(|v| v["filePaneMode"] == "remote-tree"),
            tree: Default::default(),
            tree_focus: cx.focus_handle().tab_stop(true),
            tree_scroll: Default::default(),
            column_widths: columns::Columns::load(
                ws,
                session["profileId"].as_str().unwrap_or_default(),
                "remote-files",
                6,
                cx,
            ),
            resizing: None,
            resizing_column: None,
            focus: cx.focus_handle(),
            active: Remote,
            busy: false,
            feedback: None,
            tunnels: Default::default(),
            clipboard: None,
        };
        // A visual test must never enumerate the developer's home directory.
        #[cfg(test)]
        {
            let snapshot = &ws.sessions.snapshot;
            panel.local.replace(
                snapshot["localPath"].as_str().unwrap_or_default().into(),
                snapshot["localFiles"].as_array().map_or(&[], Vec::as_slice),
                zh,
                w,
                cx,
            );
        }
        #[cfg(not(test))]
        {
            let path = source
                .and_then(|v| v["localPath"].as_str())
                .unwrap_or_default()
                .to_owned();
            if !ws.store.locked {
                panel.load_local(path, ws.store.runtime.handle().clone(), w, cx);
            }
        }
        panel.load_bookmarks(ws, cx);
        panel
    }

    fn sync(&mut self, ws: &Workspace, session: &Value, w: &mut Window, cx: &mut Context<Self>) {
        self.refresh_after_download(ws, w, cx);
        if self.zh != ws.zh {
            self.zh = ws.zh;
            for side in [Local, Remote] {
                self.update_filter_hint(side, w, cx);
            }
            if self.local.path == fileterm_lib::sessions::local_files::WINDOWS_DRIVES_PATH {
                self.reset_input(Local, w, cx);
            }
        }
        self.palette = ws.palette;
        let tab = ws.sessions.tabs.iter().find(|tab| tab["id"] == self.id);
        self.ssh = tab.is_some_and(|t| t["sessionType"] == "ssh");
        self.shell_integration = session["capabilities"]["shellIntegration"] == true;
        self.version_available = (self.ssh && session["deviceMode"] != "network-device").then_some(
            session["connected"] == true
                && tab.is_some_and(|t| t["status"] == "connected")
                && session["sshConnectionId"]
                    .as_str()
                    .is_some_and(|id| !id.is_empty())
                && self.shell_integration,
        );
        self.can_tunnel = self.ssh && session["capabilities"]["tunnels"] == true;
        if !self.ssh || (self.view == View::Tunnels && !self.can_tunnel) {
            self.view = View::Files;
        }
        self.can_quick_delete =
            tab.is_some_and(|t| matches!(t["sessionType"].as_str(), Some("ssh" | "sftp")));
        let offline = self.remote_state.is_some();
        self.remote_state = unavailable(session, self.zh).map(str::to_owned);
        self.remote.loading = session["remoteFilesLoading"] == true;
        self.follow = session["followShellCwd"] != false;
        let root = session["fileAccessMode"] == "root";
        let profile = session["profileId"].as_str().unwrap_or_default();
        if self.root != root
            || offline != self.remote_state.is_some()
            || self.session_revision != session["aiSessionRevision"]
            || self.profile != profile
        {
            self.connection += 1;
            self.session_revision = session["aiSessionRevision"].clone();
            if self.profile != profile {
                self.profile = profile.to_owned();
                self.resizing_column = None;
                self.column_widths = columns::Columns::load(ws, profile, "remote-files", 6, cx);
                self.remote.bookmarks.clear();
                self.load_bookmarks(ws, cx);
            }
            self.feedback = None;
            self.root = root;
            self.remote.clear();
            self.remote.update_rows(&[]);
            self.remote_rev = None;
            self.tree = tree::Tree::default();
            self.clipboard = None;
        }
        self.sync_tunnels(ws, w, cx);
        self.user = session["sudoUser"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("root")
            .to_owned();
        self.capabilities = session["remoteCapabilities"].clone();
        if self.remote_state.is_some() {
            return;
        }
        let revision = ws.sessions.snapshot["workspaceRevision"].as_u64();
        let path = remote_path(session);
        // SSH can replay the first prompt after SFTP has already published this directory.
        // Keep the loading guard on file operations, but don't mask the same listing twice.
        self.syncing_current_dir = self.remote.loading
            && self.follow
            && self.remote.path == path
            && self.remote_rev.is_some()
            && session["shellCwd"].as_str().is_some_and(|cwd| {
                cwd == path
                    || (!self.root && fileterm_lib::sessions::ssh::is_sftp_cwd_candidate(cwd, path))
            });
        if self.remote_rev.is_none() || self.remote_rev != revision || self.remote.path != path {
            self.remote_rev = revision;
            self.remote
                .replace(path.to_string(), files(session), self.zh, w, cx);
            if self.tree_mode {
                self.tree.update(path, &self.remote.items);
            }
        }
        self.sync_tree(ws, cx);
    }

    fn commit_columns(&mut self, cx: &mut Context<Self>) {
        if let Some(owner) = self.owner.upgrade()
            && self.current(owner.read(cx))
        {
            self.column_widths
                .commit(&owner.read(cx).store, &self.profile);
        }
    }
    fn resize_panes(&mut self, pos: Pixels, cx: &mut Context<Self>) {
        if let Some((x, old, min, max)) = self.resizing {
            let next = (old + crate::ui::design(pos) - x).clamp(min, max);
            let _ = self.owner.update(cx, |ws, cx| {
                if self.current(ws)
                    && ws.panel_layout().width != next
                    && ws.resize_session_panel(next)
                {
                    cx.notify();
                }
            });
        }
    }

    fn finish_column_drag(
        &mut self,
        event: &gpui_kit::MouseUpEvent,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.selection = None;
        self.resize_panes(event.position.x, cx);
        self.resizing = None;
        if let Some((i, x, widths)) = self.resizing_column.take() {
            self.column_widths
                .resize(&widths, i, crate::ui::design(event.position.x) - x);
            self.commit_columns(cx);
            cx.notify();
        }
    }
    fn file_scope(&self) -> FileScope {
        FileScope {
            connection: self.connection,
            local: self.local.listing,
            remote: self.remote.listing,
        }
    }

    fn reset_input(&self, side: Side, w: &mut Window, cx: &mut Context<Self>) {
        self[side].path_input.update(cx, |input, cx| {
            input.set_value(Pane::display(&self[side].path, self.zh), w, cx)
        });
    }

    fn update_filter_hint(&self, side: Side, w: &mut Window, cx: &mut Context<Self>) {
        let hint = self[side].filter.placeholder(self.zh);
        self[side]
            .filter_input
            .update(cx, |input, cx| input.set_placeholder(hint, w, cx));
    }

    fn available(&self, side: Side) -> bool {
        !self.busy && !self[side].loading && (side == Local || self.remote_state.is_none())
    }

    fn file_panes(&self, width: f32, desired: f32, cover: bool, cx: &Context<Self>) -> Div {
        let (min, max, remote) = file_columns(width);
        let left = desired.clamp(min, max);
        let p = self.palette;
        let mut frame = div()
            .flex()
            .flex_col()
            .min_h_0()
            .min_w_0()
            .overflow_hidden()
            .flex_1();
        if self.tree_mode {
            frame = frame.child(self.header(Remote, width, cx))
        }
        let local = if self.tree_mode {
            self.directory_tree(cx)
        } else {
            self.pane(Local, left, cover, cx)
        };
        let split = div()
            .id("file-split-resizer")
            .test_support()
            .flex_shrink_0()
            .w(unit(6.))
            .h_full()
            .flex()
            .justify_center()
            .cursor_col_resize()
            .child(div().w(unit(1.)).h_full().bg(p.border_default))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |panel, event: &MouseDownEvent, _, cx| {
                    panel.resizing = Some((crate::ui::design(event.position.x), left, min, max));
                    cx.stop_propagation()
                }),
            );
        frame.child(
            div()
                .id("file-panes")
                .test_support()
                .overflow_x_scroll()
                .flex()
                .flex_1()
                .min_h_0()
                .min_w_0()
                .track_focus(&self.focus)
                .on_key_down(cx.listener(Self::keys))
                .on_drag_move(cx.listener(Self::track_upload))
                .on_drag_move(|event, _, cx| gesture::Drag::hint(event, None, cx))
                .child(self.clear_incoming_on_exit())
                .child(local.w(unit(left)).flex_shrink_0())
                .child(split)
                .child(
                    self.pane(Remote, (width - left - 6.).max(remote), cover, cx)
                        .min_w(unit(remote))
                        .flex_1(),
                )
                .on_mouse_move(cx.listener(move |panel, event: &MouseMoveEvent, _, cx| {
                    if !event.dragging() {
                        panel.selection = None;
                        panel.resizing = None;
                        panel.resizing_column = None;
                        return;
                    }
                    panel.resize_panes(event.position.x, cx);
                    if let Some((i, x, widths)) = panel.resizing_column {
                        panel.column_widths.resize(
                            &widths,
                            i,
                            crate::ui::design(event.position.x) - x,
                        );
                        cx.notify();
                    }
                }))
                .on_mouse_up(MouseButton::Left, cx.listener(Self::finish_column_drag))
                .on_mouse_up_out(MouseButton::Left, cx.listener(Self::finish_column_drag)),
        )
    }
}
