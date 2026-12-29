mod chrome;
mod commands;
mod editor;
mod editor_window;
mod file_editor;
mod form_window;
mod interaction;
mod library;
mod manager;
mod motion;
mod overview;
mod scroll;
mod session;
mod settings;
mod shortcuts;
mod store;
mod tabs;
mod topology;
mod ui;
#[cfg(test)]
mod visual;
#[cfg(windows)]
mod window_icon;

use editor::Editor;
use gpui_kit::{
    component::{
        TitleBar, WindowExt,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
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

fn main() -> Result<(), String> {
    let store = Store::open()?;
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            let options = initialize(cx, &store);
            let opening = gpui_kit::open_window(options, cx, move |window, cx| {
                cx.new(|cx| Workspace::new(store, window, cx))
            });
            cx.spawn(async move |cx| match opening.await {
                Ok((main, view)) => cx.update(|cx| {
                    cx.on_window_closed(move |cx, id| {
                        if id == main.window_id() {
                            let store = &view.read(cx).store;
                            store.runtime.block_on(async {
                                if let Err(e) =
                                    fileterm_lib::services::transfers::shutdown(&store.app).await
                                {
                                    eprintln!("FileTerm transfer shutdown: {e}");
                                }
                                fileterm_lib::commands::shutdown_session_workers(&store.app).await;
                            });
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
    gpui_kit::init(cx);
    #[cfg(windows)]
    {
        cx.set_text_rendering_mode(TextRenderingMode::Grayscale);
        motion::respect_system_settings(cx);
    }
    cx.text_system()
        .add_fonts(vec![
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/harmonyos-sans/HarmonyOS_Sans.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/harmonyos-sans/HarmonyOS_Sans_SC.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/jetbrains-mono/JetBrainsMono-400.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/jetbrains-mono/JetBrainsMono-500.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/jetbrains-mono/JetBrainsMono-600.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/jetbrains-mono/JetBrainsMono-700.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/inter/Inter-normal-400.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/inter/Inter-normal-500.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/inter/Inter-normal-600.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/inter/Inter-normal-700.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/noto-sans-sc/NotoSansSC-Variable.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/cascadia-code/CascadiaCode.ttf"
            )),
            Cow::Borrowed(include_bytes!(
                "../../src/renderer/assets/fonts/text/outfit/Outfit-700.ttf"
            )),
        ])
        .expect("FileTerm fonts");
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
            None,
            size(px(1280.), px(820.)),
            cx,
        ))),
        window_min_size: Some(size(px(800.), px(540.))),
        titlebar: Some(TitlebarOptions {
            title: Some(format!("FileTerm GPUI v{}", store.version()).into()),
            ..TitleBar::title_bar_options()
        }),
        ..TitleBar::window_options()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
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
    Settings,
}

struct Workspace {
    main_window: AnyWindowHandle,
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
    interactions: VecDeque<Interaction>,
    sessions: Sessions,
    zh: bool,
    palette: Palette,
    page: Page,
    entrance: motion::Entrance,
    sidebar_width: f32,
    collapsed: bool,
    resizing: bool,
    focus_mode: bool,
    error: Option<String>,
    last_input: Instant,
    password: Entity<InputState>,
}

fn palette_for(prefs: &Value, window: &Window) -> (Palette, ui::TerminalColors) {
    let light = if prefs["followSystemTheme"] == true {
        matches!(
            window.appearance(),
            WindowAppearance::Light | WindowAppearance::VibrantLight
        )
    } else {
        prefs["theme"]
            .as_str()
            .is_some_and(|s| s.ends_with("light"))
    };
    let mode = if light { "light" } else { "dark" };
    let config = ui::presets::resolve(prefs, ui::presets::selected(prefs), mode);
    let family = config["baseThemeId"].as_str().unwrap_or("fileterm");
    let palette = Palette::new(&format!("{family}-{mode}")).with_preferences(prefs, &config);
    (palette, ui::TerminalColors::new(&config))
}

impl Workspace {
    fn refresh_palette(&mut self, w: &Window, cx: &mut App) {
        (self.palette, self.terminal_colors) = palette_for(&self.store.preferences, w);
        self.palette.install(&self.store.preferences, cx);
    }

    fn new(store: Store, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let owner = cx.weak_entity();
        window.on_window_should_close(cx, move |_, cx| {
            owner
                .update(cx, |ws, cx| ws.allow_main_close(cx))
                .unwrap_or(true)
        });
        let zh = store.preferences["locale"] != "enUS";
        let (palette, terminal_colors) = palette_for(&store.preferences, window);
        palette.install(&store.preferences, cx);
        cx.observe_window_appearance(window, |this, window, cx| {
            this.refresh_palette(window, cx);
            cx.notify();
        })
        .detach();
        let password = cx.new(|cx| {
            InputState::new(window, cx).masked(true).placeholder(tr(
                zh,
                "锁屏密码",
                "Lock password",
            ))
        });
        cx.subscribe_in(
            &password,
            window,
            |this, _, event: &InputEvent, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) && this.store.locked {
                    this.unlock(window, cx);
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
        cx.observe_window_activation(window, |ws, w, _| {
            if !w.is_window_active() {
                ws.release_desktop_input()
            }
        })
        .detach();
        let mut view = Self {
            focus,
            main_window: window.window_handle(),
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
            interactions: VecDeque::new(),
            sessions,
            zh,
            palette,
            page: Page::Overview,
            entrance: motion::Entrance::home(),
            sidebar_width: 220.,
            collapsed: false,
            resizing: false,
            focus_mode: false,
            error: None,
            last_input: Instant::now(),
            password,
        };
        view.load_fonts(cx);
        view.load_manager(Page::Connections, cx);
        view
    }

    fn lock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.settings.clear_secrets();
        self.sessions.clear_copilot();
        self.clear_transfer_board();
        self.store.lock();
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

    fn unlock(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let password = self.password.read(cx).value().to_string();
        self.password
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.error = self.store.unlock(password).err();
        self.load_fonts(cx);
        if !self.store.locked
            && let Some(i) = self.interactions.front()
        {
            if let Some(child) = self.editor_window {
                let _ = child.update(cx, |_, w, cx| i.focus(w, cx));
            } else {
                i.focus(window, cx);
            }
        }
        self.last_input = Instant::now();
        cx.notify();
    }

    fn show_error(&mut self, error: String, cx: &mut Context<Self>) {
        if !self.store.locked {
            self.error = Some(error);
        }
        cx.notify();
    }

    fn can_navigate(&self) -> bool {
        !self.store.locked && self.editor.is_none() && self.interactions.is_empty()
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
        self.sessions.select_local(page);
        self.reveal_tab(self.sessions.home);
        if self.page != page {
            if self.page == Page::Settings {
                self.settings.clear_secrets();
            }
            self.entrance = motion::Entrance::between(self.page, page);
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

    fn lock_screen(&self, cx: &mut Context<Self>) -> Div {
        div().flex().flex_1().items_center().justify_center().child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .w(crate::ui::unit(310.))
                .child(div().text_size(crate::ui::text(22.)).child("FileTerm"))
                .child(Input::new(&self.password))
                .child(
                    Button::new("unlock")
                        .primary()
                        .label(tr(self.zh, "解锁", "Unlock"))
                        .on_click(cx.listener(|this, _, w, cx| this.unlock(w, cx))),
                ),
        )
    }
}

impl Render for Workspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        #[cfg(windows)]
        window_icon::sync(&self.store.preferences["appIcon"], window, cx);
        self.fit_session_panes(crate::ui::design(window.viewport_size().width));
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
                if this.desktop_captures(w) {
                    return;
                }
                if !this
                    .forms
                    .iter()
                    .any(|form| form.handle == Some(w.window_handle()))
                    && !this.record_shortcut(event, w, cx)
                {
                    this.tab_shortcut(event, w, cx);
                }
            }))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.last_input = Instant::now()),
            )
            .on_scroll(cx.listener(|this, _, _, _| this.last_input = Instant::now()))
            .on_mouse_move(cx.listener(|this, event: &MouseMoveEvent, _, cx| {
                this.last_input = Instant::now();
                if this.resizing && event.dragging() {
                    let width = crate::ui::design(event.position.x);
                    if !this.server_mode() {
                        this.collapsed = width < 120.;
                    }
                    this.sidebar_width = width.clamp(190., 360.);
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|this, _, _, _| this.resizing = false),
            );
        if let Some(index) = self
            .forms
            .iter()
            .position(|form| form.handle == Some(window.window_handle()))
        {
            if self.store.locked {
                return root.items_center().justify_center().child(tr(
                    self.zh,
                    "请先解锁 FileTerm",
                    "Unlock FileTerm first",
                ));
            }
            return root.child(self.form_panel(index, window, cx));
        }
        if self.editor_window == Some(window.window_handle()) {
            if self.store.locked {
                return root.items_center().justify_center().child(tr(
                    self.zh,
                    "请先解锁 FileTerm",
                    "Unlock FileTerm first",
                ));
            }
            if self.editor.is_some() {
                root = root.child(self.editor_panel(window, cx));
            }
            if !self.interactions.is_empty() {
                root = root.child(self.interaction(window, cx));
            }
            return root;
        }
        if !cfg!(target_os = "macos") {
            root = root.child(self.menubar(window, cx));
        }
        self.sync_desktop(window, cx);
        if self.store.locked {
            root = root.child(self.lock_screen(cx));
        } else {
            if self.sessions.active.is_some() {
                root = root.child(self.connected_view(window, cx));
            } else {
                root = root.child(self.tabs(cx));
                self.entrance.tick(window, cx);
                let body = match self.page {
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
                root = root.child(
                    div()
                        .flex()
                        .flex_1()
                        .min_h_0()
                        .when(!self.focus_mode || self.server_mode(), |d| {
                            d.child(self.sidebar(cx))
                        })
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
                                        .child(body),
                                )
                                .when(!self.server_mode(), |d| d.child(self.footer())),
                        ),
                );
            }
            if self.editor.is_some() && self.editor_window.is_none() && !self.editor_opening {
                root = root.child(self.editor(window, cx));
            }
            if !self.interactions.is_empty() && self.editor_window.is_none() {
                root = root.child(self.interaction(window, cx));
            }
        }
        if let Some(err) = &self.error {
            root = root.child(
                div()
                    .absolute()
                    .bottom_8()
                    .right_6()
                    .max_w(crate::ui::unit(490.))
                    .bg(p.card)
                    .rounded_lg()
                    .shadow_lg()
                    .border_1()
                    .border_color(p.border)
                    .pl_4()
                    .py_2()
                    .flex()
                    .gap_2()
                    .items_center()
                    .text_color(p.danger)
                    .child(div().flex_1().child(err.clone()))
                    .child(
                        Button::new("dismiss-error")
                            .ghost()
                            .accessibility_label(tr(self.zh, "关闭", "Close"))
                            .child(icon("app-close", 14., p.text))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.error = None;
                                cx.notify()
                            })),
                    ),
            );
        }
        root
    }
}
