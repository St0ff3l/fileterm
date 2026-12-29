use super::{messages::copy_button, tr};
use crate::Palette;
use crate::ui::unit;
use fileterm_lib::services::ai::{AiCommandRisk, AiToolActivity, AiToolCallResult};
use gpui_kit::{prelude::*, *};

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

pub(super) fn cards<'a>(
    message: &'a str,
    items: &'a [AiToolActivity],
    p: Palette,
    zh: bool,
) -> impl Iterator<Item = Stateful<Div>> + 'a {
    items.iter().map(move |item|{
 let a=&item.proposal;
 let result=item.result.as_ref();
 let status=match result.map(|r|r.status.as_str()){
 Some("executed")=>tr(zh,"已执行","Executed"),
 Some("input-required")=>tr(zh,"等待前台输入","Waiting for foreground input"),
 Some("executed-in-terminal")=>tr(zh,"已在终端执行","Executed in terminal"),
 Some("cancelled")=>tr(zh,"已取消","Cancelled"),
 Some("rejected"|"auto-blocked")=>tr(zh,"未执行","Not executed"),
 Some(_)=>tr(zh,"执行失败","Execution failed"),
 None=>tr(zh,"等待工具执行","Waiting for tool execution"),
 };
 let (risk,color)=match a.risk{
 AiCommandRisk::ReadOnly=>(tr(zh,"只读","Read-only"),p.success),
 AiCommandRisk::Mutating=>(tr(zh,"会修改","Mutating"),p.warning),
 AiCommandRisk::Privileged=>(tr(zh,"需权限","Privileged"),p.danger),
 AiCommandRisk::Destructive=>(tr(zh,"高风险","Destructive"),p.danger),
 AiCommandRisk::Unknown=>(tr(zh,"风险未知","Unknown risk"),p.muted),
 };
 let reason=result.and_then(|r|if r.status=="executed-in-terminal"{
 Some(tr(zh,"命令已在当前可见终端执行，Copilot 不会再通过后台通道重复执行。","The command ran in the visible terminal. Copilot will not run it again in the background.").to_owned())
 }else{r.reason.clone()});
 div().id(format!("tool-{message}-{}",a.id)).flex().flex_col().min_w_0().gap(unit(8.)).p(unit(10.)).border_1().border_color(p.border).rounded(unit(9.)).bg(p.section).text_color(p.muted).text_size(crate::ui::text(12.)).whitespace_normal()
 .child(div().flex().flex_wrap().items_center().gap(unit(8.)).child(status).child(div().px(unit(5.)).py(unit(3.)).rounded_full().text_size(crate::ui::text(9.)).font_weight(FontWeight::SEMIBOLD).border_1().border_color(color.opacity(0.44)).text_color(color).child(risk)))
 .children(a.explanation.clone())
 .child(div().flex().gap(unit(8.)).p(unit(8.)).bg(p.bg).child(div().flex_1().min_w_0().font_family("JetBrains Mono").child(a.command.clone())).child(copy_button("copy-tool",a.command.clone().into(),tr(zh,"复制命令","Copy command"),p)))
 .children(reason.map(|s|div().text_color(p.warning).child(s)))
 .when_some(result.and_then(|r|r.stdout.as_ref()).filter(|s|!s.is_empty()),|d,out|d.child(crate::scroll::bounded("tool-output",144.,div().py(unit(8.)).pl(unit(9.)).pr(unit(30.)).text_color(p.text).bg(p.bg).font_family("JetBrains Mono").text_size(crate::ui::text(10.)).line_height(crate::ui::text(14.5)).child(out.clone()),p)))
 })
}
