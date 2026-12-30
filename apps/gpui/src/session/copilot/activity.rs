use super::{Chat, messages::copy_button, review::Decision, tr};
use crate::ui::PanelButton as _;
use crate::{
    Palette,
    ui::{text, unit},
};
use fileterm_lib::services::ai::{AiCommandRisk, AiToolActivity, AiToolCallResult};
use gpui_kit::{
    component::{Disableable, Sizable, button::ButtonVariants},
    prelude::*,
    *,
};

pub(super) fn record(items: &mut [AiToolActivity], result: AiToolCallResult) {
    if let Some(item) = items.iter_mut().find(|i| {
        i.proposal.id == result.proposal_id
            && i.result
                .as_ref()
                .is_none_or(|r| r.status == "input-required")
    }) {
        item.result = Some(result);
    }
}

fn output(id: &'static str, body: &str, tone: Hsla, p: Palette) -> impl IntoElement {
    crate::scroll::bounded(
        id,
        144.,
        div()
            .py(unit(8.))
            .pl(unit(9.))
            .pr(unit(30.))
            .text_color(tone)
            .bg(p.bg)
            .font_family("JetBrains Mono")
            .text_size(text(10.))
            .line_height(text(14.5))
            .whitespace_normal()
            .child(body.to_owned()),
        p,
    )
}

fn result_details(result: &AiToolCallResult, p: Palette, zh: bool) -> Div {
    let mut row = div().flex().flex_col().min_w_0().gap(unit(6.));
    if result.status == "executed-in-terminal" {
        row = row.child(tr(
            zh,
            "命令已在当前可见终端执行，后台不会再次执行。",
            "The command ran in the visible terminal. It will not run again in the background.",
        ));
    } else if let Some(reason) = &result.reason {
        row = row.child(div().text_color(p.warning).child(reason.clone()));
    }
    if let Some(out) = result.stdout.as_deref().filter(|s| !s.is_empty()) {
        row = row.child(output("tool-output", out, p.text, p));
    }
    if let Some(err) = result.stderr.as_deref().filter(|s| !s.is_empty()) {
        row = row.child(output("tool-stderr", err, p.danger, p));
    }
    let mut details = Vec::new();
    if let Some(code) = result.exit_code {
        details.push(format!("{} {code}", tr(zh, "退出码", "Exit")));
    }
    if let Some(duration) = result.duration_ms {
        details.push(format!("{duration} ms"));
    }
    if result.status == "timeout"
        && let Some(limit) = result.timeout_ms
    {
        details.push(format!("{} {limit} ms", tr(zh, "超时", "Timeout")));
    }
    if result.output_truncated == Some(true) {
        details.push(tr(zh, "输出已截断", "Output truncated").to_owned());
    }
    row.when(!details.is_empty(), |row| row.child(details.join(" · ")))
}

