mod detail;
use super::{actions::Action, field};
use crate::ui::unit;
use crate::{Workspace, chrome::HoverButton, tr};
use gpui_kit::{AnyElement, Context, Div, FontWeight, Role, div, prelude::*};
use serde_json::Value;

impl super::Library {
    pub(super) fn accept_records(
        &mut self,
        items: Vec<Value>,
        next: Option<String>,
        total: usize,
        append: bool,
    ) {
        if append {
            self.items.extend(items);
        } else {
            self.scroll.set_offset(Default::default());
            self.items = items;
        }
        self.total = total;
        self.cursor = next.filter(|cursor| !cursor.is_empty());
        self.records_loaded = true;
        self.records_error = None;
    }
}

fn approval(value: &str, zh: bool) -> &'static str {
    match value {
        "user" => tr(zh, "人工批准", "Approved"),
        "blocked-by-policy" => tr(zh, "策略拦截", "Blocked"),
        "not-required" => tr(zh, "免审批", "Auto"),
        "pending" => tr(zh, "等待审批", "Awaiting approval"),
        "rejected" => tr(zh, "已拒绝", "Rejected"),
        "dismissed" => tr(zh, "已取消", "Dismissed"),
        "timed-out" => tr(zh, "审批超时", "Approval timed out"),
        "delegated-to-terminal" => tr(zh, "转交终端", "Handed to terminal"),
        "approval-error" => tr(zh, "审批失败", "Approval failed"),
        _ => tr(zh, "未知（旧记录）", "Unknown (legacy)"),
    }
}

fn result(value: &str, zh: bool) -> &'static str {
    match value {
        "started" => tr(zh, "处理中", "In progress"),
        "accepted" => tr(zh, "已受理", "Accepted"),
        "outcome-uncertain" => tr(zh, "结果不确定", "Outcome uncertain"),
        "command-succeeded" => tr(zh, "命令成功", "Command succeeded"),
        "command-failed" => tr(zh, "命令失败", "Command failed"),
        "call-succeeded" => tr(zh, "调用成功", "Call succeeded"),
        "call-failed" => tr(zh, "失败", "Failed"),
        _ => tr(zh, "未知（旧记录）", "Unknown (legacy)"),
    }
}

fn summary(data: &Value, masked: bool) -> String {
    let target = &data["target"];
    let params = &data["params"];
    let path = [
        "path",
        "target_path",
        "remote_path",
        "local_path",
        "cwd",
        "profile_id",
        "tab_id",
    ]
    .into_iter()
    .map(|k| field(params, k))
    .find(|s| !s.trim().is_empty())
    .unwrap_or_default();
    let addr = if field(target, "host").is_empty() {
        field(target, "profileId").to_owned()
    } else {
        super::rows::endpoint(target, masked)
    };
    if path.is_empty() && addr.is_empty() {
        return "—".into();
    }
    if masked {
        return "••••".into();
    }
    [addr.as_str(), path]
        .into_iter()
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" · ")
}

fn local_time(ts: &str, full: bool) -> String {
    chrono::DateTime::parse_from_rfc3339(ts)
        .map(|t| {
            t.with_timezone(&chrono::Local)
                .format(if full {
                    "%Y-%m-%d %H:%M:%S"
                } else {
                    "%m-%d %H:%M:%S"
                })
                .to_string()
        })
        .unwrap_or_else(|_| ts.to_owned())
}

fn result_hint(data: &Value, zh: bool, masked: bool) -> String {
    data["error"]
        .as_str()
        .filter(|e| !masked && !e.is_empty())
        .unwrap_or_else(|| result(field(data, "status"), zh))
        .to_owned()
}

fn line(short: bool) -> Div {
    div()
        .flex()
        .items_center()
        .w_full()
        .flex_shrink_0()
        .px(unit(if short { 12. } else { 16. }))
        .gap(unit(if short { 8. } else { 10. }))
        .border_b_1()
}

