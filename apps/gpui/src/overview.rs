use crate::ui::{typography::TrackedLabel, unit};
use crate::{
    Page, Palette, Workspace, chrome::HoverButton, icon, manager::ordered_profiles, summary, tr,
};
use gpui_kit::{
    ClickEvent, Div, Element, FontWeight, Hsla, KeyDownEvent, Pixels, Role, ScrollHandle, Size,
    Stateful, TestSupportExt, Window, canvas, container_query, div, prelude::*,
};
use serde_json::Value;

const COLUMN_GAP: f32 = 34.;

fn grid_columns(width: f32, minimum: f32) -> u16 {
    ((width + COLUMN_GAP) / (minimum + COLUMN_GAP)).max(1.) as u16
}

fn section_order(value: &Value) -> [&'static str; 4] {
    // A partial settings update may arrive before the normalized preferences.
    // Keep the first occurrence of each section, then append missing defaults.
    let mut sections = ["stats", "recent", "allConnections", "quickActions"];
    if let Some(order) = value.as_array() {
        sections.sort_by_key(|key| order.iter().position(|id| id == key).unwrap_or(order.len()));
    }
    sections
}

fn recent_profiles(profiles: &[Value]) -> Vec<&Value> {
    let mut recent: Vec<_> = profiles
        .iter()
        .filter(|p| p["lastUsedAt"].is_number())
        .collect();
    // Tauri sorts JavaScript timestamps as numbers, including fractional milliseconds.
    let used = |profile: &Value| profile["lastUsedAt"].as_f64().unwrap_or_default();
    recent.sort_by(|a, b| used(b).total_cmp(&used(a)));
    recent.truncate(6);
    recent
}

// The default macOS CSS stack also uses PingFang metrics for Latin headings.
fn home_line(size: f32, fallback: f32) -> f32 {
    if cfg!(target_os = "macos") {
        (size * 1.4).round()
    } else {
        fallback
    }
}

fn section(
    title: &'static str,
    columns: u16,
    width: f32,
    border: Hsla,
    cards: impl IntoIterator<Item = HoverButton>,
) -> Div {
    div()
        .flex()
        .flex_col()
        .flex_none()
        .child(
            div()
                .id(title)
                .role(Role::Heading)
                .aria_level(2)
                .aria_label(title)
                .text_size(crate::ui::text(20.))
                .line_height(crate::ui::text(home_line(20., 24.)))
                // Keep the title, 10px gap and 1px divider on one pixel grid.
                .min_h(unit(home_line(20., 24.) + 11.))
                .border_b_1()
                .border_color(border)
                .font_weight(FontWeight::NORMAL)
                .child(TrackedLabel(title.into(), -0.015, Some(unit(width)))),
        )
        .child(
            div()
                .grid()
                .grid_cols(columns)
                .gap_x(unit(COLUMN_GAP))
                .children(cards),
        )
}

#[derive(Clone)]
enum Action {
    Create,
    Navigate(Page),
    LocalTerminal,
    Docs,
    Card(String),
    Connect(String),
}

impl Action {
    fn run(&self, ws: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
        match self {
            Self::Create => ws.edit_profile(None, false, window, cx),
            Self::Navigate(page) => ws.navigate(*page, cx),
            Self::LocalTerminal => ws.local_terminal(window, cx),
            Self::Docs => ws.open_docs(cx),
            Self::Card(id) | Self::Connect(id) => ws.open_profile(id.clone(), window, cx),
        }
    }