pub(super) fn card(
    message: &str,
    item: &AiToolActivity,
    p: Palette,
    zh: bool,
    review: Option<Div>,
) -> Stateful<Div> {
    let proposal = &item.proposal;
    let result = item.result.as_ref();
    let status = result.map(|r| r.status.as_str());
    let label = match status {
        Some("executed") => tr(zh, "已执行", "Executed"),
        Some("input-required") => tr(zh, "等待前台输入", "Waiting for foreground input"),
        Some("executed-in-terminal") => tr(zh, "已在终端执行", "Executed in terminal"),
        Some("cancelled") => tr(zh, "已取消", "Cancelled"),
        Some("rejected") => tr(zh, "已拒绝", "Rejected"),
        Some("auto-blocked") => tr(zh, "已阻止", "Blocked"),
        Some("timeout") => tr(zh, "已超时", "Timed out"),
        Some("target-changed") => tr(zh, "目标已变化", "Target changed"),
        Some("invalid") => tr(zh, "命令无效", "Invalid command"),
        Some(_) => tr(zh, "执行失败", "Execution failed"),
        None if review.is_some() => tr(zh, "命令审批", "Command review"),
        None => tr(zh, "等待工具执行", "Waiting for tool execution"),
    };
    let (risk, color) = match proposal.risk {
        AiCommandRisk::ReadOnly => (tr(zh, "只读", "Read-only"), p.success),
        AiCommandRisk::Mutating => (tr(zh, "会修改", "Mutating"), p.warning),
        AiCommandRisk::Privileged => (tr(zh, "需权限", "Privileged"), p.danger),
        AiCommandRisk::Destructive => (tr(zh, "高风险", "Destructive"), p.danger),
        AiCommandRisk::Unknown => (tr(zh, "风险未知", "Unknown risk"), p.muted),
    };
    let warn = !matches!(
        status,
        None | Some("executed" | "executed-in-terminal" | "input-required" | "cancelled")
    );
    let heading = div()
        .flex()
        .flex_wrap()
        .items_center()
        .justify_between()
        .gap(unit(8.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(label)
        .child(
            div()
                .px(unit(5.))
                .py(unit(3.))
                .rounded_full()
                .text_size(text(9.))
                .border_1()
                .border_color(color.opacity(0.44))
                .text_color(color)
                .child(risk),
        );
    let command = div()
        .flex()
        .gap(unit(8.))
        .p(unit(8.))
        .bg(p.bg)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .font_family("JetBrains Mono")
                .text_size(text(12.))
                .child(proposal.command.clone()),
        )
        .child(copy_button(
            "copy-tool",
            proposal.command.clone().into(),
            tr(zh, "复制命令", "Copy command"),
            p,
            zh,
        ));
    div()
        .id(format!("tool-{message}-{}", proposal.id))
        .flex()
        .flex_col()
        .min_w_0()
        .w_full()
        .gap(unit(6.))
        .p(unit(9.))
        .border_1()
        .border_color(if warn {
            p.danger.opacity(0.4)
        } else {
            p.border
        })
        .rounded(unit(9.))
        .bg(p.section)
        .text_color(p.muted)
        .text_size(text(10.))
        .whitespace_normal()
        .child(heading)
        .children(proposal.explanation.clone())
        .child(command)
        .children(result.map(|r| result_details(r, p, zh)))
        .children(review)
}

impl Chat {
    pub(super) fn approval_controls(
        &self,
        item: &AiToolActivity,
        p: Palette,
        cx: &Context<Self>,
    ) -> Option<Div> {
        let id = item.proposal.approval_request_id.as_deref()?;
        let review = self.pending.as_ref()?.review(id)?;
        let (gate, proposal) = (review.gate, review.proposal);
        if proposal.id != item.proposal.id {
            return None;
        }
        let ticket = self.generation;
        let zh = self.zh;
        let mut row = div()
            .flex()
            .flex_col()
            .gap(unit(6.))
            .pt(unit(1.))
            .min_w_0()
            .text_size(text(10.))
            .text_color(p.muted);
        if !gate.waiting() {
            return Some(row.child(if gate.sending() {
                tr(zh, "正在提交决定…", "Submitting decision…")
            } else if gate.expired() {
                tr(zh, "审批已过期", "Approval expired")
            } else {
                tr(
                    zh,
                    "决定已提交，等待结果…",
                    "Decision sent. Waiting for result…",
                )
            }));
        }
        let matches = review.matches;
        if !matches {
            row = row.child(div().text_color(p.danger).child(tr(
                zh,
                "命令、风险或目标不一致，仅可拒绝。",
                "The command, risk or target changed. Only rejection is available.",
            )));
        } else {
            row = row.child(div().text_size(text(9.)).child(format!(
                "{} · {}",
                gate.target,
                proposal.target.cwd.as_deref().unwrap_or("~")
            )));
            let summary = if zh {
                gate.summary.clone()
            } else if proposal.target.network_device {
                "Run one native command in the visible network terminal.".into()
            } else {
                "Approval uses a separate SSH channel. Handoff runs in the visible terminal instead.".into()
            };
            row = row.child(summary);
        }
        if gate.failed {
            row = row.child(div().text_color(p.danger).child(tr(
                zh,
                "提交失败，请核对状态再试。",
                "Submission failed. Check the request and try again.",
            )));
        }
        if matches && gate.risk_required(proposal) {
            let key = id.to_owned();
            row = row.child(
                crate::ui::selection::SelectionControl::new(format!("review-risk-{id}"))
                    .checked(gate.acknowledged)
                    .label(tr(
                        zh,
                        "我已了解本条命令的风险",
                        "I understand this command’s risks",
                    ))
                    .on_change(cx.listener(move |chat, checked: &bool, _, cx| {
                        chat.acknowledge_risk(ticket, &key, *checked, cx)
                    })),
            );
        }
        let action = |name: &str, label: &'static str, choice: Decision| {
            let key = id.to_owned();
            p.action_button(format!("review-{name}-{id}"))
                .ghost()
                .small()
                .compact_label(label)
                .disabled(!review.permits(choice))
                .on_click(cx.listener(move |chat, _, _, cx| chat.decide(ticket, &key, choice, cx)))
        };
        let approve = action(
            "approve",
            tr(zh, "允许一次", "Allow once"),
            Decision::Approve,
        );
        let handoff = action(
            "handoff",
            tr(zh, "交给终端", "Run in terminal"),
            Decision::Handoff,
        )
        .when(proposal.command.chars().any(char::is_control), |b| {
            let hint = tr(
                zh,
                "只支持不含控制符的单行命令",
                "Only a single line without control characters can be handed off",
            );
            b.map(crate::ui::button_tip(hint))
                .accessibility_label(format!(
                    "{} · {hint}",
                    tr(zh, "交给终端", "Run in terminal")
                ))
        });
        Some(
            row.child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_end()
                    .gap(unit(4.))
                    .child(action("reject", tr(zh, "拒绝", "Reject"), Decision::Reject))
                    .child(handoff)
                    .child(approve),
            ),
        )
    }
}
