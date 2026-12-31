use super::{Action, Workspace, clearable, field, tr, transfer_actions};
use crate::library::rows::transfer_status;
use crate::ui::PanelButton as _;
use crate::ui::{design, segmented::Segments, text, unit};
use gpui_kit::{
    component::{Disableable, button::ButtonVariants},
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
    let size = bytes(&t["totalBytes"]).map(|total| match bytes(&t["transferredBytes"]) {
        Some(sent) => format!("{sent} / {total}"),
        None => total,
    });
    [
        direction,
        size.unwrap_or_default(),
        field(t, "speed").to_owned(),
        format!("{progress}%"),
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
                        .text_color(p.muted)
                        .text_size(text(11.))
                        .disabled(ids.is_empty() || ids.iter().any(|id| c.pending.contains(id)))
                        .toolbar_label(tr(zh, "清理记录", "Clear History"))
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
            .children(tasks.into_iter().map(|t| self.transfer_card(t, cx)));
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

    fn transfer_card(&self, t: &Value, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let id = field(t, "id");
        let status = field(t, "status");
        let color = match status {
            "done" => p.success,
            "failed" => p.danger,
            _ => p.accent,
        };
        let progress = t["progress"].as_f64().unwrap_or(0.).clamp(0., 100.).round() as f32;
        let head = div()
            .flex()
            .items_center()
            .gap(unit(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .font_weight(FontWeight::SEMIBOLD)
                    .child(field(t, "name").to_owned()),
            )
            .children(
                transfer_actions(t)
                    .into_iter()
                    .filter(|a| *a != Action::Clear)
                    .map(|a| {
                        let id = id.to_owned();
                        p.action_button(SharedString::from(format!("queue-{a:?}-{id}")))
                            .ghost()
                            .h(unit(22.))
                            .text_size(text(11.))
                            .disabled(self.library.transfers.pending.contains(&id))
                            .toolbar_label(a.info(zh).0)
                            .on_click(
                                cx.listener(move |ws, _, w, cx| ws.transfer_action(a, &id, w, cx)),
                            )
                    }),
            );
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let time = t["updatedAt"]
            .as_i64()
            .or_else(|| t["createdAt"].as_i64())
            .and_then(chrono::DateTime::from_timestamp_millis)
            .map(|at| {
                at.with_timezone(&chrono::Local)
                    .format("%Y-%m-%d %H:%M:%S")
                    .to_string()
            });
        let details = div()
            .flex()
            .items_center()
            .gap(unit(8.))
            .text_color(p.muted)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .child(transfer_status(t, zh))
                    .children(time.map(|s| div().text_size(text(10.)).child(s))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .text_right()
                    .truncate()
                    .child(metadata(t, zh, masked, progress)),
            );
        let partial = field(t, "partialPath");
        let message = field(t, "message");
        div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .py(unit(9.))
            .px(unit(10.))
            .rounded(unit(8.))
            .bg(p.panel)
            .child(head)
            .child(details)
            .child(
                div()
                    .w_full()
                    .h(unit(5.))
                    .rounded_full()
                    .bg(p.border)
                    .child(TransferProgress {
                        id: format!("transfer-progress-{id}").into(),
                        progress,
                        color,
                    }),
            )
            .children(
                [
                    field(t, "destinationPath"),
                    if matches!(status, "done" | "canceled") {
                        ""
                    } else {
                        partial
                    },
                    if message == partial { "" } else { message },
                ]
                .into_iter()
                .filter(|v| !v.is_empty())
                .map(|v| {
                    let label = if v == field(t, "destinationPath") {
                        tr(zh, "目标路径：", "Destination: ")
                    } else if v == partial {
                        tr(zh, "临时文件：", "Temporary file: ")
                    } else {
                        ""
                    };
                    div()
                        .truncate()
                        .text_color(p.muted)
                        .text_size(text(11.))
                        .child(format!("{label}{}", if masked { "••••" } else { v }))
                }),
            )
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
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
