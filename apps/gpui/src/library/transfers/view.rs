use super::{Action, Workspace, clearable, field, tr, transfer_actions};
use crate::library::rows::transfer_status;
use crate::ui::PanelButton as _;
use crate::ui::{design, segmented::Segments, text, unit};
use gpui_kit::{
    component::{Disableable, Sizable, button::ButtonVariants, spinner::Spinner},
    prelude::*,
    *,
};
use serde_json::Value;

#[derive(IntoElement)]
struct TransferProgress {
    id: SharedString,
    progress: f32,
    color: Hsla,
}

impl RenderOnce for TransferProgress {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let width = w.with_element_namespace(self.id, |w| {
            gpui_kit::base::transition(
                "width",
                self.progress / 100.,
                gpui_kit::base::Transition::new(std::time::Duration::from_millis(180)).ease(|t| t),
                w,
                cx,
            )
        });
        div()
            .h_full()
            .rounded_full()
            .bg(self.color)
            .w(relative(width))
    }
}

pub(crate) fn bytes(value: &Value) -> Option<String> {
    let n = value.as_u64()?;
    for (power, suffix) in [(4, "TB"), (3, "GB"), (2, "MB"), (1, "KB")] {
        let unit = 1024u64.pow(power);
        if n >= unit {
            let value = n as f64 / unit as f64;
            return Some(if power == 1 || n >= 10 * unit {
                format!("{} {suffix}", value.round())
            } else {
                format!("{:.1} {suffix}", (value * 10.).round() / 10.)
            });
        }
    }
    Some(format!("{n} B"))
}

fn metadata(t: &Value, zh: bool, masked: bool, progress: f32) -> String {
    let source = &t["copySource"];
    let direction = match field(t, "direction") {
        "upload" => tr(zh, "上传", "Upload").to_owned(),
        "copy" if masked => "•••• → ••••".to_owned(),
        "copy" => format!(
            "{} → {}",
            field(source, "name"),
            field(source, "targetName")
        ),
        _ => tr(zh, "下载", "Download").to_owned(),
    };
    let size = match (bytes(&t["transferredBytes"]), bytes(&t["totalBytes"])) {
        (Some(sent), Some(total)) => format!("{sent} / {total}"),
        (sent, total) => sent.or(total).unwrap_or_default(),
    };
    [
        direction,
        size,
        field(t, "speed").to_owned(),
        if t["totalBytes"].is_null() {
            String::new()
        } else {
            format!("{progress}%")
        },
    ]
    .into_iter()
    .filter(|s| !s.is_empty())
    .collect::<Vec<_>>()
    .join(" · ")
}