fn cell(i: usize, short: bool) -> Div {
    let block = div().min_w_0().truncate();
    let width = if short {
        [94., -1.15, 86., -1., 98.]
    } else {
        [108., -1.25, 100., -1.4, -0.9]
    };
    if width[i] > 0. {
        block.flex_shrink_0().w(unit(width[i]))
    } else {
        let min = if short {
            [0., 80., 0., 60., 0.]
        } else {
            [0., 140., 0., 100., 110.]
        };
        block
            .min_w(unit(min[i]))
            .flex_basis(unit(0.))
            .flex_grow(-width[i])
    }
}
impl Workspace {
    pub(super) fn records_header(&self, short: bool) -> Div {
        let p = self.palette;
        let zh = self.zh;
        line(short)
            .h(unit(34.))
            .bg(p.sidebar)
            .border_color(p.border)
            .text_color(p.faint)
            .text_size(crate::ui::text(11.))
            .children(
                [
                    tr(zh, "时间", "Time"),
                    tr(zh, "动作", "Action"),
                    tr(zh, "审批方式", "Approval"),
                    tr(zh, "内容", "Detail"),
                    tr(zh, "结果", "Result"),
                ]
                .into_iter()
                .enumerate()
                .map(|(i, label)| cell(i, short).when(i == 4, |d| d.text_right()).child(label)),
            )
    }
    pub(super) fn record_row(
        &self,
        idx: usize,
        data: &Value,
        short: bool,
        cx: &Context<Self>,
    ) -> AnyElement {
        let p = self.palette;
        let zh = self.zh;
        let ts = field(data, "ts");
        let time = local_time(ts, false);
        let full_time = local_time(ts, true);
        let id = field(data, "id").to_owned();
        let source = field(data, "source");
        let src_color = match source {
            "cli" => p.highlight,
            "mcp" => p.success,
            _ => p.faint,
        };
        let action = field(data, "action").to_owned();
        let status = field(data, "status");
        let color = match status {
            "command-failed" | "call-failed" => p.danger,
            "outcome-uncertain" => p.warning,
            _ => p.muted,
        };
        let label = result(status, zh);
        let approval = approval(field(data, "approval"), zh);
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let detail = summary(data, masked);
        let hint = result_hint(data, zh, masked);
        let action_hint = action.clone();
        let duration = data["durationMs"]
            .as_u64()
            .map(|ms| format!("{ms} ms"))
            .unwrap_or_else(|| "—".to_owned());
        let keyboard_id = id.clone();
        let button = line(short)
            .id(format!("record-{idx}"))
            .role(Role::Button)
            .focusable()
            .tab_stop(true)
            .capture_key_down(
                cx.listener(move |ws, event: &gpui_kit::KeyDownEvent, w, cx| {
                    if matches!(event.keystroke.key.as_str(), "enter" | "space") {
                        w.prevent_default();
                        cx.stop_propagation();
                        ws.library_action(Action::Details, &keyboard_id, w, cx);
                    }
                }),
            )
            .aria_label(format!(
                "{full_time} {source} {action} {approval} {detail} {label} {duration}"
            ))
            .cursor_pointer()
            .h(unit(36.))
            .text_size(crate::ui::text(13.))
            .border_color(p.border)
            .focus_visible(|s| s.border_2().border_color(p.focus_ring))
            .child(
                cell(0, short)
                    .id(("record-time", idx))
                    .tooltip(move |w, cx| crate::ui::compact_tip(full_time.clone(), w, cx))
                    .font(crate::ui::mono(cx))
                    .text_size(crate::ui::text(11.))
                    .text_color(p.faint)
                    .child(time),
            )
            .child(
                cell(1, short)
                    .id(("record-action", idx))
                    .tooltip(move |w, cx| crate::ui::compact_tip(action_hint.clone(), w, cx))
                    .flex()
                    .items_center()
                    .gap(unit(6.))
                    .child(div().truncate().child(action))
                    .child(
                        div()
                            .h(unit(20.))
                            .min_w(unit(36.))
                            .px(unit(6.))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .items_center()
                            .rounded_full()
                            .border_1()
                            .border_color(if matches!(source, "cli" | "mcp") {
                                p.border.blend(src_color.opacity(0.42))
                            } else {
                                p.border
                            })
                            .font(crate::ui::mono(cx))
                            .text_size(crate::ui::text(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(src_color)
                            .child(source.to_ascii_uppercase()),
                    ),
            )
            .child(
                cell(2, short)
                    .id(("record-approval", idx))
                    .tooltip(move |w, cx| crate::ui::compact_tip(approval, w, cx))
                    .flex()
                    .child(
                        div()
                            .truncate()
                            .h(unit(22.))
                            .line_height(crate::ui::text(20.))
                            .px(unit(6.))
                            .rounded_full()
                            .border_1()
                            .border_color(p.border)
                            .text_color(p.muted)
                            .text_size(crate::ui::text(11.))
                            .child(approval),
                    ),
            )
            .child(
                cell(3, short)
                    .id(format!("record-info-{idx}"))
                    .font(crate::ui::mono(cx))
                    .text_size(crate::ui::text(11.))
                    .text_color(p.faint)
                    .child(detail.clone())
                    .tooltip(move |w, cx| crate::ui::compact_tip(detail.clone(), w, cx)),
            )
            .child(
                cell(4, short)
                    .id(("record-result", idx))
                    .tooltip(move |w, cx| crate::ui::compact_tip(hint.clone(), w, cx))
                    .flex()
                    .flex_col()
                    .items_end()
                    .text_size(crate::ui::text(12.))
                    .text_color(color)
                    .child(
                        div()
                            .truncate()
                            .line_height(crate::ui::text(14.))
                            .child(label),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(10.))
                            .line_height(crate::ui::text(12.))
                            .text_color(p.faint)
                            .font(crate::ui::mono(cx))
                            .child(duration),
                    ),
            )
            .on_click(
                cx.listener(move |ws, _, w, cx| ws.library_action(Action::Details, &id, w, cx)),
            );
        HoverButton::new(button, move |d, t| d.bg(p.hover.opacity(t))).into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn record_hints_respect_mask_and_legacy_fields() {
        let data =
            serde_json::json!({"status":"call-failed","error":"demo.example.test unavailable"});
        assert_eq!(
            result_hint(&data, false, false),
            "demo.example.test unavailable"
        );
        assert_eq!(result_hint(&data, false, true), "Failed");
        assert_eq!(result_hint(&Value::Null, false, false), "Unknown (legacy)");
        assert_eq!(approval("timed-out", false), "Approval timed out");
        assert_eq!(local_time("legacy", true), "legacy");
    }
    #[test]
    fn summary_uses_metadata_and_respects_masking() {
        let data = serde_json::json!({"target":{"host":"demo.example.test","port":22},"params":{"remote_path":"/home/demo","body":"ignored"}});
        assert_eq!(summary(&data, false), "demo.example.test:22 · /home/demo");
        assert_eq!(summary(&data, true), "••••");
        assert_eq!(approval("user", true), "人工批准");
        assert_ne!(
            result("command-failed", true),
            result("outcome-uncertain", true)
        );
    }
}
