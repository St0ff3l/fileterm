use crate::ui::unit;
use crate::{
    Page, Palette, Workspace, chrome::HoverButton, icon, manager::ordered_profiles, summary, tr,
};
use gpui_kit::{
    App, BoxShadow, ClickEvent, Div, FontWeight, Hsla, Pixels, RenderOnce, Role, SharedString,
    Size, Stateful, TestSupportExt, Window, base::animation::Lerp, container_query, div,
    prelude::*,
};
use serde_json::Value;
use std::cmp::Reverse;

const COLUMN_GAP: f32 = 34.;

fn grid_columns(width: f32, minimum: f32) -> u16 {
    ((width + COLUMN_GAP) / (minimum + COLUMN_GAP)).max(1.) as u16
}

fn recent_profiles(profiles: &[Value]) -> Vec<&Value> {
    let mut recent: Vec<_> = profiles
        .iter()
        .filter(|p| p["lastUsedAt"].is_number())
        .collect();
    recent.sort_by_key(|p| Reverse(p["lastUsedAt"].as_i64()));
    recent.truncate(6);
    recent
}

// GPUI has no letter-spacing property. Shape these short, static labels as one
// line to retain kerning and avoid rounding each advance at fractional scales.
#[derive(IntoElement)]
struct TrackedLabel(SharedString, f32, Option<Pixels>);

impl RenderOnce for TrackedLabel {
    fn render(self, window: &mut Window, _: &mut App) -> impl IntoElement {
        let Self(text, em, limit) = self;
        let style = window.text_style();
        let run = style.to_run(text.len());
        let size = style.font_size.to_pixels(window.rem_size());
        let spacing = size * em;
        let line = window
            .text_system()
            .shape_line(text.clone(), size, &[run], None);
        let width = line.width() + spacing * text.chars().count() as f32;
        if limit.is_some_and(|available| width > available) {
            return div().w_full().child(text);
        }
        div()
            .relative()
            .flex_none()
            .text_left()
            .w(width)
            .h(style.line_height_in_pixels(window.rem_size()))
            .children(text.char_indices().enumerate().map(|(index, (byte, c))| {
                div()
                    .absolute()
                    .left(line.x_for_index(byte) + spacing * index as f32)
                    .child(c.to_string())
            }))
    }
}

