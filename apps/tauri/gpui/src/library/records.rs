use super::{actions::Action, field};
use crate::ui::unit;
use crate::{Workspace, chrome::HoverButton, tr};
use gpui_kit::{
    AnyElement, Context, Div, FontWeight, Role, component::tooltip::Tooltip, div, prelude::*,
};
use serde_json::Value;

fn approval(value: &str, zh: bool) -> &'static str {
    match value {
        "user" => tr(zh, "人工批准", "Approved"),
        "blocked-by-policy" => tr(zh, "策略拦截", "Blocked"),
        "not-required" => tr(zh, "免审批", "Auto"),
        "pending" => tr(zh, "等待审批", "Pending"),
        "rejected" => tr(zh, "已拒绝", "Rejected"),
        "dismissed" => tr(zh, "已取消", "Dismissed"),
        "timed-out" => tr(zh, "审批超时", "Timed out"),
        "delegated-to-terminal" => tr(zh, "转交终端", "Delegated to terminal"),
        "approval-error" => tr(zh, "审批失败", "Approval error"),
        _ => tr(zh, "未知（旧记录）", "Unknown (legacy)"),
    }
}

fn result(value: &str, zh: bool) -> &'static str {
    match value {
        "started" => tr(zh, "处理中", "Processing"),
        "accepted" => tr(zh, "已受理", "Accepted"),
        "outcome-uncertain" => tr(zh, "结果不确定", "Outcome uncertain"),
        "command-succeeded" => tr(zh, "命令成功", "Command succeeded"),
        "command-failed" => tr(zh, "命令失败", "Command failed"),
        "call-succeeded" => tr(zh, "调用成功", "Succeeded"),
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
        block.flex_basis(unit(0.)).flex_grow(-width[i])
    }
}
pub(super) fn mono() -> &'static str {
    if cfg!(target_os = "windows") {
        "Consolas"
    } else {
        "JetBrains Mono"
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
                    tr(zh, "内容", "Content"),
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
        let time = chrono::DateTime::parse_from_rfc3339(ts)
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%m-%d %H:%M:%S")
                    .to_string()
            })
            .unwrap_or_else(|_| ts.to_owned());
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
        let detail = summary(
            data,
            self.store.preferences["maskConnectionAddresses"] == true,
        );
        let duration = data["durationMs"]
            .as_u64()
            .map(|ms| format!("{ms} ms"))
            .unwrap_or_else(|| "—".to_owned());
        let button = line(short)
            .id(format!("record-{idx}"))
            .role(Role::Button)
            .tab_index(0)
            .aria_label(format!("{time} {action} {approval} {detail} {label}"))
            .cursor_pointer()
            .h(unit(36.))
            .text_size(crate::ui::text(13.))
            .border_color(p.border)
            .focus_visible(|s| s.border_1().border_color(p.focus_ring))
            .child(
                cell(0, short)
                    .font_family(mono())
                    .text_size(crate::ui::text(11.))
                    .text_color(p.faint)
                    .child(time),
            )
            .child(
                cell(1, short)
                    .flex()
                    .items_center()
                    .gap(unit(6.))
                    .child(div().truncate().child(action))
                    .child(
                        div()
                            .h(unit(20.))
                            .min_w(unit(36.))
                            .flex_shrink_0()
                            .flex()
                            .justify_center()
                            .items_center()
                            .rounded_full()
                            .border_1()
                            .border_color(src_color.opacity(0.42))
                            .font_family(mono())
                            .text_size(crate::ui::text(10.))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(src_color)
                            .child(source.to_ascii_uppercase()),
                    ),
            )
            .child(
                cell(2, short).flex().child(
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
                    .font_family(mono())
                    .text_size(crate::ui::text(11.))
                    .text_color(p.faint)
                    .child(detail.clone())
                    .tooltip(move |w, cx| Tooltip::new(detail.clone()).build(w, cx)),
            )
            .child(
                cell(4, short)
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
                            .font_family(mono())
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