impl Workspace {
    pub(crate) fn transfer_center(&self, w: &Window, cx: &Context<Self>) -> Option<AnyElement> {
        let c = &self.library.transfers;
        if !c.open {
            return None;
        }
        let tasks = c.visible(self.scoped_transfers(c.scope.as_ref()?));
        let p = self.palette;
        let zh = self.zh;
        let width = (design(w.viewport_size().width) - 28.).clamp(1., 460.);
        let height = (design(w.viewport_size().height) - 96.).clamp(1., 460.);
        let ids: Vec<String> = tasks
            .iter()
            .filter(|t| clearable(t))
            .map(|t| field(t, "id").into())
            .collect();
        let title = tr(zh, "传输详情", "Transfer Details");
        let clear = tr(zh, "清理记录", "Clear History");
        let clearing = tr(zh, "清理中", "Clearing");
        let busy = c.clearing();
        let disabled = ids.is_empty() || busy || ids.iter().any(|id| c.pending.contains_key(id));
        let size = crate::ui::button::Size::Small;
        let reserve = size
            .label(clear)
            .width(p, w)
            .max(size.label(clearing).width(p, w))
            + unit(14.);
        let caption = if busy { clearing } else { clear };
        let head = div()
            .flex()
            .items_center()
            .h(unit(34.))
            .pl(unit(12.))
            .pr(unit(10.))
            .gap(unit(6.))
            .border_b_1()
            .border_color(p.border)
            .child(
                div()
                    .flex_1()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(title),
            )
            .when(c.status != 1, |d| {
                d.child(
                    p.action_button("clear-transfer-history")
                        .ghost()
                        .h(unit(22.))
                        .px(unit(8.))
                        .border_1()
                        .border_color(p.border)
                        .rounded_full()
                        .text_color(p.faint)
                        .text_size(text(11.))
                        .w(reserve + unit(18.))
                        .flex_none()
                        .accessibility_label(caption)
                        .disabled(disabled)
                        .when(disabled, |b| b.text_color(p.faint).opacity(0.58))
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap(unit(4.))
                                .flex_none()
                                .when(busy, |d| d.child(Spinner::new().with_size(unit(14.))))
                                .child(size.label(caption)),
                        )
                        .on_click(cx.listener(move |ws, _, _, cx| {
                            ws.run_transfer(Action::Clear, ids.clone(), cx)
                        })),
                )
            })
            .child(
                p.close_button("close-transfer-center", false)
                    .accessibility_label(tr(zh, "关闭", "Close"))
                    .on_click(cx.listener(|ws, _, _, cx| ws.toggle_transfer_center(cx))),
            );
        let all = tr(zh, "全部", "All");
        let status = Segments {
            key: "transfer-status",
            selected: c.status,
            neutral: true,
            titles: [
                all,
                tr(zh, "进行中", "In Progress"),
                tr(zh, "已完成/终止", "Completed/Stopped"),
            ],
            font: 12.,
            palette: p,
            disabled: [false; 3],
        }
        .sized_control(
            tr(zh, "传输状态", "Transfer status"),
            ["tasks-all", "tasks-running", "tasks-completed"],
            (width - 22.).max(1.),
            25.,
            cx,
            |ws, i, cx| {
                ws.library.transfers.status = i;
                cx.notify()
            },
        );
        let direction = Segments {
            key: "transfer-direction",
            selected: c.direction,
            neutral: true,
            titles: [
                all,
                tr(zh, "下载", "Download"),
                tr(zh, "上传", "Upload"),
                tr(zh, "服务器间复制", "Server-to-server copy"),
            ],
            font: 12.,
            palette: p,
            disabled: [false; 4],
        }
        .sized_control(
            tr(zh, "传输方向", "Transfer direction"),
            ["tasks-any", "tasks-download", "tasks-upload", "tasks-copy"],
            (width - 22.).max(1.),
            24.,
            cx,
            |ws, i, cx| {
                ws.library.transfers.direction = i;
                cx.notify()
            },
        );
        let filters = div()
            .flex()
            .flex_col()
            .px(unit(10.))
            .py(unit(8.))
            .gap(unit(4.))
            .border_b_1()
            .border_color(p.border)
            .child(status)
            .child(direction)
            .child(div().px(unit(2.)).text_size(text(11.)).line_height(text(15.95)).text_color(p.text.opacity(0.72)).child(tr(
                zh,
                "文件传输使用 .fileterm-part 断点续传，校验后替换目标。",
                "File transfers resume from .fileterm-part and replace targets after verification.",
            )));
        let list = div()
            .flex()
            .flex_col()
            .gap(unit(4.))
            .p(unit(8.))
            .when(tasks.is_empty(), |d| {
                d.child(
                    div()
                        .id("transfer-empty")
                        .test_support()
                        .min_h(unit(90.))
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(p.faint)
                        .child(tr(zh, "暂无传输任务", "No transfer tasks")),
                )
            })
            .children(tasks.into_iter().map(|t| self.transfer_card(t, w, cx)));
        Some(
            div()
                .id("transfer-center")
                .test_support()
                .absolute()
                .right(unit(14.))
                .bottom(unit(34.))
                .w(unit(width))
                .max_h(unit(height))
                .flex()
                .flex_col()
                .occlude()
                .bg(p.card)
                .text_color(p.text)
                .text_size(text(12.))
                .rounded(unit(6.))
                .shadow_lg()
                .border_1()
                .border_color(p.border)
                .overflow_hidden()
                .child(head)
                .child(filters)
                .child(crate::scroll::bounded(
                    "transfer-list",
                    (height - 142.).max(1.),
                    list,
                    p,
                ))
                .into_any_element(),
        )
    }

    fn transfer_card(&self, t: &Value, w: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        use crate::ui::button::Size;
        use gpui_kit::component::button::ButtonCustomVariant;

        let p = self.palette;
        let zh = self.zh;
        let id = field(t, "id");
        let status = field(t, "status");
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let key = |role: &str| SharedString::from(format!("queue-{role}-{id}"));
        let name = field(t, "name").to_owned();
        let pending = self.library.transfers.pending.get(id).copied();
        let head = div()
            .flex()
            .items_center()
            .gap(unit(8.))
            .child(
                div()
                    .id(key("name"))
                    .test_support()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(text(16.))
                    .line_height(text(22.))
                    .min_h(text(22.))
                    .child(name.clone())
                    .tooltip(move |w, cx| crate::ui::compact_tip(name.clone(), w, cx)),
            )
            .child(
                div().flex().flex_none().gap(unit(6.)).children(
                    transfer_actions(t)
                        .into_iter()
                        .filter(|a| *a != Action::Clear)
                        .map(|a| {
                            let (normal, busy) = action_labels(a, status, zh);
                            let label = if pending == Some(a) { busy } else { normal };
                            let reserve = Size::Small
                                .label(normal)
                                .width(p, w)
                                .max(Size::Small.label(busy).width(p, w));
                            let border = if p.dark { p.border_default } else { p.border };
                            let colors = ButtonCustomVariant::new(cx)
                                .foreground(p.text)
                                .color(border);
                            let id = id.to_owned();
                            let hover =
                                div().id(SharedString::from(format!("queue-hover-{a:?}-{id}")));
                            let button = p
                                .action_button(SharedString::from(format!("queue-{a:?}-{id}")))
                                .h(unit(22.))
                                .px(unit(10.))
                                .min_w(reserve + unit(22.))
                                .rounded_full()
                                .border_1()
                                .border_color(border)
                                .disabled(pending.is_some())
                                .when(pending.is_some(), |b| b.text_color(p.text).opacity(0.58))
                                .toolbar_label(label)
                                .on_click(cx.listener(move |ws, _, w, cx| {
                                    ws.transfer_action(a, &id, w, cx)
                                }));
                            crate::chrome::HoverButton::new(hover, move |d, amount| {
                                let resting = if p.dark { p.hover } else { p.card };
                                let hovered = if p.dark { p.active } else { p.hover };
                                let fill = resting.blend(hovered.opacity(amount));
                                d.child(button.bg(fill).custom(colors.hover(fill).active(fill)))
                            })
                        }),
                ),
            );
        let progress = t["progress"]
            .as_f64()
            .unwrap_or_default()
            .clamp(0., 100.)
            .round() as f32;
        let details = div()
            .flex()
            .items_center()
            .gap(unit(10.))
            .text_color(p.faint)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(unit(2.))
                    .child(
                        div()
                            .id(key("status"))
                            .test_support()
                            .line_height(text(18.))
                            .min_h(text(18.))
                            .truncate()
                            .child(transfer_status(t, zh)),
                    )
                    .children(date_time(t).map(|s| {
                        div()
                            .id(key("time"))
                            .test_support()
                            .text_size(text(10.))
                            .line_height(text(15.))
                            .min_h(text(15.))
                            .truncate()
                            .child(s)
                    })),
            )
            .child(
                div()
                    .id(key("meta"))
                    .test_support()
                    .min_w_0()
                    .text_right()
                    .truncate()
                    .child(metadata(t, zh, masked, progress)),
            );
        let row = div()
            .id(key("row"))
            .test_support()
            .flex()
            .flex_col()
            .flex_none()
            .gap(unit(6.))
            .py(unit(9.))
            .px(unit(10.))
            .rounded(unit(6.))
            .font_weight(FontWeight::NORMAL)
            .text_size(text(11.))
            .line_height(text(16.))
            .hover(move |s| s.bg(p.hover))
            .child(head)
            .child(details)
            .when(!t["totalBytes"].is_null(), |d| {
                d.child(
                    div()
                        .id(key("progress"))
                        .test_support()
                        .w_full()
                        .h(unit(5.))
                        .rounded_full()
                        .overflow_hidden()
                        .bg(if p.dark {
                            p.text.opacity(0.12)
                        } else {
                            p.muted.opacity(0.18)
                        })
                        .child(TransferProgress {
                            id: format!("transfer-progress-{id}").into(),
                            progress,
                            color: match status {
                                "done" if p.dark => p.success,
                                "failed" if p.dark => p.danger,
                                _ => p.accent,
                            },
                        }),
                )
            });
        let partial = field(t, "partialPath");
        let message = field(t, "message");
        let value = |raw: &str| {
            if masked {
                "••••".to_owned()
            } else {
                raw.to_owned()
            }
        };
        row.children(
            [
                (
                    "destination",
                    tr(zh, "目标路径：", "Destination:"),
                    field(t, "destinationPath"),
                ),
                (
                    "temporary",
                    tr(zh, "临时文件：", "Temporary file:"),
                    if matches!(status, "done" | "canceled") {
                        ""
                    } else {
                        partial
                    },
                ),
            ]
            .into_iter()
            .filter(|(_, _, v)| !v.is_empty())
            .map(|(role, prefix, raw)| {
                let tip = value(raw);
                div()
                    .id(key(role))
                    .test_support()
                    .min_h(text(16.))
                    .truncate()
                    .text_color(p.faint)
                    .child(format!("{prefix} {tip}"))
                    .tooltip(move |w, cx| crate::ui::compact_tip(tip.clone(), w, cx))
            }),
        )
        .when(!message.is_empty() && message != partial, |d| {
            let tip = value(message);
            d.child(
                div()
                    .id(key("message"))
                    .test_support()
                    .min_h(text(16.))
                    .flex()
                    .items_center()
                    .gap(unit(4.))
                    .text_color(p.faint)
                    .when_some(current_item(t, zh), |d, label| {
                        d.child(
                            div()
                                .id(key("current"))
                                .test_support()
                                .flex_none()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(label),
                        )
                    })
                    .child(div().min_w_0().truncate().child(tip.clone()))
                    .tooltip(move |w, cx| crate::ui::compact_tip(tip.clone(), w, cx)),
            )
        })
    }
}