// CSS normal line-height for Chinese headings uses PingFang metrics on macOS.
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
        .focus_visible(|d| {
            d.opacity(1.).shadow(vec![
                BoxShadow::new(unit(0.), unit(0.), p.focus_ring).spread_radius(unit(3.)),
            ])
        })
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
            let mut content = div()
                .flex()
                .flex_col()
                .w_full()
                .px(unit(inset))
                .pt(unit(32.))
                .pb(unit(44.))
                .gap(unit(20.))
                .text_color(p.text)
                .child(this.entrance.section(0, this.hero(inner, cx)));
            let mut position = 1;

            // app_get_ui_preferences has already filled missing sections and removed duplicates.
            for id in prefs["overviewSectionOrder"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
            {
                let block = match id {
                    "stats" if prefs["overviewShowStats"] == true => {
                        this.stats(crate::ui::design(window.viewport_size().width))
                    }
                    "quickActions" if prefs["overviewShowQuickActions"] == true => {
                        this.quick_actions(inner, cx)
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
                            items
                                .into_iter()
                                .map(|profile| this.connection_card(id, profile, cx)),
                        )
                    }
                    _ => continue,
                };
                content = content.child(this.entrance.section(position, block));
                position += 1;
            }
            div().size_full().pb(unit(12.)).child(crate::scroll::pane(
                "overview-body".to_owned(),
                content,
                p,
            ))
        }))
    }

    fn hero(&self, width: f32, cx: &Context<Self>) -> Div {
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
        let action = |id: &'static str,
                      name,
                      label: &'static str,
                      primary,
                      click: fn(&mut Self, &mut Window, &mut Context<Self>)| {
            let color = if primary { p.bg } else { p.text };
            let base = button(id, label, p)
                .relative()
                .items_center()
                .justify_center()
                .flex_none()
                .gap(unit(8.))
                .h(unit(44.))
                .px(unit(24.))
                .border_1()
                .rounded_none()
                .text_color(color)
                .on_click(cx.listener(move |this, _, window, cx| click(this, window, cx)))
                .child(icon(name, 18., color))
                .child(size.label(label).strong());
            HoverButton::new(base, move |d, amount| {
                let d = d.top(unit(-2. * amount));
                if primary {
                    d.bg(p.hero)
                        .border_color(p.hero)
                        .opacity(1. - 0.12 * amount)
                        .active(|d| d.bg(p.active).opacity(1.).top_0())
                } else {
                    d.bg(p.hover.opacity(amount))
                        .border_color(p.border.lerp(&p.faint, amount))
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
                    .line_height(crate::ui::text(if zh { home_line(32., 38.) } else { 38. }))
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
                            |this, window, cx| this.edit_profile(None, false, window, cx)),
                    )
                    .child(
                        action("overview-connections", "material-settings_ethernet", tr(zh, "连接管理器", "Connection Manager"), false,
                            |this, _, cx| this.navigate(Page::Connections, cx)),
                    )
                    .child(
                        action("overview-terminal", "material-terminal", tr(zh, "本地终端", "Local Terminal"), false, Self::local_terminal),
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

    fn quick_actions(&self, width: f32, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let tile = |id: &'static str, name, label: &'static str, description: &'static str| {
            button(id, label, p)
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
                )
                .on_click(cx.listener(|this, _, window, cx| this.local_terminal(window, cx))),
                tile(
                    "quick-commands",
                    "material-terminal",
                    tr(zh, "命令管理器", "Command Manager"),
                    tr(
                        zh,
                        "管理你的快捷命令模板",
                        "Manage your reusable command templates.",
                    ),
                )
                .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Commands, cx))),
                tile(
                    "quick-connections",
                    "material-tune",
                    tr(zh, "连接管理器", "Connection Manager"),
                    tr(
                        zh,
                        "管理所有连接配置",
                        "Manage all saved connection profiles.",
                    ),
                )
                .on_click(cx.listener(|this, _, _, cx| this.navigate(Page::Connections, cx))),
                tile(
                    "quick-docs",
                    "material-description",
                    tr(zh, "查看文档", "Documentation"),
                    tr(zh, "获取使用帮助和指南", "Read usage guides and help docs."),
                )
                .on_click(cx.listener(|ws, _, _, cx| ws.open_docs(cx))),
            ]
            .map(|button| {
                HoverButton::new(button, move |d, amount| {
                    d.border_color(p.hover_highlight(p.border, amount))
                })
            }),
        )
    }

    fn connection_card(&self, section: &str, profile: &Value, cx: &Context<Self>) -> HoverButton {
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
        let action_id = id.clone();
        let action_label = format!(
            "{} {}",
            tr(self.zh, "连接", "Connect"),
            kind.to_ascii_uppercase()
        );
        let card = button(format!("{section}-{id}"), format!("{name}, {detail}"), p)
            .relative()
            .flex_col()
            // Round the whole row once rather than accumulating half-pixel losses.
            .min_h(unit(87. + home_line(15., 18.)))
            .pt(unit(16.))
            .pb(unit(18.))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                if event.click_count() <= 1 {
                    this.open_profile(id.clone(), window, cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .text_size(crate::ui::text(10.))
                    .line_height(crate::ui::text(12.))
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
                    .id("connection-address")
                    .pr(unit(30.))
                    .truncate()
                    .font(crate::ui::mono(cx))
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(14.))
                    .text_color(p.faint)
                    .when(cfg!(target_os = "windows"), |d| d.relative().top(unit(0.8)))
                    .tooltip(move |w, cx| crate::ui::compact_tip(tooltip.clone(), w, cx))
                    .child(detail),
            );
        let connect = button(format!("{section}-connect-{action_id}"), action_label, p)
            .absolute()
            .bottom(unit(16.))
            .right_0()
            .border_0()
            .items_center()
            .justify_center()
            .size(unit(28.))
            .on_click(cx.listener(move |this, event: &ClickEvent, window, cx| {
                cx.stop_propagation();
                if event.click_count() <= 1 {
                    this.open_profile(action_id.clone(), window, cx);
                }
            }));
        HoverButton::new(card, move |d, amount| {
            d.border_color(p.border.lerp(&p.faint, amount))
                .child(HoverButton::new(
                    connect.opacity(amount),
                    move |d, hover| d.child(icon(action, 16., p.hover_highlight(p.faint, hover))),
                ))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{grid_columns, recent_profiles};
    use crate::Page;
    use gpui_kit::{px, size, test::TestWindowExt};
    use serde_json::json;
    use std::time::Duration;

    #[test]
    fn overview_hover_never_flashes_green_on_the_way_to_blue() {
        for theme in ["fileterm-dark", "fileterm-light"] {
            let p = crate::Palette::new(theme);
            for from in [p.border, p.faint] {
                for step in 0..=20 {
                    let color = gpui_kit::Rgba::from(p.hover_highlight(from, step as f32 / 20.));
                    assert!(color.g <= color.b + 0.001, "{theme} {step} {color:?}");
                }
            }
        }
    }

    #[gpui_kit::test]
    fn hero_hover_moves_over_120ms_and_settles_when_pointer_leaves(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (_workspace, cx, root) = crate::visual::open_workspace(cx);
        let top = cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.render_frame(cx);
            cx.set_reduce_motion(false);
            w.render_frame(cx);
            let top = w.find("overview-new").bounds().top();
            w.hover("overview-new", cx);
            w.render_frame(cx);
            top
        });
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let middle = w.find("overview-new").bounds().top();
            assert!(middle < top && middle > top - px(2.));
        });
        cx.executor().advance_clock(Duration::from_millis(60));
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.find("overview-new").bounds().top(), top - px(2.));
            w.hover("overview-welcome", cx);
            w.render_frame(cx);
        });
        cx.executor().advance_clock(Duration::from_millis(120));
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert_eq!(w.find("overview-new").bounds().top(), top);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn zoom_scales_home_geometry_independently_of_font_and_device_scale(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(2400.), px(1300.)));
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.set_scale_factor(1.25);
            for (zoom, font, rem, height) in [
                (150, 150, 32., 66.),
                (100, 150, 24., 44.),
                (100, 100, 16., 44.),
            ] {
                workspace.update(cx, |ws, cx| {
                    ws.set_preference(
                        serde_json::json!({"uiZoomPercent":zoom,"uiFontScalePercent":font}),
                        w,
                        cx,
                    )
                });
                w.render_frame(cx);
                assert_eq!(w.rem_size(), px(rem));
                assert_eq!(
                    crate::ui::layout(36., 32.),
                    if zoom == 150 {
                        46.67
                    } else if font == 150 {
                        52.
                    } else {
                        36.
                    }
                );
                assert!((crate::ui::design(crate::ui::unit(127.)) - 127.).abs() < 0.001);
                let new = w.find("overview-new").bounds();
                let tolerance = px(1. / w.scale_factor());
                assert!((new.size.height - px(height)).abs() <= tolerance);
                let next = w.find("overview-connections").bounds();
                assert!(
                    (next.left() - new.right() - px(12. * zoom as f32 / 100.)).abs() <= tolerance
                );
            }
            // The remembered session panel must not shrink buttons on Home.
            let height = w.find("overview-new").bounds().size.height;
            workspace.update(cx, |ws, cx| {
                ws.sessions.copilot_open = true;
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.find("overview-new").bounds().size.height, height);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn welcome_wraps_at_measured_font_width(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(724.), px(1300.)));
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            for font in [100, 150, 100] {
                workspace.update(cx, |ws, cx| {
                    ws.set_preference(
                        json!({"uiZoomPercent":100,"uiFontScalePercent":font}),
                        w,
                        cx,
                    );
                    ws.zh = false;
                });
                w.render_frame(cx);
                let title = w.find("overview-welcome").bounds();
                assert_eq!(w.rem_size(), px(16. * font as f32 / 100.));
                assert_eq!(title.size.height > px(76.), font == 150, "{title:?}");
                assert!(title.bottom() < w.find("overview-new").bounds().top());
            }
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn overview_buttons_and_cards_match_reference_spacing(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1522.), px(797.)));
        cx.update(|w, cx| {
            cx.set_reduce_motion(true);
            w.render_frame(cx);
            let id = workspace.read(cx).store.profiles[0]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            let new = w.find("overview-new").bounds();
            let manager = w.find("overview-connections").bounds();
            let terminal = w.find("overview-terminal").bounds();
            assert_eq!(manager.left() - new.right(), px(12.));
            assert_eq!(terminal.left() - manager.right(), px(12.));
            let recent = w.find(format!("recent-{id}")).bounds();
            let all = w.find(format!("allConnections-{id}")).bounds();
            let connect = w.find(format!("recent-connect-{id}")).bounds();
            let (card_height, first, next) = if cfg!(target_os = "macos") {
                (108., 239., 167.)
            } else {
                (105., 235., 160.)
            };
            assert_eq!(recent.size, size(px(370.), px(card_height)));
            assert_eq!(recent.top() - new.top(), px(first));
            assert_eq!(all.top() - recent.top(), px(next));
            assert_eq!(connect.size, size(px(28.), px(28.)));
            assert_eq!(connect.right(), recent.right());
            cx.set_reduce_motion(true);
            w.hover("overview-new", cx);
            w.render_frame(cx);
            assert_eq!(w.find("overview-new").bounds().top(), new.top() - px(2.));
            w.hover("overview-welcome", cx);
            w.set_scale_factor(1.25);
            w.render_frame(cx);
            let action = w.find("overview-new").bounds();
            let recent = w.find(format!("recent-{id}")).bounds();
            let all = w.find(format!("allConnections-{id}")).bounds();
            assert!((recent.top() - action.top() - px(first)).abs() <= px(1.));
            assert!((all.top() - recent.top() - px(next)).abs() <= px(1.));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn empty_overview_keeps_quick_actions_in_narrow_window(cx: &mut gpui_kit::TestAppContext) {
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(630.), px(1080.)));
        cx.update(|w, cx| {
            workspace.update(cx, |ws, cx| {
                ws.zh = false;
                ws.set_navigation(360.);
                ws.store.preferences["overviewShowStats"] = false.into();
                ws.store.preferences["overviewShowQuickActions"] = true.into();
                ws.store.preferences["maskConnectionAddresses"] = true.into();
                ws.store.preferences["overviewSectionOrder"] =
                    json!(["recent", "quickActions", "allConnections", "stats"]);
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(workspace.read(cx).sidebar_width, 190.);
            let id = workspace.read(cx).store.profiles[0]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            let recent = w.find(format!("recent-{id}"));
            let manager = w.find("overview-connections").bounds();
            assert!(manager.left() >= px(190.) && manager.right() <= px(630.));
            assert!(!recent.label().unwrap_or_default().contains("example.test"));
            assert!(recent.bounds().bottom() <= w.find("quick-terminal").bounds().top());
            workspace.update(cx, |ws, cx| {
                ws.store.profiles.clear();
                cx.notify();
            });
            w.render_frame(cx);
            assert!(w.try_find(format!("recent-{id}")).is_none());
            assert!(w.try_find(format!("allConnections-{id}")).is_none());
            let first = w.find("quick-terminal").bounds();
            let second = w.find("quick-commands").bounds();
            assert!(first.bottom() <= second.top());
            assert!(first.left() >= px(190.) && first.right() <= px(630.));
            w.click("quick-commands", cx);
            assert_eq!(workspace.read(cx).page, Page::Commands);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn recent_is_stable_limited_to_six_and_ignores_unused_profiles() {
        let mut profiles = vec![json!({}), json!({"lastUsedAt": null})];
        profiles.extend([0, 6, 2, 6, 3, 4, 5].map(|t| json!({"lastUsedAt": t})));
        let recent = recent_profiles(&profiles);
        assert_eq!(
            recent.iter().map(|p| &p["lastUsedAt"]).collect::<Vec<_>>(),
            [6, 6, 5, 4, 3, 2]
        );
        assert!(std::ptr::eq(recent[0], &profiles[3]));
        assert!(recent_profiles(&profiles[..2]).is_empty());
    }

    #[test]
    fn grids_respect_card_width_and_inter_column_gap() {
        assert_eq!(grid_columns(200., 280.), 1);
        assert_eq!(grid_columns(593., 280.), 1);
        assert_eq!(grid_columns(594., 280.), 2);
        assert_eq!(grid_columns(1062., 240.), 4);
    }
}