    fn bind(
        self,
        button: Stateful<Div>,
        scroll: &ScrollHandle,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) -> Stateful<Div> {
        let id = Element::id(&button).expect("overview control id");
        let state = w.with_element_namespace(id, |w| {
            w.use_keyed_state("tab-focus", cx, |_, cx| {
                (
                    cx.focus_handle().tab_stop(true),
                    std::cell::Cell::new(false),
                )
            })
        });
        let (focus, previous) = state.read(cx);
        let focus = focus.clone();
        let focused = focus.is_focused(w);
        let changed = previous.replace(focused) != focused;
        let keyboard_focus = focused && w.last_input_was_keyboard();
        let button = button.track_focus(&focus).when(keyboard_focus, |d| {
            // A spread shadow fills transparent cards. Paint only the outline.
            d.child(
                div()
                    .id("overview-focus-ring")
                    .absolute()
                    .top(-unit(3.))
                    .bottom(-unit(3.))
                    .left(-unit(3.))
                    .right(-unit(3.))
                    .border_2()
                    .border_color(cx.global::<Palette>().focus_ring)
                    .test_support(),
            )
        });
        let button = button.when(keyboard_focus && changed, |d| {
            // Reveal once on keyboard entry, without pinning the viewport to a
            // button when the user scrolls the page with a mouse or trackpad.
            let scroll = scroll.clone();
            d.child(
                canvas(
                    move |bounds, w, _| {
                        let view = scroll.bounds();
                        let target = bounds.dilate(unit(4.));
                        let delta = if target.top() < view.top() {
                            view.top() - target.top()
                        } else if target.bottom() > view.bottom() {
                            view.bottom() - target.bottom()
                        } else {
                            return;
                        };
                        let mut offset = scroll.offset();
                        offset.y = (offset.y + delta).clamp(-scroll.max_offset().y, unit(0.));
                        scroll.set_offset(offset);
                        w.request_animation_frame();
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .inset_0(),
            )
        });
        let key_action = self.clone();
        button
            // Capture before GPUI records its default key-up click. Tauri's
            // div[role=button] handles both keys on key-down, but only when
            // the card itself is the target. A native button fires on Enter
            // down and Space up, including the nested connect button.
            .capture_key_down(cx.listener(move |ws, e: &KeyDownEvent, w, cx| {
                let key = e.keystroke.key.as_str();
                let activate = match &key_action {
                    Self::Card(_) => focus.is_focused(w) && matches!(key, "enter" | "space"),
                    _ => key == "enter" && !e.keystroke.modifiers.modified(),
                };
                if activate {
                    w.prevent_default();
                    cx.stop_propagation();
                    key_action.run(ws, w, cx);
                }
            }))
            .on_click(cx.listener(move |ws, event: &ClickEvent, w, cx| {
                if matches!(self, Self::Connect(_)) {
                    cx.stop_propagation();
                }
                if matches!(self, Self::Card(..) | Self::Connect(_)) && event.click_count() > 1 {
                    return;
                }
                self.run(ws, w, cx);
            }))
    }
}

fn button(
    id: impl Into<gpui_kit::ElementId>,
    label: impl Into<gpui_kit::SharedString>,
    p: Palette,
) -> Stateful<Div> {
    div()
        .id(id)
        .role(Role::Button)
        .aria_label(label)
        .focusable()
        .tab_stop(true)
        .cursor_pointer()
        .focus_visible(|d| d.opacity(1.))
        .flex()
        .min_w_0()
        .border_b_1()
        .border_color(p.border)
}

fn tile_icon(name: &'static str, color: Hsla) -> Div {
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .size(unit(28.))
        .child(icon(name, 22., color))
}

impl Workspace {
    pub(crate) fn overview(
        &self,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        container_query(cx.processor(|this, size: Size<Pixels>, window, cx| {
            let p = this.palette;
            let zh = this.zh;
            let prefs = &this.store.preferences;
            let profiles = &this.store.profiles;
            let width = crate::ui::design(size.width);
            // The home workspace contributes 24px on each side of the overview's 38px inset.
            let inset = 62.;
            let inner = width - 2. * inset;
            let scroll = window
                .use_keyed_state("overview-scroll", cx, |_, _| ScrollHandle::new())
                .read(cx)
                .clone();
            let mut content = div()
                .flex()
                .flex_col()
                .w_full()
                .px(unit(inset))
                .pt(unit(32.))
                .pb(unit(44.))
                .gap(unit(20.))
                .text_color(p.text)
                .child(
                    this.entrance
                        .section(0, this.hero(inner, &scroll, window, cx)),
                );
            let mut position = 1;

            for id in section_order(&prefs["overviewSectionOrder"]) {
                let block = match id {
                    "stats" if prefs["overviewShowStats"] == true => {
                        this.stats(crate::ui::design(window.viewport_size().width))
                    }
                    "quickActions" if prefs["overviewShowQuickActions"] == true => {
                        this.quick_actions(inner, &scroll, window, cx)
                    }
                    "recent" | "allConnections" => {
                        let (title, items) = match id {
                            "recent" if prefs["overviewShowRecent"] == true => (
                                tr(zh, "最近使用", "Recent Connections"),
                                recent_profiles(profiles),
                            ),
                            "allConnections" if prefs["overviewShowAllConnections"] == true => (
                                tr(zh, "所有连接", "All Connections"),
                                ordered_profiles(profiles, &this.store.folders),
                            ),
                            _ => continue,
                        };
                        if items.is_empty() {
                            continue;
                        }
                        section(
                            title,
                            grid_columns(inner, 280.),
                            inner,
                            p.border,
                            items.into_iter().map(|profile| {
                                this.connection_card(id, profile, &scroll, window, cx)
                            }),
                        )
                    }
                    _ => continue,
                };
                content = content.child(this.entrance.section(position, block));
                position += 1;
            }
            let list = div()
                .id("overview-body")
                .size_full()
                .overflow_y_scroll()
                .track_scroll(&scroll)
                .child(content);
            div()
                .size_full()
                .pb(unit(12.))
                .child(crate::scroll::vertical(list, &scroll, p))
        }))
    }

    fn hero(
        &self,
        width: f32,
        scroll: &ScrollHandle,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let title = tr(zh, "欢迎使用 FileTerm", "Welcome to FileTerm");
        // DirectWrite's Latin advances are wider in the mixed-script title.
        let tracking = if zh && cfg!(target_os = "windows") {
            -1.1 / 32.
        } else {
            -0.02
        };
        // Home hides the copilot even when the session remembers it as open.
        let size = crate::ui::button::Size::Large;
        let mut action = |id: &'static str, name, label: &'static str, primary, action: Action| {
            let color = if primary { p.bg } else { p.text };
            let caption = size.label(label).strong();
            // GPUI rounds each label up. Preserve the CSS flex width without clipping the label.
            let advance = caption.advance(p, w);
            let (padding, icon_size, gap) = (24., 18., 8.);
            let base = button(id, label, p)
                .relative()
                .items_center()
                .justify_center()
                .flex_none()
                .gap(unit(gap))
                .h(unit(44.))
                .w(advance + unit(2. * (padding + 1.) + icon_size + gap))
                .border_1()
                .rounded_none()
                .text_color(color)
                .child(icon(name, icon_size, color))
                .child(caption);
            HoverButton::new(action.bind(base, scroll, w, cx), move |d, amount| {
                let d = d.top(unit(-2. * amount));
                if primary {
                    d.bg(p.hero)
                        .border_color(p.hero)
                        .opacity(1. - 0.12 * amount)
                        .active(|d| d.bg(p.active).opacity(1.).top_0())
                } else {
                    d.bg(p.hover.opacity(amount))
                        .border_color(p.hover_color(p.border, p.faint, amount))
                        .active(|d| d.bg(p.hover).opacity(0.8).top_0())
                }
            })
        };
        div()
            .flex()
            .flex_col()
            .flex_none()
            .items_center()
            .pt(unit(32.))
            .pb(unit(16.))
            .child(
                div()
                    .id("overview-welcome")
                    .role(Role::Heading)
                    .aria_level(1)
                    .aria_label(title)
                    .w_full()
                    .when(zh && cfg!(target_os = "windows"), |d| d.relative().top(unit(0.8)))
                    .text_size(crate::ui::text(32.))
                    .font_weight(FontWeight::NORMAL)
                    .line_height(crate::ui::text(home_line(32., 38.)))
                    .text_center()
                    .mb(unit(12.))
                    .flex().justify_center().child(TrackedLabel(title.into(), tracking, Some(unit(width))))
                    .test_support(),
            )
            .child(
                div()
                    .w_full()
                    .max_w(unit(600.))
                    .text_size(crate::ui::text(15.))
                    .line_height(crate::ui::text(24.))
                    .text_color(p.faint)
                    .when(zh && cfg!(target_os = "windows"), |d| d.relative().top(unit(0.8)))
                    .text_center()
                    .mb(unit(28.))
                    .child(tr(zh, "强大的终端管理工具，让远程连接更简单高效", "A powerful terminal workspace that makes remote connections simpler and more efficient.")),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .justify_center()
                    .w_full()
                    .max_w(unit(600.))
                    .gap(unit(12.))
                    .child(
                        action("overview-new", "material-add", tr(zh, "新建连接", "New Connection"), true,
                            Action::Create),
                    )
                    .child(
                        action("overview-connections", "material-settings_ethernet", tr(zh, "连接管理器", "Connection Manager"), false,
                            Action::Navigate(Page::Connections)),
                    )
                    .child(
                        action("overview-terminal", "material-terminal", tr(zh, "本地终端", "Local Terminal"), false, Action::LocalTerminal),
                    ),
            )
    }

    fn stats(&self, width: f32) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let profiles = &self.store.profiles;
        let count = |kind: &str| {
            profiles
                .iter()
                .filter(|profile| profile["type"] == kind)
                .count()
        };
        let stats = [
            (
                "material-dns",
                p.total,
                profiles.len(),
                tr(zh, "总连接数", "Total Connections"),
            ),
            (
                "material-terminal",
                p.success,
                count("ssh"),
                tr(zh, "SSH / SFTP 连接", "SSH / SFTP Connections"),
            ),
            (
                "material-settings_ethernet",
                p.cyan,
                count("telnet"),
                tr(zh, "Telnet 连接", "Telnet Connections"),
            ),
            (
                "material-cloud",
                p.purple,
                count("ftp"),
                tr(zh, "FTP 连接", "FTP Connections"),
            ),
        ];
        let (columns, height, padding) = if width <= 560. {
            (1, 68., 14.)
        } else if width <= 1100. {
            (2, 76., 18.)
        } else {
            (4, 82., 20.)
        };
        div()
            .grid()
            .grid_cols(columns as u16)
            .flex_none()
            .min_h(unit(18. + height * (4 / columns) as f32))
            .py(unit(8.))
            .border_y_1()
            .border_color(p.border)
            .children(
                stats
                    .into_iter()
                    .enumerate()
                    .map(|(index, (name, color, value, label))| {
                        div()
                            .id(("overview-stat", index))
                            .aria_label(format!("{value} {label}"))
                            .test_support()
                            .relative()
                            .flex()
                            .items_center()
                            .min_h(unit(height))
                            .gap(unit(16.))
                            .px(unit(padding))
                            .py(unit(if columns == 1 { 10. } else { 12. }))
                            .child(tile_icon(name, color))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .flex_1()
                                    .min_w_0()
                                    .gap(unit(6.))
                                    .child(
                                        div()
                                            .text_size(crate::ui::text(28.))
                                            .line_height(crate::ui::text(28.))
                                            .font_weight(FontWeight::LIGHT)
                                            .child(value.to_string()),
                                    )
                                    .child(
                                        div()
                                            .text_size(crate::ui::text(13.))
                                            .line_height(crate::ui::text(home_line(13., 15.)))
                                            .text_color(p.faint)
                                            .child(label),
                                    ),
                            )
                            .when(!(index + 1).is_multiple_of(columns), |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .right_0()
                                        .top(unit(if columns == 2 { 12. } else { 14. }))
                                        .bottom(unit(if columns == 2 { 12. } else { 14. }))
                                        .w(unit(1.))
                                        .bg(p.border),
                                )
                            })
                            .when(index + columns < stats.len(), |d| {
                                d.child(
                                    div()
                                        .absolute()
                                        .bottom_0()
                                        .left(unit(padding))
                                        .right(unit(padding))
                                        .h(unit(1.))
                                        .bg(p.border),
                                )
                            })
                    }),
            )
    }

    fn quick_actions(
        &self,
        width: f32,
        scroll: &ScrollHandle,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let mut tile = |id: &'static str,
                        name,
                        label: &'static str,
                        description: &'static str,
                        action: Action| {
            action
                .bind(button(id, label, p), scroll, w, cx)
                .items_center()
                .py(unit(16.))
                .gap(unit(16.))
                .child(tile_icon(name, p.text))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(unit(4.))
                        .child(
                            div()
                                .text_size(crate::ui::text(14.))
                                .line_height(crate::ui::text(14.))
                                .font_weight(FontWeight::MEDIUM)
                                .child(label),
                        )
                        .child(
                            div()
                                .text_size(crate::ui::text(12.))
                                .line_height(crate::ui::text(16.8))
                                .text_color(p.faint)
                                .child(description),
                        ),
                )
        };
        section(
            tr(zh, "快速操作", "Quick Actions"),
            grid_columns(width, 240.),
            width,
            p.border,
            [
                tile(
                    "quick-terminal",
                    "material-terminal",
                    tr(zh, "本地终端", "Local Terminal"),
                    tr(
                        zh,
                        "运行本机 Shell，以及 Claude Code、Codex、OpenCode 等 CLI。",
                        "Run your local shell and CLIs such as Claude Code, Codex, or OpenCode.",
                    ),
                    Action::LocalTerminal,
                ),
                tile(
                    "quick-commands",
                    "material-terminal",
                    tr(zh, "命令管理器", "Command Manager"),
                    tr(
                        zh,
                        "管理你的快捷命令模板",
                        "Manage your reusable command templates.",
                    ),
                    Action::Navigate(Page::Commands),
                ),
                tile(
                    "quick-connections",
                    "material-tune",
                    tr(zh, "连接管理器", "Connection Manager"),
                    tr(
                        zh,
                        "管理所有连接配置",
                        "Manage all saved connection profiles.",
                    ),
                    Action::Navigate(Page::Connections),
                ),
                tile(
                    "quick-docs",
                    "material-description",
                    tr(zh, "查看文档", "Documentation"),
                    tr(zh, "获取使用帮助和指南", "Read usage guides and help docs."),
                    Action::Docs,
                ),
            ]
            .map(|button| {
                HoverButton::new(button, move |d, amount| {
                    d.border_color(p.hover_color(p.border, p.outline, amount))
                })
            }),
        )
    }

    fn connection_card(
        &self,
        section: &str,
        profile: &Value,
        scroll: &ScrollHandle,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> HoverButton {
        let p = self.palette;
        let id = profile["id"].as_str().unwrap_or_default().to_owned();
        let name = profile["name"].as_str().unwrap_or_default().to_owned();
        let detail = summary(
            profile,
            self.store.preferences["maskConnectionAddresses"] == true,
        );
        let kind = profile["type"].as_str().unwrap_or_default();
        let color = match kind {
            "ssh" => p.success,
            "telnet" | "sftp" | "vnc" => p.cyan,
            "ftp" | "svn" => p.purple,
            "serial" => p.folder,
            _ => p.total,
        };
        let device = match profile["deviceRole"].as_str() {
            _ if kind == "serial" => "material-usb",
            _ if kind == "svn" => "app-svn",
            Some("vm") => "app-vm",
            Some("workstation") => "app-workstation",
            Some("router" | "switch") => "app-connections",
            Some("firewall") => "app-shield",
            Some("database") => "app-database",
            Some("storage") => "app-disk",
            Some("proxy") => "app-cloud",
            Some("custom") => "app-grid",
            _ => "app-server",
        };
        let action = match kind {
            "svn" => "app-svn",
            "rdp" => "app-rdp",
            "vnc" => "app-vnc",
            _ => "material-terminal",
        };
        let tooltip = detail.clone();
        let card_id = format!("{section}-{id}");
        let action_label = format!(
            "{} {}",
            tr(self.zh, "连接", "Connect"),
            kind.to_ascii_uppercase()
        );
        let card = Action::Card(id.clone())
            .bind(
                button(card_id, format!("{name}, {detail}"), p),
                scroll,
                window,
                cx,
            )
            .relative()
            .flex_col()
            // Round the whole row once rather than accumulating half-pixel losses.
            .min_h(unit(87. + home_line(15., 18.)))
            .pt(unit(16.))
            .pb(unit(18.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(crate::ui::text(10.))
                    .line_height(crate::ui::text(if cfg!(target_os = "macos") {
                        11.
                    } else {
                        12.
                    }))
                    .font(crate::ui::mono(cx))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(color)
                    .mb(unit(8.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_center()
                            .size(unit(24.))
                            .child(icon(
                                device,
                                if kind == "serial" { 20. } else { 18. },
                                color,
                            )),
                    )
                    .child(TrackedLabel(kind.to_ascii_uppercase().into(), 0.05, None)),
            )
            .child(
                div()
                    .truncate()
                    .text_size(crate::ui::text(15.))
                    .line_height(crate::ui::text(home_line(15., 18.)))
                    .font_weight(FontWeight::MEDIUM)
                    .mb(unit(6.))
                    .when(cfg!(target_os = "windows"), |d| d.relative().top(unit(0.8)))
                    .child(name),
            )
            .child(
                div()
                    // .recent-card-footer is an absolute overlay. Truncation
                    // uses the whole row even when the mouse leaves the card.
                    .id(format!("{section}-address-{id}"))
                    .test_support()
                    .truncate()
                    .font(crate::ui::mono(cx))
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(14.))
                    .text_color(p.faint)
                    .when(cfg!(target_os = "windows"), |d| d.relative().top(unit(0.8)))
                    .tooltip(move |w, cx| crate::ui::compact_tip(tooltip.clone(), w, cx))
                    .child(detail),
            );
        let connect = button(format!("{section}-connect-{id}"), action_label, p)
            .absolute()
            .bottom(unit(16.))
            .right_0()
            .border_0()
            .items_center()
            .justify_center()
            .size(unit(28.));
        let connect = Action::Connect(id).bind(connect, scroll, window, cx);
        HoverButton::new(card, move |d, amount| {
            d.border_color(p.hover_color(p.border, p.faint, amount))
                .child(HoverButton::new(
                    connect.opacity(amount),
                    move |d, hover| {
                        d.child(icon(
                            action,
                            16.,
                            p.hover_color(p.faint, p.highlight, hover),
                        ))
                    },
                ))
        })
    }
}

#[cfg(test)]
mod tests;
