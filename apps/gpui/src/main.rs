mod approval;
mod chrome;
mod close;
mod commands;
mod editor;
mod editor_window;
mod file_editor;
mod form_window;
mod interaction;
mod library;
mod lock_screen;
mod manager;
mod motion;
mod overview;
mod prompts;
mod scroll;
mod services;
mod session;
mod settings;
mod shortcuts;
mod status;
mod store;
mod tabs;
mod topology;
#[cfg(any(windows, target_os = "macos", target_os = "linux"))]
mod tray;
mod ui;
mod updates;
#[cfg(test)]
mod visual;
mod window_geometry;
#[cfg(any(windows, target_os = "linux"))]
mod window_icon;

use editor::Editor;
use gpui_kit::{
    component::{
        TitleBar, WindowExt,
        input::{InputEvent, InputState},
    },
    prelude::*,
    *,
};
use interaction::Interaction;
use manager::Manager;
use serde_json::Value;
use session::Sessions;
use std::{
    borrow::Cow,
    collections::VecDeque,
    time::{Duration, Instant},
};
use store::Store;
use ui::{Palette, icon, summary, tr};

fn run_command(arguments: &[String]) -> Result<(), String> {
    match arguments {
        [command, rest @ ..] if command == "mcp" => fileterm_lib::run_mcp_stdio(rest)
            .map_err(|error| format!("FileTerm MCP failed: {error}")),
        #[cfg(windows)]
        [command, ..] if command == "--fileterm-scheduler-diagnostic" => {
            fileterm_lib::services::logging::run_scheduler_helper();
            Ok(())
        }
        _ => fileterm_lib::run_cli(arguments)
            .map_err(|error| format!("FileTerm CLI failed: {error}")),
    }
}

fn main() -> Result<(), String> {
    #[cfg(windows)]
    if !std::env::args_os()
        .nth(1)
        .is_some_and(|arg| arg == "--fileterm-scheduler-diagnostic")
        && let Some(code) = fileterm_lib::services::updates::portable::startup_exit_code()?
    {
        std::process::exit(code);
    }
    let arguments = std::env::args_os()
        .skip(1)
        .map(|arg| arg.into_string().map_err(|_| "Invalid FileTerm argument"))
        .collect::<Result<Vec<_>, _>>()?;
    if !arguments.is_empty() {
        if let Err(error) = run_command(&arguments) {
            eprintln!("{error}");
            std::process::exit(1);
        }
        return Ok(());
    }
    let store = Store::open()?;
    let app = gpui_kit::application().with_assets(gpui_kit::assets::Assets);
    #[cfg(target_os = "macos")]
    app.on_reopen(tray::reopen);
    app.run(move |cx| {
        #[cfg(target_os = "linux")]
        motion::linux::watch(cx);
        #[cfg(target_os = "macos")]
        motion::respect_system_settings(cx);
        let options = initialize(cx, &store);
        let opening = gpui_kit::open_window(options, cx, move |window, cx| {
            cx.new(|cx| Workspace::new(store, window, cx))
        });
        cx.spawn(async move |cx| match opening.await {
            Ok((main, view)) => cx.update(|cx| {
                #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
                tray::install(&view, cx);
                #[cfg(target_os = "macos")]
                view.update(cx, Workspace::install_native_menus);
                {
                    let store = &view.read(cx).store;
                    let _runtime = store.runtime.enter();
                    fileterm_lib::services::serial_ports::start_watcher(&store.app);
                }
                let bridge_started = match view.read(cx).store.start_services() {
                    Ok(()) => true,
                    Err(error) => {
                        eprintln!("FileTerm MCP: {error}");
                        view.update(cx, |ws, cx| ws.show_error(error.to_string(), cx));
                        false
                    }
                };
                view.update(cx, updates::on_startup);
                cx.on_window_closed(move |cx, id| {
                    if id == main.window_id() {
                        let workspace = view.read(cx);
                        workspace.finish_main_window_close(bridge_started);
                        cx.quit();
                    }
                })
                .detach();
            }),
            Err(err) => {
                eprintln!("FileTerm GPUI: {err:#}");
                cx.update(|cx| cx.quit());
            }
        })
        .detach();
        cx.activate(true);
    });
    Ok(())
}

