use super::*;
use crate::ui::unit;
use crate::ui::{select::select, text};
use gpui_kit::component::menu::ContextMenuExt;
use gpui_kit::component::{Disableable, Sizable, input::Input, scroll::ScrollableElement};
struct Drag(usize);
fn line() -> Div {
    div().flex().items_center().gap(unit(8.)).min_w_0()
}

impl Render for Board {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(owner) = self.owner.upgrade() else {
            return div();
        };
        let ws = owner.read(cx);
        if ws.store.locked {
            return div();
        }
        for i in 0..2 {
            if self.ends[i].refresh_pending && self.available(i, owner.read(cx)) {
                self.load(i, self.ends[i].files.path.clone(), w, cx);
            }
        }
        let ws = owner.read(cx);
        let (p, zh) = (ws.palette, ws.zh);
        let copy = match self.active {
            Some(0) => tr(zh, "复制到右侧 →", "Copy right →"),
            Some(_) => tr(zh, "← 复制到左侧", "← Copy left"),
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
        .compact(self.busy);
        let header = line()
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(
                        div()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(text(14.))
                            .child(tr(zh, "文件传输", "File transfer")),
                    )
                    .child(div().text_color(p.muted).text_size(text(11.)).child(tr(
                        zh,
                        "服务器间复制通过本机中转，请保持 FileTerm 运行。",
                        "Server copies pass through this computer. Keep FileTerm running.",
                    ))),
            )
            .child(
                p.icon_button("transfer-queue")
                    .ghost()
                    .tooltip(tr(zh, "传输任务", "Transfers"))
                    .child(icon("app-transfer", 16., p.muted))
                    .on_click(cx.listener(|b, _, _, cx| {
                        let _ = b.owner.update(cx, |ws, cx| {
                            ws.sessions.transfer_queue = true;
                            cx.notify();
                        });
                    })),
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
                    .loading(self.busy)
                    .disabled(!ready)
                    .child(copy)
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
        let feedback=line().text_color(p.muted).text_size(text(11.)).children(self.message.clone()).children(self.error.clone().map(|e|div().text_color(p.danger).child(e))).when(self.message.is_none()&&self.error.is_none(),|d|d.child(if self.ends[0].id==self.ends[1].id{tr(zh,"请选择不同的来源和目标","Choose different endpoints")}else{tr(zh,"选中文件后复制到另一侧，也可以拖拽。双击目录进入，路径栏可直接输入。","Select files to copy or drag across. Double-click folders or enter a path.")}));
        div()
            .size_full()
            .flex()
            .flex_col()
            .min_h_0()
            .gap(unit(8.))
            .p(unit(12.))
            .text_color(p.text)
            .text_size(text(12.))
            .bg(p.bg)
            .child(header)
            .child(panes)
            .child(feedback)
    }
}
impl Board {
    fn pane(&self, i: usize, ws: &Workspace, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (p, zh) = (ws.palette, ws.zh);
        let end = &self.ends[i];
        let files = &end.files;
        let mut unavailable = vec![];
        let mut options = vec![(json!(LOCAL), tr(zh, "本地计算机", "Local computer").into())];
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
        .compact(self.busy);
        let available = connected(ws, &end.id);
        let heading = line()
            .px(unit(8.))
            .py(unit(6.))
            .bg(p.section)
            .child(select)
            .child(
                p.icon_button(("refresh-side", i))
                    .small()
                    .ghost()
                    .disabled(self.busy || !available)
                    .tooltip(tr(zh, "刷新", "Refresh"))
                    .child(icon("app-refresh", 16., p.muted))
                    .on_click(cx.listener(move |b, _, w, cx| {
                        let e = &b.ends[i];
                        let path = if e.error.is_some() {
                            e.files.path_input.read(cx).value().to_string()
                        } else {
                            e.files.path.clone()
                        };
                        b.load(i, path, w, cx);
                    })),
            );
        let inputs = line()
            .px(unit(8.))
            .h(unit(28.))
            .child(
                div().flex_1().child(
                    Input::new(&files.path_input)
                        .small()
                        .aria_label(tr(zh, "路径", "Path"))
                        .disabled(!available || self.busy),
                ),
            )
            .child(
                div().w(unit(120.)).child(
                    Input::new(&files.filter_input)
                        .small()
                        .aria_label(tr(zh, "筛选", "Filter")),
                ),
            );
        let mut head = line().px(unit(8.)).h(unit(26.)).bg(p.section);
        for (col, label) in [
            (0, tr(zh, "名称", "Name")),
            (1, tr(zh, "大小", "Size")),
            (3, tr(zh, "修改时间", "Modified")),
        ] {
            head = head.child(
                div()
                    .id(("transfer-heading", i * 4 + col))
                    .when(col == 0, |d| d.flex_1())
                    .when(col != 0, |d| d.w(unit(if col == 1 { 70. } else { 124. })))
                    .cursor_pointer()
                    .child(label)
                    .when_some(files.sort.filter(|s| s.0 == col), |d, (_, desc)| {
                        d.child(if desc { " ↓" } else { " ↑" })
                    })
                    .on_click(cx.listener(move |b, _, _, cx| {
                        let f = &mut b.ends[i].files;
                        f.sort = Some((col, f.sort == Some((col, false))));
                        f.rebuild();
                        cx.notify()
                    })),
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
            body = body.child(div().text_color(p.danger).child(e.clone()));
        } else if files.loading && files.items.is_empty() {
            body = body.child(tr(zh, "正在读取目录…", "Loading directory…"));
        } else {
            let list = uniform_list(
                ("transfer-list", i),
                files.visible.len(),
                cx.processor(move |b, range: std::ops::Range<usize>, _, cx| {
                    range.map(|at| b.row(i, at, p, cx)).collect::<Vec<_>>()
                }),
            )
            .size_full()
            .track_scroll(&files.scroll);
            body = body.child(list).vertical_scrollbar(&files.scroll);
        }
        div()
            .id(("transfer-side", i))
            .flex_1()
            .flex()
            .flex_col()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .border_1()
            .border_color(if self.active == Some(i) {
                p.accent
            } else {
                p.border
            })
            .bg(p.card)
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |b, _, _, cx| {
                    b.active = Some(i);
                    cx.notify()
                }),
            )
            .drag_over::<Drag>(move |s, _, _, _| s.border_color(p.accent).bg(p.active))
            .on_drop(cx.listener(move |b, drag: &Drag, w, cx| {
                if i != drag.0 {
                    b.confirm(drag.0, w, cx)
                }
            }))
            .child(heading)
            .child(inputs)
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
                    .context_menu(self.menu(i, None, cx)),
            )
    }
    fn row(&self, i: usize, at: usize, p: crate::Palette, cx: &Context<Self>) -> AnyElement {
        let f = &self.ends[i].files;
        let Some(e) = f.visible.get(at).and_then(|n| f.items.get(*n)) else {
            return div().into_any_element();
        };
        let item = e.clone();
        let folder = e.folder;
        let name = e.name.clone();
        let selected = f.selected.contains(&e.path);
        line()
            .id((
                if i == 0 {
                    "transfer-left"
                } else {
                    "transfer-right"
                },
                at,
            ))
            .h(unit(24.))
            .px(unit(8.))
            .when(selected, |d| d.bg(p.selected))
            .when(!selected, |d| d.hover(move |d| d.bg(p.hover)))
            .child(icon(e.icon(), 14., if folder { p.folder } else { p.muted }))
            .child(div().flex_1().truncate().child(name.clone()))
            .child(div().w(unit(70.)).truncate().child(e.size.clone()))
            .child(
                div()
                    .w(unit(124.))
                    .truncate()
                    .child(e.modified.replace('T', " ")),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |b, ev: &MouseDownEvent, w, cx| {
                    cx.stop_propagation();
                    b.ends[i].focus.focus(w, cx);
                    b.active = Some(i);
                    let f = &mut b.ends[i].files;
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
                    if !selected {
                        b.ends[i].files.select(at, Default::default());
                    }
                    cx.notify();
                }),
            )
            .on_click(cx.listener(move |b, ev: &ClickEvent, w, cx| {
                if ev.click_count() == 2 {
                    b.open(i, item.clone(), w, cx)
                }
            }))
            .when(e.regular(), |d| {
                d.on_drag(Drag(i), move |_, _, _, cx| {
                    cx.new(|_| super::super::table::Label(name.clone(), p))
                })
            })
            .aria_label(e.name.clone())
            .aria_selected(selected)
            .test_support()
            .context_menu(self.menu(i, Some(e), cx))
            .into_any_element()
    }
}
