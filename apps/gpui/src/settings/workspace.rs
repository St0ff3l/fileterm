use super::{controls::*, *};
use crate::ui::unit;
use gpui_kit::component::radio::Radio;

fn preview(p: Palette, server: bool, selected: bool, terminal: Hsla) -> Div {
    let bar = |width, height, color| {
        div()
            .w(relative(width))
            .h(unit(height))
            .rounded(unit(2.))
            .bg(color)
    };
    let brand = if server { 0.27 } else { 0.25 };
    let info = div()
        .flex()
        .flex_col()
        .gap(unit(6.))
        .p(unit(6.))
        .w(relative(if server { 0.22 } else { brand }))
        .h_full()
        .bg(p.sidebar)
        .child(bar(1., 20., p.border_default))
        .child(bar(1., 36., p.border_default));
    let nav = div()
        .flex()
        .flex_col()
        .w(relative(brand))
        .h_full()
        .p(unit(6.))
        .gap(unit(5.))
        .bg(p.sidebar)
        .child(bar(1., 10., p.selected))
        .child(bar(0.68, 4., p.faint))
        .child(bar(0.8, 4., p.faint))
        .child(bar(1., 1., p.border_default))
        .children([p.network_rx, p.faint].map(|color| {
            line()
                .gap(unit(4.))
                .child(div().size(unit(5.)).rounded_full().bg(color))
                .child(bar(0.55, 4., p.faint))
        }));
    let body = div()
        .flex()
        .flex_col()
        .flex_1()
        .h_full()
        .p(unit(9.))
        .gap(unit(6.))
        .bg(terminal)
        .child(bar(0.36, 4., p.network_rx))
        .children([0.88, 0.64, 0.42].map(|width| bar(width, 4., p.faint)));
    let panes = div().flex().flex_1().min_h_0().overflow_hidden();
    div()
        .px(unit(18.))
        .py(unit(16.))
        .bg(p.card.blend(p.bg.opacity(0.68)))
        .border_b_1()
        .border_color(p.border)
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
                                .pl(unit(6.))
                                .gap(unit(3.))
                                .bg(p.sidebar)
                                .children(
                                    (0..3).map(|_| div().size(unit(4.)).rounded_full().bg(p.faint)),
                                ),
                        )
                        .children(
                            (0..if server { 2 } else { 4 })
                                .map(|i| bar(0.14, 10., if i == 0 { p.card } else { p.border })),
                        ),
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

    pub(super) fn mode_picker(&self, cx: &Context<Self>) -> Div {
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
        section(p,tr(zh,"工作模式","Workspace mode")).child(hint(p,tr(zh,"选择 FileTerm 的工作空间。切换后立即生效。","Choose the FileTerm workspace. Changes apply right away.")))
        .child(div().flex().gap(unit(16.)).children(cards.map(|(mode,title,detail)|{
            let server=mode=="server-management";
            let selected=self.server_mode()==server;
            div().id(mode).role(Role::RadioButton).aria_label(title).aria_selected(selected).focusable().tab_stop(true)
            .flex_1().min_w_0().overflow_hidden().rounded(unit(10.)).bg(p.card).border_1().cursor_pointer()
            .border_color(if selected {p.highlight} else {p.border})
            .when(!selected,|d|d.hover(move |s|s.border_color(p.border_default).bg(p.hover)))
            .child(preview(p,server,selected,self.terminal_colors.bg))
            .child(div().px(unit(16.)).pt(unit(14.)).pb(unit(16.)).flex().flex_col().gap(unit(6.))
                .child(line().justify_between().text_size(crate::ui::text(14.)).font_weight(FontWeight::SEMIBOLD).child(title)
                .child(Radio::new(("mode-radio",server as usize)).checked(selected).on_change(cx.listener(move |ws,_,w,cx|if ws.server_mode()!=server {ws.set_preference(json!({"workspaceMode":mode}),w,cx)}))))
                .child(div().text_size(crate::ui::text(12.)).line_height(crate::ui::text(18.6)).text_color(p.muted).child(detail)))
            .on_click(cx.listener(move |ws,_,w,cx|if ws.server_mode()!=server {ws.set_preference(json!({"workspaceMode":mode}),w,cx)}))
        })))
        .when(self.server_mode(),|d|d.child(self.pref_select("topologyServiceProbeIntervalSeconds",tr(zh,"拓扑服务探测间隔","Topology service probe interval"),
            tr(zh,"打开拓扑画板或修改探测项时立即检查，之后按此间隔检查所有服务。","Checks immediately when you open the topology board or change its targets, then checks all services at this interval."),
            [20,30,60,120,300].map(|n|(json!(n),format!("{n} {}",tr(zh,"秒","sec")))).to_vec(),cx)))
    }
}
