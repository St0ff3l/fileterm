mod changes;
mod copy;
mod history;
mod repository;
mod source;

use super::*;
use crate::{
    Palette, icon,
    ui::{
        PanelButton as _, compact_input, design, inherited_icon, mono, select::select,
        selection::SelectionControl,
    },
};
use gpui_kit::component::{
    Disableable,
    button::{Button, ButtonVariants},
    scroll::ScrollableElement,
};

fn row() -> Div {
    div().flex().items_center().min_w_0()
}
fn column() -> Div {
    div().flex().flex_col().min_h_0().min_w_0()
}

fn ellipsis(label: impl Into<SharedString>) -> Div {
    div().min_w_0().truncate().child(label.into())
}
fn date(d: &Value) -> String {
    chrono::DateTime::parse_from_rfc3339(string(d))
        .map(|d| {
            d.with_timezone(&chrono::Local)
                .format("%Y-%m-%d %H:%M")
                .to_string()
        })
        .unwrap_or_else(|_| "—".into())
}

fn badge(p: Palette, count: usize, accent: bool) -> Div {
    row()
        .flex_none()
        .min_w(unit(18.))
        .h(unit(15.))
        .justify_center()
        .px(unit(5.))
        .rounded_full()
        .bg(if accent { p.accent } else { p.chip })
        .text_color(if accent { p.on_accent } else { p.faint })
        .text_size(text(10.))
        .line_height(text(10.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(count.to_string())
}

fn empty(p: Palette) -> Div {
    column()
        .size_full()
        .items_center()
        .justify_center()
        .p(unit(18.))
        .gap(unit(10.))
        .text_center()
        .text_color(p.faint)
}

fn tool(p: Palette, id: impl Into<ElementId>) -> Button {
    p.icon_button(id)
        .ghost()
        .rounded(unit(4.))
        .h(unit(22.))
        .px(unit(6.))
        .gap(unit(4.))
        .text_size(text(11.))
        .text_color(p.muted)
}

fn glyph(
    p: Palette,
    id: impl Into<ElementId>,
    name: &'static str,
    title: &'static str,
    active: bool,
) -> Button {
    tool(p, id)
        .w(unit(24.))
        .px_0()
        .tooltip(title)
        .accessibility_label(title)
        .when(active, |b| {
            b.bg(p.accent_muted)
                .border(unit(1.))
                .border_color(p.outline.opacity(0.35))
                .text_color(p.highlight)
        })
        .child(inherited_icon(name, 13.))
}

struct Panel<'a> {
    key: &'a str,
    b: &'a Board,
    p: Palette,
    zh: bool,
    busy: bool,
    editing: bool,
    width: f32,
}
impl Panel<'_> {
    fn cmd(
        &self,
        action: &'static str,
        label: &'static str,
        cx: &Context<Workspace>,
    ) -> impl Fn(&ClickEvent, &mut Window, &mut App) + use<> {
        let key = self.key.to_owned();
        let owner = cx.weak_entity();
        move |_, w, cx| {
            let _ = owner.update(cx, |ws, cx| ws.version_action(&key, action, label, w, cx));
        }
    }
    fn edit<E: 'static, F: Fn(&mut Board, &E) + 'static>(
        &self,
        cx: &Context<Workspace>,
        f: F,
    ) -> impl Fn(&E, &mut Window, &mut App) + use<E, F> {
        let key = self.key.to_owned();
        let owner = cx.weak_entity();
        move |e, _, cx| {
            let _ = owner.update(cx, |ws, cx| {
                if let Some(b) = ws.sessions.versions.get_mut(&key) {
                    f(b, e);
                    cx.notify();
                }
            });
        }
    }
    fn footer(&self, host: &str, show_busy: bool, cx: &Context<Workspace>) -> Div {
        let Self { b, p, zh, .. } = *self;
        let svn = matches!(b.source, Source::Repository(_));
        let status = if show_busy {
            if svn {
                tr(zh, "正在执行 SVN 操作…", "Running SVN operation…")
            } else {
                tr(
                    zh,
                    "正在执行版本控制操作…",
                    "Running version control operation…",
                )
            }
            .to_owned()
        } else if self.editing {
            tr(
                zh,
                "按回车打开新目录，或取消编辑以继续操作当前仓库。",
                "Press Enter to open the new folder, or cancel to keep working here.",
            )
            .to_owned()
        } else if !b.notice.is_empty() {
            b.notice.clone()
        } else if b.repo {
            format!("{} {}", b.entries.len(), tr(zh, "项", "items"))
        } else if svn {
            b.path.read(cx).value().to_string()
        } else if b.root.is_empty() {
            host.to_owned()
        } else {
            format!("{host} · {}", b.root)
        };
        let footer = row()
            .min_h(unit(22.))
            .flex_none()
            .gap(unit(8.))
            .border_t(unit(1.))
            .border_color(p.border)
            .px(unit(10.))
            .text_size(text(11.))
            .text_color(p.faint);
        if let Some(error) = &b.error {
            return footer.py(unit(6.)).child(
                row()
                    .flex_1()
                    .py(unit(7.))
                    .pl(unit(10.))
                    .pr(unit(8.))
                    .gap(unit(8.))
                    .bg(p.danger_surface)
                    .rounded(unit(6.))
                    .border(unit(1.))
                    .border_color(p.border.blend(p.danger.opacity(0.28)))
                    .items_start()
                    .child(icon("app-circle-x", 14., p.danger).mt(unit(2.)))
                    .child(
                        div()
                            .flex_1()
                            .max_h(unit(76.))
                            .pr(unit(8.))
                            .overflow_y_scrollbar()
                            .id("vc-error")
                            .text_size(text(12.))
                            .line_height(text(18.))
                            .text_color(p.text)
                            .child(
                                div()
                                    .id("vc-error-body")
                                    .role(Role::Alert)
                                    .child(crate::editor::localize_connection_error(error, zh)),
                            ),
                    )
                    .child(
                        glyph(
                            p,
                            "vc-error-close",
                            "app-close",
                            tr(zh, "关闭", "Close"),
                            false,
                        )
                        .w(unit(22.))
                        .on_click(self.edit(cx, |b, _| b.error = None)),
                    ),
            );
        }
        footer
            .when(show_busy, |d| {
                d.child(div().size(unit(6.)).rounded_full().bg(p.info))
            })
            .child(
                ellipsis(status.clone())
                    .id("vc-status")
                    .role(Role::Status)
                    .tooltip(move |w, cx| crate::ui::compact_tip(status.clone(), w, cx)),
            )
    }
}

