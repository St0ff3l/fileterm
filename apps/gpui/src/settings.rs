mod about;
pub(crate) mod agent;
mod appearance;
#[cfg(all(test, target_os = "macos"))]
pub(crate) use appearance::capture_icon_choices;
mod bindings;
mod colors;
mod controls;
mod events;
mod fonts;
#[cfg(any(target_os = "linux", test))]
pub(crate) mod linux;
pub(crate) mod metrics;
mod preferences;
pub(crate) mod providers;
mod security;
mod services;
mod sync;
mod terminal;
#[cfg(test)]
mod tests;
mod theme;
pub(crate) mod updates;
mod workspace;

use crate::ui::unit;
use crate::{Page, Palette, Workspace, chrome::HoverButton, icon, scroll, tr};
use fileterm_lib::commands;
use gpui_kit::{
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        input::{InputEvent, InputState},
    },
    prelude::*,
    *,
};
use serde_json::{Value, json};
use std::collections::HashMap;

#[derive(Clone, Copy)]
struct Tab {
    key: &'static str,
    glyph: &'static str,
    zh: &'static str,
    en: &'static str,
    terms: &'static str,
}

impl Tab {
    fn matches(&self, query: &str, zh: bool) -> bool {
        query.is_empty()
            || format!("{} {}", tr(zh, self.zh, self.en), self.terms)
                .to_lowercase()
                .contains(query)
    }
}