fn action_labels(action: Action, status: &str, zh: bool) -> (&'static str, &'static str) {
    match action {
        Action::Pause => (tr(zh, "暂停", "Pause"), tr(zh, "暂停中", "Pausing")),
        Action::Resume => (tr(zh, "继续", "Resume"), tr(zh, "继续中", "Resuming")),
        Action::Discard | Action::ForceDiscard if matches!(status, "running" | "queued") => {
            (tr(zh, "终止", "Stop"), tr(zh, "终止中", "Stopping"))
        }
        Action::Discard | Action::ForceDiscard => {
            (tr(zh, "丢弃", "Discard"), tr(zh, "清理中", "Discarding"))
        }
        _ => unreachable!("unexpected transfer row action"),
    }
}

fn current_item(t: &Value, zh: bool) -> Option<&'static str> {
    if t["manifest"].is_null() || super::completed(t) {
        return None;
    }
    Some(match field(t, "direction") {
        "copy" => tr(zh, "服务器间复制", "Server-to-server copy"),
        "download" => tr(zh, "当前下载项目：", "Current download item:"),
        _ => tr(zh, "当前上传项目：", "Current upload item:"),
    })
}

fn date_time(t: &Value) -> Option<String> {
    let ts = if t["updatedAt"].is_null() {
        &t["createdAt"]
    } else {
        &t["updatedAt"]
    };
    let at = chrono::DateTime::from_timestamp_millis(ts.as_i64()?)?;
    Some(
        at.with_timezone(&chrono::Local)
            .format("%Y-%m-%d %H:%M:%S")
            .to_string(),
    )
}