impl Workspace {
    pub(super) fn render_version(
        &mut self,
        key: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let zh = self.zh;
        let mut p = self.palette;
        p.jetbrains_icons = self.store.preferences["versionControlFileIconTheme"] != "fileterm";
        if let Some(b) = self.sessions.versions.get_mut(key)
            && std::mem::take(&mut b.switch_view)
        {
            let mode = if b.repo { "copy" } else { "repo" };
            self.version_action(key, mode, "", w, cx);
        }
        let Some(b) = self.sessions.versions.get(key) else {
            return div();
        };
        let available = b.source.available(self);
        let home = (b.source == Source::Local && b.from_home && !self.server_mode())
            .then(|| self.back_to_home(cx).into_any_element());
        let b = self.sessions.versions.get_mut(key).unwrap();
        let busy = b.foreground_busy();
        let editing = b.editing(cx);
        if available
            && !b.busy
            && b.transfer.is_none()
            && !busy
            && !editing
            && !b.repo
            && !b.root.is_empty()
            && !b.timer
        {
            b.timer = true;
            let id = key.to_owned();
            let wait = b
                .next
                .saturating_duration_since(Instant::now())
                .max(Duration::from_millis(250));
            cx.spawn_in(w, async move |ws, cx| {
                cx.background_executor().timer(wait).await;
                let _ = ws.update_in(cx, |ws, w, cx| {
                    let Some(b) = ws.sessions.versions.get_mut(&id) else {
                        return;
                    };
                    b.timer = false;
                    if !b.busy
                        && b.transfer.is_none()
                        && !b.confirming
                        && !b.repo
                        && !b.root.is_empty()
                        && Instant::now() >= b.next
                        && w.is_window_active()
                        && !w.has_active_dialog(cx)
                        && ws.vc_visible(&id)
                    {
                        ws.run_version(&id, json!({"action":"status"}), true, w, cx);
                    } else if ws.vc_visible(&id) {
                        cx.notify()
                    }
                });
            })
            .detach();
        }
        let panel = Panel {
            key,
            b,
            p,
            zh,
            busy,
            editing,
            width: design(w.viewport_size().width),
        };
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let host = b.source.host_label(masked, zh);
        let (mut header, body) = if let Source::Repository(id) = &b.source {
            let profile_id = self
                .sessions
                .tabs
                .iter()
                .find(|t| t["id"] == *id)
                .map(|t| &t["profileId"]);
            let profile = self
                .store
                .profiles
                .iter()
                .find(|r| Some(&r["id"]) == profile_id)
                .unwrap_or(&Value::Null);
            let name = string(&profile["name"]);
            let summary = string(&self.sessions.snapshot["sessions"][id]["summary"]);
            let address = if masked {
                std::borrow::Cow::Borrowed(name)
            } else {
                crate::ui::display_svn_address(if summary.is_empty() {
                    string(&profile["remotePath"])
                } else {
                    summary
                })
            };
            let header = panel.svn_header(&address, cx);
            let body = if b.repo {
                panel.repository(name, cx)
            } else if b.root.is_empty() {
                panel.no_copy(w, cx)
            } else {
                panel.working_copy(w, cx)
            };
            (header, body)
        } else {
            let header = panel.source_header(&host, &self.store.profiles, available, home, w, cx);
            let body = if !available {
                empty(p).flex_1().child(icon("app-server", 24., p.faint))
                    .gap(unit(8.))
                    .child(div().id("vc-disconnected").test_support().role(Role::Alert).child(tr(
                        zh, "SSH 会话已结束或重连，请从对应服务器的文件面板重新打开。",
                        "The SSH session ended or reconnected. Reopen version control from the server’s file panel."
                    )))
            } else if b.root.is_empty() {
                panel.welcome(w, cx)
            } else {
                panel.working_copy(w, cx)
            };
            (header, body)
        };
        let elapsed = b.busy_since.elapsed().as_secs_f32();
        let show_busy = b.busy && !b.refreshing && elapsed >= 0.15;
        if b.busy && !b.refreshing && (!cx.reduce_motion() || !show_busy) {
            w.request_animation_frame()
        }
        if show_busy {
            let progress = div()
                .absolute()
                .h(unit(2.))
                .bottom_0()
                .bg(p.outline)
                .rounded_full();
            let bar = if cx.reduce_motion() {
                progress.w_full().opacity(0.55)
            } else {
                progress.w(relative(0.36)).left(relative(
                    (crate::motion::ease_in_out(((elapsed - 0.15) / 1.1) % 1.) * 4.2 - 1.1) * 0.36,
                ))
            };
            header = header.child(bar);
        }
        column()
            .relative()
            .flex_1()
            .h_full()
            .overflow_hidden()
            .bg(p.panel)
            .text_color(p.text)
            .text_size(text(13.))
            // Namespace GPUI's implicit control state (e.g. popovers and
            // copy feedback) just as React keys each workspace by tab ID.
            .child(
                column()
                    .id(format!("version-tab-{key}"))
                    .size_full()
                    .child(header.id("version-workspace").test_support())
                    .child(body)
                    .child(panel.footer(&host, show_busy, cx)),
            )
    }
}
