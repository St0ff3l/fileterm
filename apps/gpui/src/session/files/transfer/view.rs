use super::*;
use crate::ui::unit;
use crate::ui::{select::select, text};
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::component::{Disableable, Sizable, input::Input, scroll::ScrollableElement};
struct Drag {
    source: usize,
    requests: [u64; 2],
    path: String,
}
fn line() -> Div {
    div().flex().items_center().gap(unit(8.)).min_w_0()
}

impl Render for Board {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        self.reconcile(w, cx);
        let ws = owner.read(cx);
        if ws.store.locked {
            return div();
        }
        let narrow = w.viewport_size().width <= unit(850.);
        let (p, zh) = (ws.palette, ws.zh);
        let right_label = tr(zh, "复制到右侧 →", "Copy to right →");
        // Reserve the directional label before either pane becomes active.
        let mut style = w.text_style();
        style.font_weight = FontWeight::SEMIBOLD;
        let copy_font = text(crate::ui::small_control_font_size(p, w));
        let reserve = w
            .text_system()
            .shape_line(
                right_label.into(),
                copy_font.to_pixels(w.rem_size()),
                &[style.to_run(right_label.len())],
                None,
            )
            .width()
            .ceil();
        let copy = match self.active {
            Some(0) => right_label,
            Some(_) => tr(zh, "← 复制到左侧", "← Copy to left"),
            None => tr(zh, "复制", "Copy"),
        };
        let ready = self.ready(ws)
            && self
                .active
                .is_some_and(|i| !self.ends[i].files.picked().is_empty());
        let policy = select(
            "copy-policy",
            json!(self.replace),
            vec![
                (json!(false), tr(zh, "同名跳过", "Skip existing").into()),
                (json!(true), tr(zh, "同名覆盖", "Replace existing").into()),
            ],
            p,
            cx,
            |b, value, _, cx| {
                if !b.busy {
                    b.replace = value == true;
                    cx.notify()
                }
            },
        )
        .toolbar(self.busy);
        let header = line()
            .when(narrow, |d| d.flex_wrap())
            .child(
                div()
                    .flex_1()
                    .min_w(unit(240.))
                    .when(narrow, |d| d.flex_basis(relative(1.)))
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(text(14.))
                            .line_height(text(19.6))
                            .mb(unit(4.))
                            .child(tr(zh, "文件传输", "File transfer")),
                    )
                    .child(
                        div()
                            .text_color(p.muted)
                            .text_size(text(11.))
                            .line_height(text(15.4))
                            .child(tr(
                                zh,
                                "服务器间复制通过本机中转，请保持 FileTerm 运行。",
                                "Copies between servers pass through this computer. Keep FileTerm running.",
                            )),
                    ),
            )
            .child(
                div()
                    .flex()
                    .w(unit(if zh { 128. } else { 168. }))
                    .child(policy),
            )
            .child(
                p.action_button("transfer-copy")
                    .primary()
                    .small()
                    .h(unit(28.))
                    .min_w(unit(90.).max(reserve + unit(18.)))
                    .px(unit(8.))
                    .flex_none()
                    .rounded(unit(4.))
                    .accessibility_label(copy)
                    .loading(self.busy)
                    .disabled(!ready)
                    .when(!ready, |button| {
                        // CSS fades the entire button over the workspace, including its label.
                        let alpha = if self.busy { 0.8 } else { 0.55 };
                        button.bg(p.accent.opacity(alpha))
                            .text_color(p.bg.blend(p.on_accent.opacity(alpha)))
                    })
                    .child(div().text_size(copy_font).font_weight(FontWeight::SEMIBOLD).child(copy))
                    .on_click(cx.listener(|b, _, w, cx| {
                        if let Some(i) = b.active {
                            b.confirm(i, w, cx)
                        }
                    })),
            );
        let panes = line()
            .items_stretch()
            .flex_1()
            .min_h_0()
            .child(self.pane(0, ws, cx))
            .child(self.pane(1, ws, cx));
        let frame = || {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .w(unit(12.))
                .bg(p.section)
                .border_l_1()
                .border_r_1()
                .border_color(p.border_default)
        };
        let feedback = line()
            .text_color(p.muted)
            .text_size(text(11.))
            .line_height(text(15.4))
            .children(self.message.clone())
            .children(
                self.error
                    .clone()
                    .map(|e| div().text_color(p.danger).child(e)),
            )
            .when(self.message.is_none() && self.error.is_none(), |d| {
                let help = tr(
                    zh,
                    "选中文件后复制到另一侧，也可以拖拽；双击目录进入，路径栏可直接输入。",
                    "Select files and copy to the other pane, or drag them across. Double-click folders; enter paths directly.",
                );
                let mut message = help.to_owned();
                if self.ends[0].id == self.ends[1].id {
                    message.push_str(tr(
                        zh,
                        " · 请选择不同的来源和目标",
                        " · Choose different source and destination connections",
                    ));
                }
                d.child(message)
            });
        div()
            .size_full()
            .flex()
            .flex_col()
            .min_h_0()
            .gap(unit(8.))
            .relative()
            .px(unit(24.))
            .py(unit(if narrow { 8. } else { 12. }))
            .text_color(p.text)
            .text_size(text(12.))
            .line_height(text(16.8))
            .bg(p.bg)
            .child(frame().left_0())
            .child(frame().right_0())
            .child(header)
            .child(panes)
            .child(feedback.min_h(unit(if narrow { 33.6 } else { 16.8 })))
    }
}
impl Board {
    fn pane(&self, i: usize, ws: &Workspace, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (p, zh) = (ws.palette, ws.zh);
        let end = &self.ends[i];
        let files = &end.files;
        let mut unavailable = vec![];
        let mut options = vec![(json!(LOCAL), tr(zh, "本地", "Local").into())];
        for t in ws.sessions.tabs.iter().filter(|t| supported(t)) {
            let Some(id) = t["id"].as_str() else { continue };
            if !connected(ws, id) {
                unavailable.push(json!(id));
            }
            options.push((
                json!(id),
                format!(
                    "{} · {}",
                    t["title"].as_str().unwrap_or(id),
                    if t["sessionType"] == "ftp" {
                        "FTP"
                    } else {
                        "SFTP"
                    }
                ),
            ));
        }
        let select = select(
            if i == 0 {
                "left-source"
            } else {
                "right-source"
            },
            json!(end.id),
            options,
            p,
            cx,
            move |b, id, w, cx| {
                if let Some(id) = id.as_str() {
                    b.choose(i, id.to_owned(), w, cx)
                }
            },
        )
        .unavailable(unavailable)
        .toolbar(self.busy);
        let available = connected(ws, &end.id);
        let heading = line()
            .px(unit(8.))
            .py(unit(6.))
            .flex_none()
            .bg(p.section)
            .rounded_t(unit(9.))
            .child(
                div()
                    .min_w_0()
                    .flex_1()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |b, _, _, cx| {
                            b.active = Some(i);
                            cx.notify()
                        }),
                    )
                    .child(select),
            )
            .child(
                p.icon_button(("refresh-side", i))
                    .small()
                    .ghost()
                    .w(unit(28.))
                    .h(unit(28.))
                    .loading(files.loading)
                    .disabled(self.busy || !available || files.loading)
                    .tooltip(tr(zh, "刷新", "Refresh"))
                    .child(icon("app-refresh", 14., p.muted))
                    .on_click(cx.listener(move |b, _, w, cx| {
                        b.refresh(i, w, cx);
                    })),
            );
        let id = if i == 0 {
            "transfer-left"
        } else {
            "transfer-right"
        };
        let label = tr(zh, "路径", "Path");
        let inputs = line()
            .px(unit(8.))
            .py(unit(2.))
            .h(unit(28.))
            .border_b_1()
            .border_color(p.border)
            .flex_shrink_0()
            .child(div().text_color(p.faint).text_size(text(11.)).child(label))
            .child(
                div().flex_1().min_w_0().child(
                    Styled::h(Input::new(&files.path_input), unit(24.))
                        .id(format!("{id}-path"))
                        .aria_label(label)
                        .accessibility_id(format!("{id}-path"))
                        .appearance(false)
                        .px(unit(6.))
                        .text_size(text(12.))
                        .disabled(!available || self.busy),
                ),
            );
        let filter = super::super::toolbar::FilterBar {
            id,
            p,
            zh,
            disabled: !available || self.busy,
            transfer: true,
        }
        .render(files, cx, move |b| &mut b.ends[i].files);
        let mut head = div()
            .flex()
            .items_center()
            .h(unit(24.))
            .flex_shrink_0()
            .bg(p.bg)
            .text_color(p.muted)
            .text_size(text(10.))
            .line_height(text(14.));
        for (col, label) in super::super::table::labels(zh).into_iter().enumerate() {
            head = head.child(
                div()
                    .id(("transfer-heading", i * 6 + col))
                    .px(unit(10.))
                    .truncate()
                    .flex_shrink_0()
                    .w(unit(super::super::table::DEFAULT[col]))
                    .when(col == 0, |d| d.flex_grow(1.))
                    .cursor_pointer()
                    .role(Role::Button)
                    .aria_label(label)
                    .tab_index(0)
                    .child(match files.sort {
                        Some((key, desc)) if key == col => {
                            format!("{label} {}", if desc { "↓" } else { "↑" })
                        }
                        _ => label.to_owned(),
                    })
                    .on_click(cx.listener(move |b, _, _, cx| {
                        let f = &mut b.ends[i].files;
                        f.sort = Some((col, f.sort == Some((col, false))));
                        f.rebuild();
                        cx.notify()
                    }))
                    .test_support(),
            );
        }
        let mut body = div().flex_1().min_h_0().relative().overflow_hidden();
        if !available || revision(ws, &end.id) != end.revision {
            body = body.child(div().p(unit(12.)).text_color(p.warning).child(tr(
                zh,
                "连接已断开或处于 root 模式，请重新连接并切回普通用户文件模式。",
                "Reconnect in normal user mode and refresh.",
            )));
        } else if let Some(e) = &end.error {
            body = body.child(
                div()
                    .bg(p.section)
                    .text_size(text(11.))
                    .px(unit(8.))
                    .py(unit(6.))
                    .text_color(p.danger)
                    .child(e.clone()),
            );
        } else if files.loading && files.items.is_empty() {
            body = body.child(tr(zh, "正在读取目录…", "Loading directory…"));
        } else if files.visible.is_empty() {
            body = body.child(div().p(unit(12.)).text_color(p.muted).child(tr(
                zh,
                "此目录为空",
                "This directory is empty",
            )));
        } else {
            let list = uniform_list(
                ("transfer-list", i),
                files.visible.len(),
                cx.processor(move |b, range: std::ops::Range<usize>, _, cx| {
                    range.map(|at| b.row(i, at, p, zh, cx)).collect::<Vec<_>>()
                }),
            )
            .size_full()
            .track_scroll(&files.scroll);
            body = body.child(list).vertical_scrollbar(&files.scroll);
        }
        let count = files
            .visible_entries()
            .filter(|e| e.regular() && files.selected.contains(&e.path))
            .count();
        let total = files.items.iter().filter(|e| e.regular()).count();
        let footer = div()
            .flex_shrink_0()
            .border_t_1()
            .border_color(p.border)
            .px(unit(8.))
            .py(unit(5.))
            .text_size(text(11.))
            .line_height(text(15.4))
            .text_color(p.muted)
            .truncate()
            .child(format!(
                "{count} / {total} · {}",
                Pane::display(&files.path, zh)
            ));
        let table = div()
            .flex()
            .flex_col()
            .min_w(unit(super::super::table::DEFAULT.iter().sum()))
            .size_full()
            .child(head)
            .child(
                body.id(("transfer-body", i))
                    .track_focus(&end.focus)
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |b, _, w, cx| {
                            b.active = Some(i);
                            b.ends[i].focus.focus(w, cx);
                            b.ends[i].files.clear();
                            cx.notify();
                        }),
                    )
                    .on_key_down(cx.listener(move |b, event, w, cx| b.keys(i, event, w, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(move |b, _, w, cx| {
                            b.active = Some(i);
                            b.ends[i].focus.focus(w, cx);
                            b.ends[i].files.clear();
                            cx.notify();
                        }),
                    )
                    .context_menu(self.menu(i, None, cx)),
            );
        div()
            .id(("transfer-side", i))
            .aria_label(if i == 0 {
                tr(zh, "左侧", "Left pane")
            } else {
                tr(zh, "右侧", "Right pane")
            })
            .flex_1()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .border_1()
            .border_color(p.border_default)
            .rounded(unit(10.))
            .bg(p.card)
            .drag_over::<Drag>(move |s, _, _, _| s.border_color(p.accent).bg(p.active))
            .on_drop(cx.listener(move |b, drag: &Drag, w, cx| {
                if i != drag.source
                    && b.ends.each_ref().map(|e| e.request) == drag.requests
                    && b.ends[drag.source].files.selected.contains(&drag.path)
                {
                    b.confirm(drag.source, w, cx)
                }
            }))
            .child(heading)
            .child(inputs)
            .child(filter)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .child(div().size_full().child(table).overflow_x_scrollbar()),
            )
            .child(footer)
    }
    fn row(
        &self,
        i: usize,
        at: usize,
        p: crate::Palette,
        zh: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let f = &self.ends[i].files;
        let Some(e) = f.visible.get(at).and_then(|n| f.items.get(*n)) else {
            return div().into_any_element();
        };
        let item = e.clone();
        let folder = e.folder;
        let name = e.name.clone();
        let selected = f.selected.contains(&e.path);
        let cut = self
            .clipboard
            .as_ref()
            .is_some_and(|clip| clip.cuts(&self.ends[i], &e.path));
        let regular = e.regular();
        let widths = super::super::table::DEFAULT;
        div()
            .flex()
            .items_center()
            .text_size(text(11.))
            .id((
                if i == 0 {
                    "transfer-left"
                } else {
                    "transfer-right"
                },
                at,
            ))
            .h(unit(24.))
            .role(Role::ListBoxOption)
            .bg(if selected {
                p.active
            } else if at % 2 == 1 {
                p.sidebar
            } else {
                p.card
            })
            .when(cut, |d| d.opacity(if selected { 0.78 } else { 0.52 }))
            .when(!selected, |d| d.hover(move |d| d.bg(p.hover)))
            .child(
                line()
                    .px(unit(10.))
                    .w(unit(widths[0]))
                    .flex_grow(1.)
                    .flex_shrink_0()
                    .child(p.file_icon(&e.name, folder, false, 14.))
                    .child(div().flex_1().truncate().child(name.clone())),
            )
            .children(
                [
                    e.size.clone(),
                    e.kind(zh),
                    e.modified.clone(),
                    e.permission.clone(),
                    e.owner.clone(),
                ]
                .into_iter()
                .enumerate()
                .map(|(col, value)| {
                    div()
                        .w(unit(widths[col + 1]))
                        .flex_shrink_0()
                        .px(unit(10.))
                        .truncate()
                        .child(value)
                }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |b, ev: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    b.ends[i].focus.focus(w, cx);
                    b.active = Some(i);
                    let f = &mut b.ends[i].files;
                    if !regular {
                        return;
                    }
                    if !selected
                        || ev.modifiers.shift
                        || ev.modifiers.control
                        || ev.modifiers.platform
                    {
                        f.select(at, ev.modifiers);
                    }
                    cx.notify()
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |b, _, w, cx| {
                    b.active = Some(i);
                    b.ends[i].focus.focus(w, cx);
                    // The row menu consumes this before the blank-area menu.
                    if !regular {
                        b.ends[i].files.clear();
                    } else if !selected {
                        b.ends[i].files.select(at, Default::default());
                    }
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |b, ev: &ClickEvent, w, cx| {
                if ev.click_count() == 2 && item.folder {
                    b.open(i, item.clone(), w, cx)
                }
            }))
            .when(e.regular(), |d| {
                d.on_drag(
                    Drag {
                        source: i,
                        requests: self.ends.each_ref().map(|e| e.request),
                        path: e.path.clone(),
                    },
                    move |_, _, _, cx| cx.new(|_| super::super::table::Label(name.clone(), p)),
                )
            })
            .aria_label(e.name.clone())
            .aria_selected(selected)
            .test_support()
            .context_menu(self.menu(i, regular.then_some(e), cx))
            .into_any_element()
    }
}