#[cfg(test)]
mod tests {
    use super::{Action, action_labels, current_item, metadata};
    use serde_json::json;

    #[test]
    fn unknown_total_hides_percent_but_zero_total_is_known() {
        let mut task = json!({"direction":"download","transferredBytes":1536,"speed":"3 KB/s"});
        assert_eq!(
            metadata(&task, false, false, 25.),
            "Download · 2 KB · 3 KB/s"
        );
        task["totalBytes"] = json!(0);
        assert_eq!(
            metadata(&task, false, false, 100.),
            "Download · 2 KB / 0 B · 3 KB/s · 100%"
        );
        task["transferredBytes"] = json!(null);
        assert_eq!(metadata(&task, true, false, 0.), "下载 · 0 B · 3 KB/s · 0%");
    }

    #[test]
    fn row_action_and_manifest_labels_follow_status() {
        for action in [Action::Discard, Action::ForceDiscard] {
            for status in ["queued", "running"] {
                assert_eq!(action_labels(action, status, false), ("Stop", "Stopping"));
            }
            for status in ["paused", "interrupted", "failed"] {
                assert_eq!(action_labels(action, status, true), ("丢弃", "清理中"));
            }
        }
        let mut task = json!({"status":"running","direction":"copy"});
        assert_eq!(current_item(&task, false), None);
        task["manifest"] = json!({});
        assert_eq!(current_item(&task, false), Some("Server-to-server copy"));
        task["direction"] = json!("download");
        assert_eq!(current_item(&task, true), Some("当前下载项目："));
        task["direction"] = json!("upload");
        assert_eq!(current_item(&task, false), Some("Current upload item:"));
        for status in ["done", "failed", "canceled"] {
            task["status"] = json!(status);
            assert_eq!(current_item(&task, false), None);
        }
    }