fn initialize(cx: &mut App, store: &Store) -> WindowOptions {
    #[cfg(target_os = "linux")]
    cx.set_app_identity(fileterm_lib::runtime::GPUI_APP_IDENTIFIER, "FileTerm GPUI");
    gpui_kit::init(cx);
    #[cfg(target_os = "macos")]
    cx.set_window_appearance(native_appearance(&store.preferences));
    services::register(cx);
    // Avoid RGB fringes on dark surfaces regardless of the display's subpixel order.
    #[cfg(any(windows, target_os = "linux"))]
    cx.set_text_rendering_mode(gpui_kit::TextRenderingMode::Grayscale);
    #[cfg(windows)]
    motion::respect_system_settings(cx);
    cx.text_system()
        .add_fonts(include!(concat!(env!("OUT_DIR"), "/fonts.rs")))
        .expect("FileTerm fonts");
    #[cfg(target_os = "macos")]
    ui::detect_ui_family(cx.text_system());
    let (bounds, minimum) = window_geometry::initial(store, cx);
    WindowOptions {
        #[cfg(target_os = "linux")]
        app_id: Some(window_icon::app_id(cx.compositor_name()).into()),
        window_bounds: Some(bounds),
        window_min_size: Some(minimum),
        titlebar: Some(TitlebarOptions {
            title: Some(format!("FileTerm GPUI v{}", store.version()).into()),
            ..TitleBar::title_bar_options()
        }),
        ..TitleBar::window_options()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Page {
    Overview,
    Topology,
    Connections,
    Proxies,
    Commands,
    Keys,
    Background,
    Records,
    Transfers,
    VersionControl(usize),
    Settings,
}

struct Workspace {
    main_window: AnyWindowHandle,
    #[cfg(target_os = "macos")]
    traffic_light_top: Option<Pixels>,
    geometry_save: Option<Task<()>>,
    update_status: Value,
    #[cfg(windows)]
    update_task: Option<Task<()>>,
    exit_task: Option<Task<()>>,
    exit_checkpoint: Option<tokio::sync::OwnedMutexGuard<()>>,
    links: chrome::Links,
    terminal_colors: ui::TerminalColors,
    focus: FocusHandle,
    store: Store,
    dashboard: manager::dashboard::Dashboard,
    topology: topology::Topology,
    hosts: manager::hosts::Hosts,
    manager: Manager,
    commands: commands::Commands,
    library: library::Library,
    shortcuts: shortcuts::Shortcuts,
    settings: settings::Settings,
    editor: Option<Editor>,
    editor_window: Option<AnyWindowHandle>,
    forms: Vec<form_window::FormWindow>,
    editor_opening: bool,
    #[cfg(test)]
    embedded_editor: bool,
    approvals: VecDeque<approval::Pending>,
    prompts: prompts::Prompts,
    interactions: VecDeque<Interaction>,
    sessions: Sessions,
    zh: bool,
    palette: Palette,
    page: Page,
    entrance: motion::Entrance,
    sidebar_width: f32,
    home_width: f32,
    rail_width: f32,
    collapsed: bool,
    resizing: bool,
    focus_mode: bool,
    error: Option<String>,
    notices: status::Notices,
    last_input: Instant,
    password: Entity<InputState>,
    lock_ui: lock_screen::LockUi,
}

fn native_appearance(prefs: &Value) -> Option<WindowAppearance> {
    if prefs["followSystemTheme"] == true {
        None
    } else if prefs["theme"]
        .as_str()
        .is_some_and(|name| name.ends_with("light"))
    {
        Some(WindowAppearance::Light)
    } else {
        Some(WindowAppearance::Dark)
    }
}

fn palette_for(prefs: &Value, window: &Window) -> (Palette, ui::TerminalColors) {
    let light = matches!(
        native_appearance(prefs).unwrap_or_else(|| window.appearance()),
        WindowAppearance::Light | WindowAppearance::VibrantLight
    );
    let mode = if light { "light" } else { "dark" };
    let config = ui::presets::resolve(prefs, ui::presets::selected(prefs), mode);
    let family = config["baseThemeId"].as_str().unwrap_or("fileterm");
    let palette = Palette::new(&format!("{family}-{mode}")).with_preferences(prefs, &config);
    (palette, ui::TerminalColors::new(&config))
}

impl Workspace {
    fn finish_main_window_close(&self, bridge_started: bool) {
        let store = &self.store;
        if bridge_started {
            fileterm_lib::services::mcp::remove_runtime_descriptor(&store.app);
        }
        store.runtime.block_on(async {
            // OS teardown can bypass the normal quit action.
            if self.exit_task.is_none()
                && self.exit_checkpoint.is_none()
                && let Err(e) = fileterm_lib::services::transfers::shutdown(&store.app).await
            {
                eprintln!("FileTerm transfer shutdown: {e}");
            }
            fileterm_lib::commands::shutdown_session_workers(&store.app).await;
        });
        if self.exit_checkpoint.is_some()
            && let Err(e) = fileterm_lib::commands::app_remove_ui_state_item(
                store.app.clone(),
                tabs::state::KEY.into(),
            )
        {
            eprintln!("FileTerm tab state: {e}");
        }
    }

    fn replace_preferences(&mut self, prefs: Value, cx: &mut Context<Self>) {
        // AppKit owns the traffic lights. Clear its override when returning to system mode.
        #[cfg(target_os = "macos")]
        if native_appearance(&self.store.preferences) != native_appearance(&prefs) {
            cx.set_window_appearance(native_appearance(&prefs));
        }
        let interval_changed = self.store.preferences["topologyServiceProbeIntervalSeconds"]
            != prefs["topologyServiceProbeIntervalSeconds"];
        self.store.preferences = prefs;
        if interval_changed && self.page == Page::Topology {
            self.reset_topology_interval(cx);
        }
        self.sessions.refresh_history_limit(&self.store.preferences);
    }

    fn refresh_palette(&mut self, w: &Window, cx: &mut App) {
        (self.palette, self.terminal_colors) = palette_for(&self.store.preferences, w);
        self.palette.install(&self.store.preferences, cx);
    }

    fn new(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        window_geometry::watch_display(window, window_geometry::main_minimum(), cx);
        cx.observe_window_bounds(window, Self::schedule_geometry_save)
            .detach();
        let owner = cx.weak_entity();
        window.on_window_should_close(cx, move |w, cx| {
            owner
                .update(cx, |ws, cx| ws.request_close(false, w, cx))
                .is_err()
        });
        let zh = store.preferences["locale"] != "enUS";
        let (palette, terminal_colors) = palette_for(&store.preferences, window);
        palette.install(&store.preferences, cx);
        cx.observe_window_appearance(window, |this, window, cx| {
            #[cfg(windows)]
            motion::respect_system_settings(cx);
            this.refresh_palette(window, cx);
            cx.notify();
        })
        .detach();
        let password = cx.new(|cx| {
            InputState::new(window, cx).masked(true).placeholder(tr(
                zh,
                "输入密码以解锁",
                "Enter password to unlock",
            ))
        });
        cx.subscribe_in(
            &password,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if this.store.locked {
                    match event {
                        InputEvent::PressEnter { .. } => this.unlock(window, cx),
                        InputEvent::Change => {
                            this.lock_ui.clear_error();
                            cx.notify();
                        }
                        _ => {}
                    }
                }
            },
        )
        .detach();
        let focus = cx.focus_handle();
        if store.locked {
            cx.focus_view(&password, window);
        } else {
            focus.focus(window, cx);
        }
        cx.on_focus_lost(window, |this, window, cx| {
            if this.store.locked {
                cx.focus_view(&this.password, window);
            } else if window.focused(cx).is_none() {
                this.focus.focus(window, cx);
            }
        })
        .detach();
        cx.spawn_in(window, async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                if this
                    .update_in(cx, |this, window, cx| {
                        let timeout = Duration::from_secs(this.store.idle_lock_minutes as u64 * 60);
                        if this.store.has_lock_password
                            && !this.store.locked
                            && !timeout.is_zero()
                            && this.last_input.elapsed() >= timeout
                        {
                            this.lock(window, cx);
                        }
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        let sessions = Sessions::new(&store, window, cx);
        cx.on_blur(&sessions.focus, window, |ws, _, _| {
            ws.release_desktop_input()
        })
        .detach();
        cx.observe_window_activation(window, |ws, w, cx| {
            if !w.is_window_active() {
                ws.reset_dock_taps();
                ws.finish_workspace_resize(w, cx);
                ws.release_desktop_input()
            }
            cx.notify();
        })
        .detach();
        let mut view = Self {
            focus,
            main_window: window.window_handle(),
            #[cfg(target_os = "macos")]
            traffic_light_top: None,
            geometry_save: None,
            update_status: Value::Null,
            #[cfg(windows)]
            update_task: None,
            exit_task: None,
            exit_checkpoint: None,
            links: Default::default(),
            terminal_colors,
            shortcuts: shortcuts::Shortcuts::new(&store, window, cx),
            store,
            dashboard: manager::dashboard::Dashboard::new(window, cx, zh),
            topology: topology::Topology::new(zh, window, cx),
            hosts: Default::default(),
            manager: Manager::new(window, cx, zh),
            commands: commands::Commands::new(window, cx, zh),
            library: library::Library::new(window, cx, zh),
            settings: settings::Settings::new(window, cx, zh),
            editor: None,
            editor_window: None,
            forms: Vec::new(),
            editor_opening: false,
            #[cfg(test)]
            embedded_editor: false,
            approvals: VecDeque::new(),
            prompts: Default::default(),
            interactions: VecDeque::new(),
            sessions,
            zh,
            palette,
            page: Page::Overview,
            entrance: motion::Entrance::home(),
            sidebar_width: 220.,
            home_width: 220.,
            rail_width: 220.,
            collapsed: false,
            resizing: false,
            focus_mode: false,
            error: None,
            notices: Default::default(),
            last_input: Instant::now(),
            password,
            lock_ui: Default::default(),
        };
        view.load_fonts(cx);
        view.load_manager(Page::Connections, cx);
        view.restore_tab_state(cx);
        view.observe_layout(cx);
        view.restore_panel_preferences(cx);
        cx.observe_self(Self::observe_notices).detach();
        cx.observe_self(Self::close_hidden_failure).detach();
        view
    }

    fn lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.store.has_lock_password || self.store.locked || self.password_removed_before_lock()
        {
            return;
        }
        self.lock_ui.clear_error();
        self.password.update(cx, |input, cx| {
            input.set_value("", window, cx);
            input.set_placeholder(
                tr(self.zh, "输入密码以解锁", "Enter password to unlock"),
                window,
                cx,
            );
        });
        self.settings.clear_secrets();
        self.sessions.clear_copilot();
        self.sessions.versions.clear();
        self.clear_transfer_board();
        self.sessions.line_paste = None;
        self.clear_terminal_composition();
        self.cancel_prompts();
        self.retire_key_imports();
        for prompt in &mut self.interactions {
            if prompt.owner == window.window_handle() {
                prompt.lock(window, cx);
            } else {
                let _ = prompt.owner.update(cx, |_, w, cx| prompt.lock(w, cx));
            }
        }
        self.store.lock();
        self.stop_hidden_serial_activity();
        // A checkpoint may finish after unlock. Retire only the UI continuation.
        #[cfg(windows)]
        {
            self.update_task = None;
        }
        self.exit_task = None;
        for doc in self.forms.iter().filter_map(|f| f.document()) {
            doc.update(cx, |d, _| {
                d.close_after_save = false;
                d.quit_after_save = false;
                d.discard_quit = Default::default();
            });
        }
        for item in &mut self.approvals {
            item.acknowledged = false;
        }
        window.close_all_dialogs(cx);
        for child in self.forms.iter().filter_map(|form| form.handle) {
            let _ = child.update(cx, |_, w, cx| w.close_all_dialogs(cx));
        }
        if let Some(child) = self.editor_window {
            let _ = child.update(cx, |_, w, cx| w.close_all_dialogs(cx));
        }
        self.error = None;
        self.resizing = false;
        cx.focus_view(&self.password, window);
        cx.notify();
    }

    fn show_error(&mut self, error: String, cx: &mut Context<Self>) {
        if !self.store.locked {
            self.error = Some(error);
        }
        cx.notify();
    }

    fn can_navigate(&self) -> bool {
        !self.store.locked
            && (self.editor.is_none() || self.editor_window.is_some())
            && self.active_prompt(self.main_window).is_none()
            && self.approvals.is_empty()
    }

    fn change_ui_zoom(&mut self, step: i32, w: &mut Window, cx: &mut Context<Self>) {
        if self.store.preferences["uiZoomLocked"] == true {
            return;
        }
        let current = self.store.preferences["uiZoomPercent"]
            .as_i64()
            .unwrap_or(100);
        let value = if step == 0 {
            100
        } else {
            (current + i64::from(step) * 10).clamp(80, 200)
        };
        self.set_preference(serde_json::json!({"uiZoomPercent": value}), w, cx);
    }

    fn navigate(&mut self, page: Page, cx: &mut Context<Self>) {
        if !self.can_navigate() {
            return;
        }
        if page == Page::Transfers {
            self.sessions.transfer_queue = false;
        }
        let previous = self.sessions.select_local(page);
        self.reveal_tab(self.sessions.home);
        if self.page != page {
            if self.page == Page::Settings {
                self.settings.clear_secrets();
            }
            self.entrance = if previous == page {
                Default::default()
            } else {
                motion::Entrance::between(previous, page)
            };
        }
        self.page = page;
        self.error = None;
        if page == Page::Topology {
            self.load_topology(cx);
        }
        if matches!(page, Page::Connections | Page::Commands) {
            self.load_manager(self.page, cx);
        }
        if matches!(
            page,
            Page::Proxies | Page::Keys | Page::Background | Page::Records | Page::Transfers
        ) {
            self.load_library(cx);
        }
        cx.notify();
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(any(windows, target_os = "linux"))]
        window_icon::sync(&self.store.preferences["appIcon"], window, cx);
        #[cfg(any(windows, target_os = "macos", target_os = "linux"))]
        tray::sync(self.zh, &self.store.preferences, cx);
        if window.window_handle() == self.main_window {
            #[cfg(target_os = "linux")]
            window_icon::sync_launcher(&self.store.preferences["appIcon"], window, cx);
            #[cfg(all(any(windows, target_os = "macos"), not(test)))]
            {
                let variant = self.store.preferences["appIcon"]
                    .as_str()
                    .unwrap_or("glass-light");
                let icon = window.use_state(cx, |_, _| String::new());
                if icon.read(cx) != variant {
                    icon.update(cx, |current, _| variant.clone_into(current));
                    #[cfg(windows)]
                    fileterm_lib::refresh_windows_shortcuts(&self.store.app, variant);
                    #[cfg(target_os = "macos")]
                    if let Err(error) = fileterm_lib::apply_dock_icon(&self.store.app, variant) {
                        fileterm_lib::services::logging::warn(&self.store.app, "app-icon", error);
                    }
                }
            }
            self.stop_hidden_serial_activity();
            self.sync_tools(window);
            let viewport =
                crate::ui::design(window.viewport_size().width) - self.tools_reserved_width();
            self.fit_navigation(viewport);
            self.fit_session_panes(viewport);
        }
        let p = self.palette;
        let mut root = div()
            .track_focus(&self.focus)
            .font(ui::ui_font(&self.store.preferences))
            .relative()
            .size_full()
            .flex()
            .flex_col()
            .bg(p.bg)
            .text_color(p.text)
            .text_size(crate::ui::text(13.))
            .line_height(crate::ui::text(20.))
            .overflow_hidden()
            .capture_key_down(cx.listener(|this, event: &KeyDownEvent, w, cx| {
                this.last_input = Instant::now();
                if w.window_handle() != this.main_window {
                    if !this.store.locked
                        && this
                            .forms
                            .iter()
                            .any(|f| f.kind == "settings" && f.handle == Some(w.window_handle()))
                    {
                        let shortcut =
                            shortcuts::shortcut_event(event, cfg!(windows) && w.modifiers().shift);
                        this.record_shortcut(&shortcut, w, cx);
                    }
                    return;
                }
                this.sessions.line_paste = None;
                if !event.is_held {
                    this.interrupt_dock_tap();
                }
                let shortcut =
                    shortcuts::shortcut_event(event, cfg!(windows) && w.modifiers().shift);
                if this.store.locked {
                    if !w.has_active_dialog(cx)
                        && !event.is_held
                        && this.shortcuts.model.action(&shortcut) == Some("quit")
                    {
                        this.request_close(true, w, cx);
                        cx.stop_propagation();
                    }
                    return;
                }
                if this.sessions.desktop_expanded()
                    && event.keystroke.key == "escape"
                    && event.keystroke.modifiers.shift
                    && !w.has_active_dialog(cx)
                    && this.can_navigate()
                {
                    this.leave_desktop_view(w, cx);
                    cx.stop_propagation();
                    return;
                }
                if !this.approvals.is_empty() || this.desktop_captures(w) {
                    return;
                }
                if !this.record_shortcut(&shortcut, w, cx) {
                    this.tab_shortcut(&shortcut, w, cx);
                }
            }))
            .capture_any_mouse_down(cx.listener(|this, _, _, _| this.last_input = Instant::now()))
            .on_scroll(cx.listener(|this, _, _, _| this.last_input = Instant::now()))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, window, cx| {
                this.last_input = Instant::now();
                if window.window_handle() == this.main_window && this.track_pane_resize(event, cx) {
                    return;
                }
                if !event.dragging() {
                    this.resizing = false;
                } else if this.resizing {
                    let width = crate::ui::design(event.position.x);
                    this.resize_navigation(
                        width,
                        crate::ui::design(window.viewport_size().width)
                            - this.tools_reserved_width(),
                    );
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, w, cx| {
                    if w.window_handle() == this.main_window {
                        this.finish_workspace_resize(w, cx);
                    }
                }),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|ws, _, w, cx| ws.finish_workspace_resize(w, cx)),
            );
        #[cfg(target_os = "macos")]
        if window.window_handle() != self.main_window {
            root = root.key_context("FileTermChild");
        }
        if let Some(index) = self
            .forms
            .iter()
            .position(|form| form.handle == Some(window.window_handle()))
        {
            self.sync_child_title(Some(index), window, cx);
            if self.store.locked {
                return root.child(self.locked_child(window, cx));
            }
            return root.child(self.form_panel(index, window, cx));
        }
        if self.editor_window == Some(window.window_handle()) {
            self.sync_child_title(None, window, cx);
            if self.store.locked {
                return root.child(self.locked_child(window, cx));
            }
            if self.editor.is_some() {
                root = root.child(self.editor_panel(window, cx));
            }
            if self.active_prompt(window.window_handle()).is_some() {
                root = root.child(self.interaction(window, cx));
            }
            return root;
        }
        #[cfg(target_os = "macos")]
        if window.window_handle() == self.main_window {
            self.sync_traffic_lights(window);
        }
        self.sync_desktop(window, cx);
        let mut shell = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full();
        if !cfg!(target_os = "macos") && !self.sessions.desktop_expanded() {
            shell = shell.child(self.menubar(window, cx));
        }
        self.sync_transfer_center();
        self.sync_version_activation(window, cx);
        if self.store.locked || self.sessions.active.is_none() || self.sessions.inspector.is_some()
        {
            self.sessions.entrance.interrupt();
        }
        if self.store.locked {
            root = root.child(shell.child(self.lock_screen(window, cx)));
        } else {
            if self.sessions.active.is_some() {
                self.entrance = Default::default();
                shell = shell.child(self.connected_view(window, cx));
            } else {
                shell = shell.child(self.tabs(window, cx));
                self.entrance.tick(window, cx);
                let body = match self.page {
                    Page::VersionControl(index) => {
                        self.version_page(index, window, cx).into_any_element()
                    }
                    Page::Transfers => self.transfer_page(window, cx).into_any_element(),
                    Page::Topology => self.topology_page(window, cx).into_any_element(),
                    Page::Overview if self.server_mode() => {
                        self.dashboard(window, cx).into_any_element()
                    }
                    Page::Overview => self.overview(window, cx).into_any_element(),
                    Page::Connections => self.manager(self.page, window, cx).into_any_element(),
                    Page::Settings => self.settings(window, cx).into_any_element(),
                    Page::Commands => self.command_page(window, cx).into_any_element(),
                    _ => self.library_page(window, cx).into_any_element(),
                };
                shell = shell.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .when(
                            self.server_mode()
                                || !matches!(self.page, Page::Transfers | Page::VersionControl(_)),
                            |d| d.child(self.sidebar(cx)),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .relative()
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_hidden()
                                        .child(body)
                                        .children(self.status_banner(cx)),
                                )
                                .when(
                                    matches!(self.page, Page::Transfers | Page::VersionControl(_)),
                                    |d| d.child(self.transfer_strip(None, window, cx)),
                                )
                                .when(
                                    !matches!(self.page, Page::Transfers | Page::VersionControl(_))
                                        && !(self.server_mode() && self.page == Page::Overview),
                                    |d| d.child(self.footer(cx)),
                                ),
                        ),
                );
            }
            root = root.child(self.attach_tools(shell, window, cx));
            if let Some(center) = self.transfer_center(window, cx) {
                root = root.child(center);
            }
            if self.editor.is_some() && self.editor_window.is_none() && !self.editor_opening {
                root = root.child(self.editor(window, cx));
            }
            if self.active_prompt(window.window_handle()).is_some() {
                root = root.child(self.interaction(window, cx));
            } else if !self.approvals.is_empty() && !window.has_active_dialog(cx) {
                root = root.child(self.approval(window, cx));
            }
        }
        root
    }
}
