use super::{Entry, Operation, Panel, Side, Side::*, actions::Change, tr};
use crate::ui::unit;
use gpui_kit::{
    component::{
        WindowExt,
        input::{InputEvent, InputState},
    },
    prelude::*,
    *,
};
use serde_json::json;

fn valid(mode: &str) -> bool {
    let mode = mode.trim();
    (3..=4).contains(&mode.len()) && mode.bytes().all(|v| matches!(v, b'0'..=b'7'))
}
fn initial(value: &str) -> String {
    let value = value.trim();
    if valid(value) {
        return value.into();
    }
    let bytes = value.as_bytes();
    let bytes = match bytes.len() {
        10 => &bytes[1..],
        9 => bytes,
        _ => return "755".into(),
    };
    let mut bits = 0;
    for (i, &c) in bytes.iter().enumerate() {
        if c == b"rwx"[i % 3] || matches!(c, b's' | b't') {
            bits |= 1 << (8 - i)
        }
        if matches!(c, b's' | b'S' | b't' | b'T') {
            bits |= 1 << (11 - i / 3)
        }
    }
    format!("{bits:03o}")
}

use super::transfer::Board;
enum Host {
    Session(WeakEntity<Panel>),
    Transfer(WeakEntity<Board>, usize, u64),
}
struct Permissions {
    source: Target,
    mode: Entity<InputState>,
    bits: u16,
    recursive: bool,
    target: usize,
    submitting: bool,
    error: Option<String>,
}
impl Panel {
    pub(super) fn permissions(
        &self,
        side: Side,
        item: Entry,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let owner = self.owner.upgrade();
        let revision = owner
            .as_ref()
            .map(|ws| {
                ws.read(cx).sessions.snapshot["sessions"][&self.id]["aiSessionRevision"].clone()
            })
            .unwrap_or_default();
        let supports_recursive = item.folder
            && (side == Local
                || self.ssh
                || owner.is_some_and(|o| {
                    o.read(cx)
                        .sessions
                        .tabs
                        .iter()
                        .any(|t| t["id"] == self.id && t["sessionType"] == "sftp")
                }));
        show(
            Target {
                item,
                side,
                revision,
                host: Host::Session(cx.weak_entity()),
                directory: self[side].path.clone(),
                root: self.root,
                supports_recursive,
                zh: self.zh,
            },
            w,
            cx,
            |panel| {
                (
                    panel.busy,
                    panel
                        .feedback
                        .as_ref()
                        .and_then(|f| f.as_ref().err())
                        .cloned(),
                )
            },
        )
    }
}
impl Board {
    pub(super) fn permissions(
        &self,
        i: usize,
        item: Entry,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(o) = self.owner.upgrade() else {
            return;
        };
        let ws = o.read(cx);
        let e = &self.ends[i];
        let supports_recursive = item.folder
            && (e.files.side == Local
                || ws.sessions.tabs.iter().any(|t| {
                    t["id"] == e.id && matches!(t["sessionType"].as_str(), Some("ssh" | "sftp"))
                }));
        show(
            Target {
                item,
                side: e.files.side,
                host: Host::Transfer(cx.weak_entity(), i, e.request),
                revision: e.revision.clone(),
                directory: e.files.path.clone(),
                root: false,
                supports_recursive,
                zh: ws.zh,
            },
            w,
            cx,
            |board| (board.busy, board.error.clone()),
        )
    }
}
struct Target {
    item: Entry,
    side: Side,
    revision: serde_json::Value,
    host: Host,
    directory: String,
    root: bool,
    supports_recursive: bool,
    zh: bool,
}
fn show<T: 'static>(
    target: Target,
    w: &mut Window,
    cx: &mut Context<T>,
    status: fn(&T) -> (bool, Option<String>),
) {
    let zh = target.zh;
    let value = initial(&target.item.permission);
    let form = cx.new(|cx: &mut Context<Permissions>| {
        let mode = cx.new(|cx| InputState::new(w, cx).default_value(value.clone()));
        cx.subscribe(&mode, |form, state, event, cx| {
            if matches!(event, InputEvent::Change) {
                let v = state.read(cx).value();
                if valid(&v) {
                    form.bits = u16::from_str_radix(v.trim(), 8).unwrap();
                }
                form.error = None;
                cx.notify();
            }
        })
        .detach();
        Permissions {
            source: target,
            mode,
            bits: u16::from_str_radix(&value, 8).unwrap(),
            recursive: false,
            target: 0,
            submitting: false,
            error: None,
        }
    });
    let id = w.open_alert_dialog(cx, {
        let form = form.clone();
        move |dialog, w, cx| {
            let busy = form.read(cx).submitting;
            let submit = form.clone();
            crate::ui::confirm::form(
                dialog,
                w,
                cx,
                tr(zh, "修改文件权限", "Change file permissions"),
                Some("app-lock"),
                560.,
                busy,
            )
            .child(form.clone())
            .ok_text(tr(zh, "应用更改", "Apply changes"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .on_cancel(move |_, _, _| !busy)
            .on_ok(move |_, w, cx| {
                submit.update(cx, |form, cx| form.apply(w, cx));
                false
            })
        }
    });
    form.read(cx)
        .mode
        .clone()
        .update(cx, |input, cx| input.focus(w, cx));
    let source = cx.entity();
    form.update(cx, |_, cx| {
        cx.observe_in(&source, w, move |form, panel, w, cx| {
            let (busy, error) = status(panel.read(cx));
            if !form.submitting || busy {
                return;
            }
            form.submitting = false;
            if error.is_some() {
                form.error = error;
                cx.notify();
            } else {
                w.close_dialog_by_id(id, cx);
            }
        })
        .detach();
    });
}
impl Permissions {
    fn apply(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let value = self.mode.read(cx).value();
        if self.submitting || !valid(&value) {
            return;
        }
        if cfg!(not(unix)) && self.source.side == Local {
            self.error = Some(
                tr(
                    self.source.zh,
                    "此平台不支持本地 Unix 权限",
                    "Local Unix permissions are unavailable on this platform",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        let recursive = self.source.supports_recursive && self.recursive;
        let options = json!({"mode":value.trim(),"recursive":recursive,"applyTo":if recursive{["all","files","directories"][self.target]}else{"all"}});
        let started = match &self.source.host {
            Host::Transfer(board, i, request) => board
                .update(cx, |b, cx| {
                    let e = &b.ends[*i];
                    if e.request != *request
                        || e.revision != self.source.revision
                        || !e.files.items.contains(&self.source.item)
                    {
                        return false;
                    }
                    b.run(
                        *i,
                        Operation::Change(
                            self.source.side,
                            vec![Change::Permissions(self.source.item.path.clone(), options)],
                        ),
                        w,
                        cx,
                    )
                })
                .unwrap_or(false),
            Host::Session(panel) => panel
                .update(cx, |panel, cx| {
                    if self.source.side == Remote && !panel.owner.upgrade().is_some_and(|ws| {
                        ws.read(cx).sessions.snapshot["sessions"][&panel.id]["aiSessionRevision"]
                            == self.source.revision
                    }) {
                        return false;
                    }
                    let pane = &panel[self.source.side];
                    if !panel.available(self.source.side)
                        || pane.path != self.source.directory
                        || (self.source.side == Remote && self.source.root != panel.root)
                        || !pane.items.contains(&self.source.item)
                    {
                        return false;
                    }
                    panel.run(
                        Operation::Change(
                            self.source.side,
                            vec![Change::Permissions(self.source.item.path.clone(), options)],
                        ),
                        w,
                        cx,
                    );
                    panel.busy
                })
                .unwrap_or(false),
        };
        self.submitting = started;
        self.error = (!started).then(|| {
            tr(
                self.source.zh,
                "文件或会话已变化，请刷新后重试",
                "File or session changed. Refresh and try again.",
            )
            .into()
        });
        cx.notify();
    }
}
impl Render for Permissions {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<crate::Palette>();
        let zh = self.source.zh;
        let busy = self.submitting;
        let value = self.mode.read(cx).value();
        let card = || {
            div()
                .flex()
                .flex_col()
                .gap(unit(12.))
                .border_1()
                .border_color(p.border)
                .p(unit(14.))
                .bg(p.input)
        };
        let row = || div().flex().items_center().gap(unit(8.));
        let cell = || div().w(unit(32.)).flex_none().flex().justify_center();
        let mut head = row()
            .text_color(p.faint)
            .text_size(crate::ui::text(11.))
            .px(unit(10.))
            .child(div().flex_1());
        let columns = [
            tr(zh, "读取", "Read"),
            tr(zh, "写入", "Write"),
            tr(zh, "执行", "Execute"),
        ];
        for label in columns {
            head = head.child(cell().child(label));
        }
        let mut matrix = crate::ui::confirm::group(p, tr(zh, "访问权限矩阵", "Access permissions"))
            .px(unit(24.))
            .gap(unit(8.))
            .child(head);
        for (i, label) in [
            tr(zh, "所有者", "Owner"),
            tr(zh, "组", "Group"),
            tr(zh, "其他", "Other"),
        ]
        .into_iter()
        .enumerate()
        {
            let mut r = row()
                .bg(p.input)
                .border_1()
                .border_color(p.border)
                .px(unit(10.))
                .py(unit(9.))
                .child(div().flex_1().child(label));
            for (j, col) in columns.iter().enumerate() {
                let index = i * 3 + j;
                let mask = 1 << (8 - index);
                let change = cx.listener(move |form, checked: &bool, w, cx| {
                    if form.submitting {
                        return;
                    }
                    if *checked {
                        form.bits |= mask
                    } else {
                        form.bits &= !mask
                    }
                    let old = form.mode.read(cx).value();
                    let width = if valid(&old) && old.trim().len() == 4 {
                        4
                    } else {
                        3
                    };
                    let next = format!("{:0width$o}", form.bits);
                    form.mode
                        .update(cx, |input, cx| input.set_value(next, w, cx));
                    cx.notify();
                });
                let description = format!("{label} {col}");
                r = r.child(
                    cell().child(
                        crate::ui::selection::SelectionControl::new(("mode-bit", index))
                            .label(description.clone())
                            .checked(self.bits & mask != 0)
                            .disabled(busy)
                            .into_checkbox(w, cx, change)
                            .tooltip(move |w, cx| {
                                crate::ui::compact_tip(description.clone(), w, cx)
                            }),
                    ),
                );
            }
            matrix = matrix.child(r);
        }
        let title = tr(zh, "当前权限值", "Current mode");
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(12.))
            .text_size(crate::ui::text(13.))
            .text_color(p.text)
            .child(
                card()
                    .bg(p.modal)
                    .border_color(p.border_default)
                    .flex_row()
                    .items_center()
                    .child(
                        div()
                            .id("permission-file-icon")
                            .test_support()
                            .size(unit(42.))
                            .flex_none()
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(unit(8.))
                            .border_1()
                            .border_color(p.border)
                            .bg(p.input)
                            .child(p.file_icon(
                                &self.source.item.name,
                                self.source.item.folder,
                                false,
                                24.,
                            )),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(unit(4.))
                            .child(
                                div()
                                    .text_size(crate::ui::text(20.))
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(self.source.item.name.clone()),
                            )
                            .child(
                                div()
                                    .text_color(p.muted)
                                    .child(self.source.directory.clone()),
                            ),
                    ),
            )
            .child(matrix);
        if self.source.supports_recursive {
            let title = tr(zh, "递归应用权限", "Apply Permissions Recursively");
            let hint = if self.recursive {
                tr(
                    zh,
                    "应用到此目录下的所有子文件和文件夹",
                    "Apply to all files and folders inside this directory",
                )
            } else {
                tr(zh, "仅修改当前项目的权限", "Only update the current item")
            };
            let change = cx.listener(|form, value: &bool, _, cx| {
                form.recursive = *value;
                cx.notify();
            });
            let options = card().child(
                row()
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(title)
                            .child(
                                div()
                                    .text_color(p.muted)
                                    .text_size(crate::ui::text(12.))
                                    .child(hint),
                            ),
                    )
                    .child(
                        crate::ui::toggle::Toggle {
                            id: "permission-recursive".into(),
                            label: title.into(),
                            checked: self.recursive,
                            disabled: busy,
                            p,
                        }
                        .on_change(move |value, w, cx| change(&value, w, cx)),
                    ),
            );
            let labels = [
                tr(zh, "应用到文件和目录", "Files and directories"),
                tr(zh, "只应用到文件", "Files only"),
                tr(zh, "只应用到目录", "Directories only"),
            ];
            let targets = gpui_kit::base::RadioGroup::new("permission-targets")
                .flex()
                .flex_col()
                .gap(unit(8.))
                .children(labels.into_iter().enumerate().map(|(index, label)| {
                    let change = cx.listener(move |form, _: &ClickEvent, _, cx| {
                        form.target = index;
                        cx.notify();
                    });
                    crate::ui::selection::radio_option(
                        ("permission-target", index),
                        label,
                        p,
                        index == self.target,
                        busy || !self.recursive,
                    )
                    .set_position(index + 1, labels.len())
                    .child(label)
                    .on_change(move |active, event, w, cx| {
                        if active {
                            change(event, w, cx)
                        }
                    })
                }));
            body = body.child(options.when(self.recursive, |card| card.child(targets)));
        }
        body = body.child(
            crate::ui::confirm::group(p, tr(zh, "高级配置", "Advanced"))
                .px(unit(24.))
                .gap(unit(8.))
                .child(
                    card()
                        .flex_row()
                        .items_center()
                        .p(unit(10.))
                        .child(
                            div()
                                .flex()
                                .flex_1()
                                .min_w_0()
                                .flex_col()
                                .gap(unit(4.))
                                .child(tr(zh, "八进制表示", "Octal mode"))
                                .child(
                                    div()
                                        .text_size(crate::ui::text(11.))
                                        .text_color(p.faint)
                                        .child(tr(
                                            zh,
                                            "手动输入权限代码",
                                            "Enter permissions manually",
                                        )),
                                )
                                .child(
                                    row()
                                        .text_size(crate::ui::text(11.))
                                        .text_color(p.faint)
                                        .child(title)
                                        .child(
                                            div()
                                                .text_color(p.cyan)
                                                .child(format!("{:03o}", self.bits)),
                                        ),
                                )
                                .child(
                                    div()
                                        .text_size(crate::ui::text(11.))
                                        .text_color(p.faint)
                                        .child(tr(
                                            zh,
                                            "支持 644、755、775 这类八进制写法。",
                                            "Use octal values such as 644, 755 or 775.",
                                        )),
                                ),
                        )
                        .child(
                            div().w(unit(76.)).child(
                                crate::ui::form_input(&self.mode, p, w, cx)
                                    .aria_label(title)
                                    .text_center()
                                    .text_color(p.cyan)
                                    .text_size(crate::ui::text(16.))
                                    .disabled(busy),
                            ),
                        ),
                )
                .child(
                    card()
                        .gap(unit(4.))
                        .p(unit(10.))
                        .child(tr(zh, "用户/用户组", "User/group"))
                        .child(self.source.item.owner.clone()),
                ),
        );
        let error = if valid(&value) {
            self.error.clone()
        } else {
            Some(
                tr(
                    zh,
                    "请输入 3 到 4 位八进制权限值，例如 644 或 0755。",
                    "Enter 3 or 4 octal digits, such as 644 or 0755.",
                )
                .into(),
            )
        };
        body = body.children(error.map(|s| div().text_color(p.danger).child(s)));
        crate::scroll::bounded(
            "permission-body",
            (crate::ui::design(w.viewport_size().height) - 230.).clamp(100., 542.),
            body,
            p,
        )
    }
}
#[cfg(test)]
mod tests {
    #[gpui_kit::test]
    fn permission_dialog_can_cancel(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{component::WindowExt, prelude::*, test::TestWindowExt};
        let (workspace, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let session = serde_json::json!({"remotePath":"/test"});
            let panel = workspace.update(cx, |ws, cx| {
                cx.new(|cx| super::Panel::new(workspace.downgrade(), ws, "fake", &session, w, cx))
            });
            let item = super::Entry::parse(
                super::Remote,
                "/test",
                &serde_json::json!({"type":"folder","name":"demo","permission":"0755"}),
            )
            .unwrap();
            panel.update(cx, |p, cx| {
                p.ssh = true;
                p.permissions(super::Remote, item, w, cx);
            });
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            let icon = w.find("permission-file-icon").bounds();
            assert_eq!(icon.size.width, super::unit(42.));
            assert_eq!(icon.size.height, super::unit(42.));
            assert!(w.try_find(("permission-target", 1usize)).is_none());
            w.click("permission-recursive", cx);
            w.render_frame(cx);
            w.click(("permission-target", 1usize), cx);
            w.render_frame(cx);
            w.click(("mode-bit", 0usize), cx);
            w.render_frame(cx);
            w.click("cancel", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(!panel.read(cx).busy);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn octal_and_symbolic() {
        for (s, v) in [
            ("0640", "0640"),
            ("drwxr-xr-x", "755"),
            ("-rw-r-----", "640"),
            ("-rwsr-Sr-t", "7745"),
            ("---------", "000"),
        ] {
            assert_eq!(super::initial(s), v);
        }
        for invalid in ["", "88", "788", "rwx", "-644", "12345"] {
            assert!(!super::valid(invalid))
        }
    }
}