    #[gpui_kit::test]
    fn resume_keeps_row_geometry_and_disables_discard(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{px, size, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for (zh, scale) in [(true, 1.), (false, 1.25), (true, 1.5), (false, 2.)] {
            cx.simulate_scale_factor_change(scale);
            cx.simulate_resize(size(px(1280.), px(820.)));
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.zh = zh;
                    ws.navigate(crate::Page::Transfers, cx);
                    ws.preview_transfer_tasks(
                        json!([{
                            "id":"sample", "status":"paused", "resumable":true,
                            "direction":"upload", "name":"archive", "manifest":{},
                            "message":"archive/a.txt", "destinationPath":"/tmp/archive",
                            "partialPath":"/tmp/archive.fileterm-part"
                        }]),
                        cx,
                    );
                });
                w.render_frame(cx);
                w.click("session-transfers", cx);
                w.render_frame(cx);
                let resume = w.find("queue-Resume-sample").bounds();
                let discard = w.find("queue-Discard-sample").bounds();
                let name = w.find("queue-name-sample").bounds();
                assert!(name.right() <= resume.left() && resume.right() < discard.left());
                // GPUI snaps both edges to the display grid (27 or 28 pixels at 125%).
                let physical_height = (f32::from(resume.size.height) * scale).round();
                let target = 22. * scale;
                assert!(physical_height == target.floor() || physical_height == target.ceil());
                assert_eq!(resume.size.height, discard.size.height);
                assert!(w.try_find("queue-current-sample").is_some());
                assert!(w.try_find("queue-temporary-sample").is_some());
                assert!(w.try_find("queue-destination-sample").is_some());
                assert!(w.try_find("queue-progress-sample").is_none());
                assert!(w.try_find("queue-time-sample").is_none());
                w.click("queue-Resume-sample", cx);
                w.render_frame(cx);
                let busy = w.find("queue-Resume-sample");
                assert_eq!(busy.bounds(), resume);
                assert_eq!(busy.label(), Some(if zh { "继续中" } else { "Resuming" }));
                assert_eq!(busy.disabled(), Some(true));
                assert_eq!(w.find("queue-Discard-sample").bounds(), discard);
                assert_eq!(w.find("queue-Discard-sample").disabled(), Some(true));
                assert_eq!(w.find("queue-name-sample").bounds(), name);
                view.update(cx, |ws, cx| {
                    let task = &mut ws.sessions.snapshot["transfers"][0];
                    task["status"] = json!("done");
                    task["progress"] = json!(100.);
                    task["totalBytes"] = json!(0);
                    task["createdAt"] = json!(0);
                    task["message"] = task["partialPath"].clone();
                    task["resumable"] = json!(false);
                    cx.notify();
                });
                w.render_frame(cx);
                assert!(w.try_find("queue-progress-sample").is_some());
                assert!(w.try_find("queue-time-sample").is_some());
                assert!(w.try_find("queue-temporary-sample").is_none());
                assert!(w.try_find("queue-message-sample").is_none());
                assert!(w.try_find("queue-Resume-sample").is_none());
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn size_units_and_masked_copy_names() {
        assert_eq!(super::bytes(&json!(1536)).unwrap(), "2 KB");
        assert_eq!(super::bytes(&json!(1572864)).unwrap(), "1.5 MB");
        assert_eq!(super::bytes(&json!(-1)), None);
        let task = json!({"direction":"copy","copySource":{"name":"origin","targetName":"target"},"transferredBytes":0,"totalBytes":1024});
        assert_eq!(
            super::metadata(&task, false, true, 0.),
            "•••• → •••• · 0 B / 1 KB · 0%"
        );
    }
}
