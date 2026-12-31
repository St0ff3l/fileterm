use super::{controls::*, *};
use crate::ui::unit;
use gpui_kit::base::Radio;

fn preview(p: Palette, server: bool, selected: bool, terminal: Hsla) -> Div {
    let bar = |width, height, color| {
        div()
            .w(relative(width))
            .h(unit(height))
            .rounded(unit(2.))
            .bg(color)
    };
    let brand = if server { 0.27 } else { 0.25 };
    let block = p.sidebar.blend(p.active.opacity(0.72));
    let info = div()
        .flex()
        .flex_col()
        .gap(unit(5.))
        .py(unit(6.))
        .px(unit(5.))
        .w(relative(if server { 0.22 } else { brand }))
        .h_full()
        .bg(p.sidebar)
        .child(bar(1., 12., block))
        .child(bar(1., 22., block));
    let nav = div()
        .flex()
        .flex_col()
        .w(relative(brand))
        .h_full()
        .py(unit(6.))
        .px(unit(5.))
        .gap(unit(4.))
        .bg(p.sidebar)
        .child(bar(1., 6., p.highlight))
        .children([0, 1].map(|_| bar(1., 6., p.active)))
        .child(bar(1., 1., p.border).my(unit(2.)))
        .children(
            [p.success, p.faint.opacity(0.6)]
                .into_iter()
                .enumerate()
                .map(|(i, color)| {
                    line()
                        .gap(unit(4.))
                        .child(div().size(unit(4.)).rounded_full().bg(color))
                        .child(bar(if i == 0 { 1. } else { 0.68 }, 4., p.active))
                }),
        );
    let body = div()
        .flex()
        .flex_col()
        .flex_1()
        .h_full()
        .px(unit(9.))
        .py(unit(8.))
        .gap(unit(5.))
        .bg(terminal)
        .child(bar(0.28, 4., p.highlight.opacity(0.7)))
        .children([0.78, 0.58, 0.38].map(|width| bar(width, 4., p.faint.opacity(0.22))));
    let panes = div().flex().flex_1().min_h_0().overflow_hidden();
    div()
        .px(unit(18.))
        .py(unit(16.))
        .bg(p.card.blend(p.bg.opacity(0.68)))
        .border_b_1()
        .border_color(if selected {
            p.border.blend(p.highlight.opacity(0.28))
        } else {
            p.border
        })
        .child(
            div()
                .w_full()
                .aspect_ratio(16. / 9.)
                .flex()
                .flex_col()
                .rounded(unit(6.))
                .overflow_hidden()
                .border_1()
                .border_color(if selected {
                    p.border_default.blend(p.highlight.opacity(0.45))
                } else {
                    p.border_default
                })
                .child(
                    line()
                        .h(unit(18.))
                        .flex_none()
                        .bg(p.titlebar)
                        .gap(unit(4.))
                        .child(
                            line()
                                .w(relative(brand))
                                .h_full()
                                .pl(unit(7.))
                                .gap(unit(3.))
                                .bg(p.sidebar)
                                .children((0..3).map(|_| {
                                    div().size(unit(4.)).rounded_full().bg(p.border_strong)
                                })),
                        )
                        .children((0..if server { 2 } else { 4 }).map(|i| {
                            div()
                                .when(i == 0, |d| d.ml(unit(2.)))
                                .w(unit(24.))
                                .h(unit(10.))
                                .rounded_t(unit(3.))
                                .self_end()
                                .bg(if i == 0 { p.highlight } else { p.active })
                        })),
                )
                .child(if server {
                    panes.child(nav).child(body).child(info)
                } else {
                    panes.child(info).child(body)
                }),
        )
}

impl Workspace {
    pub(crate) fn server_mode(&self) -> bool {
        self.store.preferences["workspaceMode"] == "server-management"
    }

    pub(super) fn mode_picker(&self, stacked: bool, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let cards = [
            (
                "standard",
                tr(zh, "默认模式", "Default mode"),
                tr(
                    zh,
                    "使用当前的首页、连接工作区和标签栏。",
                    "Use the existing home, connection workspace, and tab bar.",
                ),
            ),
            (
                "server-management",
                tr(zh, "多服务器管理模式", "Multi-server management"),
                tr(
                    zh,
                    "左侧导航管理页面和分组连接，顶部只显示已打开的连接会话。",
                    "Use the left navigation for pages and grouped connections; keep open connection sessions in the top bar.",
                ),
            ),
        ];
        let choices = cards.map(|(mode, title, detail)| {
            let server = mode == "server-management";
            let selected = self.server_mode() == server;
            let change = cx.listener(move |ws, _: &ClickEvent, w, cx| {
                if ws.server_mode() != server {
                    ws.set_preference(json!({"workspaceMode":mode}), w, cx)
                }
            });
            Radio::new(("mode-radio", server as usize))
                .set_position(server as usize + 1, 2)
                .accessibility_label(title)
                .checked(selected)
                .flex()
                .flex_col()
                .when(stacked, |d| d.w_full().flex_none())
                .when(!stacked, |d| d.flex_1())
                .min_w_0()
                .overflow_hidden()
                .rounded(unit(10.))
                .bg(if selected {
                    p.card.blend(p.highlight.opacity(0.06))
                } else {
                    p.card
                })
                .border_1()
                .cursor_pointer()
                .border_color(if selected { p.highlight } else { p.border })
                .when(!selected, |d| {
                    d.hover(move |s| {
                        s.border_color(p.border_default)
                            .bg(p.card.blend(p.hover.opacity(0.55)))
                    })
                })
                .child(preview(p, server, selected, self.terminal_colors.bg))
                .child(
                    div()
                        .px(unit(16.))
                        .pt(unit(14.))
                        .pb(unit(16.))
                        .flex()
                        .flex_col()
                        .gap(unit(6.))
                        .child(
                            line()
                                .justify_between()
                                .text_size(crate::ui::text(14.))
                                .line_height(crate::ui::text(18.2))
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(title)
                                .child(radio_mark(p, selected)),
                        )
                        .child(
                            div()
                                .text_size(crate::ui::text(12.))
                                .line_height(crate::ui::text(18.6))
                                .text_color(p.muted)
                                .child(detail),
                        ),
                )
                .on_change(move |value, ev, w, cx| {
                    if value {
                        change(ev, w, cx)
                    }
                })
        });
        section(p,tr(zh,"工作模式","Workspace mode")).child(hint(p,tr(zh,"选择 FileTerm 的工作空间。切换后立即生效。","Choose the FileTerm workspace. Changes apply right away.")).mt(unit(-4.)))
        .child(div().flex().when(stacked, |d| d.flex_col()).gap(unit(16.)).children(choices))
        .when(self.server_mode(),|d|d.child(self.pref_select("topologyServiceProbeIntervalSeconds",tr(zh,"拓扑服务探测间隔","Topology service probe interval"),
            tr(zh,"打开拓扑画板或修改探测项时立即检查，之后按此间隔检查所有服务。","Checks immediately when you open the topology board or change its targets, then checks all services at this interval."),
            [20,30,60,120,300].map(|n|(json!(n),format!("{n} {}",tr(zh,"秒","sec")))).to_vec(),cx)))
    }
}