// Preserve the order and search vocabulary of settings-modal/constants.tsx.
const TABS: &[Tab] = &[
    Tab {
        key: "interface",
        glyph: "material-palette",
        zh: "外观与布局",
        en: "Appearance & Layout",
        terms: "appearance theme follow system 跟随系统 浅色 深色 color font ui window startup size menu bar tray icon macos layout tab tabs host group row compact height titlebar file panel file icon theme fileterm monochrome jetbrains version control git svn 外观 界面 主题 颜色 字体 窗口 启动 大小 菜单栏 托盘 图标 布局 标签 标签页 二级 主机 分组 单行 紧凑 高度 标题栏 文件区域 文件图标主题 版本控制 版本控制图标主题 单色 彩色 interface 缩放 字号",
    },
    Tab {
        key: "workspace",
        glyph: "app-workspace-mode",
        zh: "工作模式",
        en: "Workspace Mode",
        terms: "work mode workspace mode standard mode server management multi-server overview recent connections quick actions 默认模式 多服务器管理模式 概览内容 连接统计 最近使用 所有连接 快速操作",
    },
    Tab {
        key: "terminal",
        glyph: "app-terminal-file",
        zh: "终端",
        en: "Terminal",
        terms: "terminal display renderer dom webgl font weight zoom scrollback unlimited mouse copy on select right-click paste local shell powershell pwsh bash zsh fish nushell 终端显示 渲染器 字重 终端缩放 回看行数 不限行数 鼠标 左键 选中复制 右键粘贴 本地终端 本地 shell 行高",
    },
    Tab {
        key: "shortcuts",
        glyph: "app-keyboard",
        zh: "快捷键",
        en: "Shortcuts",
        terms: "shortcuts keyboard hotkeys tab close quit copy paste split zoom cmd ctrl 快捷键 键盘 切换 标签页 终端 新建 关闭 退出 分屏 缩放 复制 粘贴 查找",
    },
    Tab {
        key: "ai",
        glyph: "material-auto_awesome",
        zh: "AI",
        en: "AI",
        terms: "ai provider model api key openai anthropic 模型 服务 密钥",
    },
    Tab {
        key: "agent",
        glyph: "app-terminal-file",
        zh: "MCP / CLI",
        en: "MCP / CLI",
        terms: "agent mcp cli command tool automation 代理 命令 工具",
    },
    Tab {
        key: "connections",
        glyph: "material-settings_ethernet",
        zh: "连接默认值",
        en: "Connection Defaults",
        terms: "autocomplete completion suggestions 命令 补全 候选 connection ssh sftp ftp telnet reconnect resource monitor sftp download sftp read-ahead concurrent 连接 默认值 重连 监控 下载 sftp 并发预读 gpu",
    },
    Tab {
        key: "security",
        glyph: "app-shield-check",
        zh: "会话安全",
        en: "Session Security",
        terms: "security session lock password backup credentials safe 安全 会话 锁屏 密码 备份 凭据",
    },
    Tab {
        key: "sync",
        glyph: "material-cloud_sync",
        zh: "配置同步",
        en: "Config Sync",
        terms: "sync webdav s3 backup cloud configuration 同步 备份 云端",
    },
    Tab {
        key: "updates",
        glyph: "material-system_update_alt",
        zh: "应用更新",
        en: "App Updates",
        terms: "update release version beta stable route proxy mirror 更新 版本 发布 线路 代理 测速",
    },
    Tab {
        key: "logs",
        glyph: "material-description",
        zh: "日志",
        en: "Logs",
        terms: "log diagnostics category performance ssh monitoring transfer 日志 诊断 分类 开关 性能 监控 传输",
    },
    Tab {
        key: "language",
        glyph: "material-translate",
        zh: "语言 Language",
        en: "Language",
        terms: "language locale chinese english 中文 英文 语言",
    },
    Tab {
        key: "about",
        glyph: "material-info",
        zh: "关于",
        en: "About",
        terms: "about fileterm system platform version license open source fig 关于 系统 平台 版本 许可 开源",
    },
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
struct Ticket {
    tab: &'static str,
    generation: u64,
    sequence: u64,
    action: &'static str,
}

pub(crate) struct Settings {
    pending: HashMap<&'static str, Ticket>,
    sequence: u64,
    removal: Option<security::Removal>,
    focus_backup: bool,
    tab_focus: HashMap<&'static str, FocusHandle>,
    tab: &'static str,
    search: Entity<InputState>,
    fields: HashMap<&'static str, Entity<InputState>>,
    field_conflicts: HashMap<&'static str, String>,
    field_focus: Option<&'static str>,
    draft: Value,
    initial_lock_enabled: bool,
    feedback: Option<String>,
    shortcut_blur: Option<Subscription>,
    generation: u64,
    advanced: bool,
    color_sections: [bool; 2],
    editing_theme: Option<String>,
    theme_epoch: u64,
    fonts: fonts::Fonts,
    #[cfg(any(target_os = "linux", test))]
    linux: linux::State,
    sync: sync::SyncState,
    ai: providers::Form,
    providers: Option<Vec<fileterm_lib::services::ai::AiProviderSummary>>,
}

impl Settings {
    pub(crate) fn new(window: &mut Window, cx: &mut Context<Workspace>, zh: bool) -> Self {
        let search = cx.new(|cx| {
            InputState::new(window, cx).placeholder(tr(zh, "筛选设置...", "Filter settings..."))
        });
        cx.subscribe(&search, |ws, field, ev: &InputEvent, cx| {
            if matches!(ev, InputEvent::Change) {
                let q = field.read(cx).value().trim().to_lowercase();
                if !TABS
                    .iter()
                    .any(|t| t.key == ws.settings.tab && t.matches(&q, ws.zh))
                    && let Some(tab) = TABS.iter().find(|t| t.matches(&q, ws.zh))
                {
                    ws.settings.select(tab.key);
                }
                cx.notify();
            }
        })
        .detach();
        Self {
            pending: HashMap::new(),
            sequence: 0,
            removal: None,
            focus_backup: false,
            tab_focus: TABS
                .iter()
                .map(|t| (t.key, cx.focus_handle().tab_stop(true)))
                .collect(),
            tab: "interface",
            search,
            fields: HashMap::new(),
            field_conflicts: HashMap::new(),
            field_focus: None,
            draft: Value::Null,
            initial_lock_enabled: false,
            feedback: None,
            shortcut_blur: None,
            generation: 0,
            advanced: false,
            color_sections: [false; 2],
            editing_theme: None,
            theme_epoch: 0,
            fonts: Default::default(),
            #[cfg(any(target_os = "linux", test))]
            linux: Default::default(),
            sync: Default::default(),
            ai: Default::default(),
            providers: None,
        }
    }

    pub(crate) fn clear_secrets(&mut self) {
        self.focus_backup = false;
        #[cfg(any(target_os = "linux", test))]
        self.linux.leave();
        self.sync.clear();
        self.ai = Default::default();
        self.theme_epoch += 1;
        self.providers = None;
        self.fields.clear();
        self.field_conflicts.clear();
        self.field_focus = None;
        self.editing_theme = None;
        self.draft = Value::Null;
        self.feedback = None;
        self.shortcut_blur = None;
        self.generation += 1;
    }
    fn pending(&self) -> bool {
        self.pending.contains_key(self.tab)
    }
    fn begin(&mut self, action: &'static str) -> Option<Ticket> {
        if self.pending() {
            return None;
        }
        self.sequence += 1;
        let ticket = Ticket {
            action,
            tab: self.tab,
            generation: self.generation,
            sequence: self.sequence,
        };
        self.pending.insert(self.tab, ticket);
        self.feedback = None;
        Some(ticket)
    }
    fn release(&mut self, ticket: Ticket) -> bool {
        if self.pending.get(ticket.tab) != Some(&ticket) {
            return false;
        }
        self.pending.remove(ticket.tab);
        self.tab == ticket.tab && self.generation == ticket.generation
    }
    fn move_tab(&mut self, key: &str, zh: bool, cx: &App) -> bool {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let tabs = TABS
            .iter()
            .filter(|tab| tab.matches(&query, zh))
            .collect::<Vec<_>>();
        if tabs.is_empty() {
            return false;
        }
        let current = tabs.iter().position(|tab| tab.key == self.tab).unwrap_or(0);
        let n = tabs.len();
        let index = match key {
            "up" | "left" => (current + n - 1) % n,
            "down" | "right" => (current + 1) % n,
            "home" => 0,
            "end" => n - 1,
            _ => return false,
        };
        self.select(tabs[index].key);
        true
    }
    #[cfg(all(test, any(windows, target_os = "macos")))]
    pub(crate) fn preview_tab(&mut self, tab: &'static str, data: &Value) {
        self.select(tab);
        self.draft = match tab {
            "security" => data["security"].clone(),
            "terminal" => json!({"shells":data["shells"]}),
            "updates" => json!({}),
            _ => unreachable!(),
        };
    }
    fn select(&mut self, key: &'static str) {
        if self.tab != key {
            self.clear_secrets();
            self.tab = key;
        }
    }
    fn text(&self, key: &str, cx: &App) -> String {
        self.fields
            .get(key)
            .map(|v| v.read(cx).value().to_string())
            .or_else(|| self.field_conflicts.get(key).cloned())
            .unwrap_or_default()
    }

    fn defer_conflicted_field(&mut self, key: &str, zh: bool) -> bool {
        if !self.field_conflicts.contains_key(key) {
            return false;
        }
        self.feedback = Some(tr(zh, "该设置已在其他窗口更改。草稿已保留，按 Enter 确认覆盖。", "This setting changed in another window. Your draft is preserved; press Enter to overwrite.").into());
        true
    }
}

impl Workspace {
    pub(crate) fn settings_visible(&self) -> bool {
        self.page == Page::Settings || self.forms.iter().any(|f| f.kind == "settings")
    }
    fn settings_current(&self, generation: u64) -> bool {
        self.settings_visible() && !self.store.locked && self.settings.generation == generation
    }
    pub(crate) fn set_preference(&mut self, patch: Value, w: &mut Window, cx: &mut Context<Self>) {
        self.persist_preference(patch, w, cx);
    }
    fn persist_preference(&mut self, patch: Value, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.store.locked {
            return false;
        }
        match self.try_persist_preference(patch, w, cx) {
            Ok(()) => true,
            Err(error) => {
                self.show_error(error, cx);
                false
            }
        }
    }

    fn try_persist_preference(
        &mut self,
        patch: Value,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let local = events::LocalEdit::from_patch(&patch);
        let input = serde_json::from_value(patch).map_err(|e| e.to_string())?;
        let prefs = {
            // Saving Exec or monitoring defaults also schedules backend
            // monitor cleanup. The GPUI foreground is outside Tokio.
            let _runtime = self.store.runtime.enter();
            commands::app_set_ui_preferences(self.store.app.clone(), input)
                .map_err(|e| e.to_string())?
        };
        let value = serde_json::to_value(prefs).map_err(|e| e.to_string())?;
        self.apply_settings_preferences(value, local, w, cx);
        Ok(())
    }

    pub fn settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let zh = self.zh;
        let p = self.palette;
        let width = crate::ui::design(w.viewport_size().width)
            - if w.window_handle() != self.main_window || self.focus_mode || self.collapsed {
                0.
            } else {
                self.sidebar_width
            };
        let narrow = width < 715.;
        let compact = width < 565.;
        let filter = tr(zh, "筛选设置...", "Filter settings...");
        let input = self.settings.search.clone();
        let query = input.read(cx).value().trim().to_lowercase();
        let standalone = w.window_handle() != self.main_window;
        let header = if standalone {
            let search = self.workspace_search(&input, width, filter, w, cx);
            self.standalone_header(Page::Settings, search, cx)
        } else {
            let search = self.manager_search(&input, width, filter, w, cx);
            div()
                .flex()
                .items_center()
                .pt(unit(8.))
                .pb(unit(16.))
                .pr(unit(if narrow { 0. } else { 12. }))
                .gap(unit(12.))
                .flex_shrink_0()
                .child(icon("material-settings", 26., p.highlight))
                .child(
                    div()
                        .flex_1()
                        .truncate()
                        .text_size(crate::ui::text(if narrow { 20. } else { 24. }))
                        .line_height(crate::ui::text(30.))
                        .child(tr(zh, "设置", "Settings")),
                )
                .child(search)
        };
        let mut links = div()
            .flex()
            .flex_col()
            .gap(unit(4.))
            .py(unit(18.))
            .px(unit(if compact { 6. } else { 12. }));
        let mut count = 0;
        for tab in TABS.iter().filter(|tab| tab.matches(&query, zh)) {
            count += 1;
            let title = tr(zh, tab.zh, tab.en);
            let active = self.settings.tab == tab.key;
            let button = div()
                .id(format!("settings-{}", tab.key))
                .role(Role::Tab)
                .aria_label(title)
                .aria_selected(active)
                .track_focus(&self.settings.tab_focus[tab.key])
                .cursor_pointer()
                .flex()
                .items_center()
                .gap(unit(12.))
                .min_h(unit(40.))
                .py(unit(8.))
                .flex_shrink_0()
                .w_full()
                .rounded(unit(8.))
                .pl(unit(if compact || active { 10. } else { 14. }))
                .when(active, |d| {
                    d.border_l(unit(2.)).border_color(p.text).rounded_l_none()
                })
                .focus_visible(|d| d.bg(p.active))
                .child(icon(
                    tab.glyph,
                    if tab.glyph.starts_with("app-") {
                        17.
                    } else {
                        18.
                    },
                    p.text,
                ))
                .when(!compact, |d| {
                    d.child(
                        div()
                            .flex_1()
                            .truncate()
                            .text_size(crate::ui::text(13.5))
                            .font_weight(FontWeight::MEDIUM)
                            .child(title),
                    )
                })
                .on_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                    if e.keystroke.modifiers != Modifiers::default() || e.prefer_character_input {
                        return;
                    }
                    if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                        ws.settings.select(tab.key);
                    } else if ws.settings.move_tab(&e.keystroke.key, ws.zh, cx) {
                        ws.settings.tab_focus[ws.settings.tab].focus(w, cx);
                    } else {
                        return;
                    }
                    ws.shortcuts.recording = None;
                    w.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }))
                .on_click(cx.listener(move |ws, _, _, cx| {
                    ws.shortcuts.recording = None;
                    ws.settings.select(tab.key);
                    cx.notify();
                }));
            links = links.child(
                HoverButton::new(button, move |d, t| {
                    d.bg(p.selected.opacity(t))
                        .when(!compact && !active, |d| d.pl(unit(14. - 2. * t)))
                })
                .sidebar(active),
            );
        }
        if count == 0 {
            links = links.child(
                div()
                    .text_color(p.muted)
                    .text_size(crate::ui::text(12.))
                    .child(tr(zh, "没有匹配的设置", "No matching settings")),
            );
        }
        let side_width = if compact {
            54.
        } else if narrow {
            162.
        } else {
            224.
        };
        let outer = if narrow { 12. } else { 24. };
        let inner = if narrow { 14. } else { 24. };
        // The renderer uses overflow-y: auto with an 8px scrollbar in settings.
        let id = format!("settings-body-{}", self.settings.tab);
        let handle = w
            .use_keyed_state(id.clone(), cx, |_, _| ScrollHandle::new())
            .read(cx)
            .clone();
        if self.settings.tab == "security" && self.settings.focus_backup {
            handle.scroll_to_bottom();
        }
        let overflowing = handle.max_offset().y > px(0.);
        let gutter = if overflowing { 8. } else { 0. };
        let content_width = width - side_width - 2. * (outer + inner + 1.) - gutter;
        let sidebar = self.manager_side(side_width).p_0().child(scroll::pane(
            "settings-sidebar".into(),
            links,
            p,
        ));
        let content = match self.settings.tab {
            "interface" => self.appearance_settings(w, cx),
            "terminal" => self.terminal_settings(w, cx),
            "workspace" => self.workspace_settings(w, cx),
            "connections" => self.connection_settings(w, cx),
            "agent" => self.agent_settings(w, cx),
            "security" => self.security_settings(w, cx),
            "sync" => self.sync_settings(w, cx),
            "ai" => self.ai_settings(w, cx),
            "updates" => self.update_settings(w, cx),
            "logs" => self.log_settings(content_width, w, cx),
            "language" => self.language_settings(cx),
            "shortcuts" => self.shortcut_settings(w, cx),
            _ => self.about_settings(cx),
        };
        let measured = handle.clone();
        let list = div()
            .size_full()
            .child(content.p(unit(inner)).pr(unit(inner + gutter)))
            .on_children_prepainted(move |_, w, _| {
                if (measured.max_offset().y > px(0.)) != overflowing {
                    w.request_animation_frame();
                }
            })
            .id(id)
            .track_scroll(&handle)
            .overflow_y_scroll();
        let sync_error = self
            .settings
            .sync
            .error_ticket
            .filter(|_| self.settings.tab == "sync")
            .zip(self.settings.feedback.as_deref())
            .map(|(ticket, message)| {
                crate::editor::feedback::error_notice(message, p, zh, w, cx, Some(ticket))
            });
        let body = div()
            .flex()
            .flex_col()
            .min_w_0()
            .h_full()
            .flex_1()
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .child(scroll::vertical(list, &handle, p)),
            )
            .when_some(
                self.settings
                    .feedback
                    .clone()
                    .filter(|_| sync_error.is_none()),
                |d, msg| {
                    d.child(
                        div()
                            .px_4()
                            .py_2()
                            .text_size(crate::ui::text(12.))
                            .text_color(p.muted)
                            .border_t_1()
                            .border_color(p.border)
                            .child(msg),
                    )
                },
            );
        let no_motion = crate::motion::Entrance::default();
        let motion = if standalone {
            &no_motion
        } else {
            &self.entrance
        };
        div()
            .size_full()
            .min_h_0()
            .min_w_0()
            .flex()
            .flex_col()
            .when(!standalone, |d| {
                d.px(unit(outer)).pt(unit(18.)).pb(unit(12.))
            })
            .text_color(p.text)
            .text_size(crate::ui::text(13.))
            .capture_key_down(cx.listener(|ws, e: &KeyDownEvent, w, cx| {
                if e.keystroke.key == "escape"
                    && !e.prefer_character_input
                    && ws.settings.search.focus_handle(cx).is_focused(w)
                    && !ws.settings.search.read(cx).value().is_empty()
                {
                    ws.settings
                        .search
                        .update(cx, |input, cx| input.set_value("", w, cx));
                    w.prevent_default();
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .child(motion.section(0, header))
            .child(
                motion
                    .section(
                        1,
                        self.manager_card()
                            .when(standalone, |d| d.rounded_none().border_0()),
                    )
                    .child(sidebar)
                    .child(body)
                    .test_support(),
            )
            .children(sync_error)
    }
}
