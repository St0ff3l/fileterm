mod actions;
mod query;
#[cfg(test)]
mod regression;
mod state;

use crate::ui::{PanelButton as _, unit};
use crate::{Palette, Workspace, icon, tr};
use fileterm_lib::runtime::AppHandle;
use gpui_kit::{
    component::{
        Disableable, Sizable, WindowExt,
        button::{Button, ButtonVariants},
        input::{InputEvent, InputState},
    },
    prelude::*,
    *,
};
use query::{Access, DetailAction, DetailOutput, Failure, List, Module, Row};
use tokio::runtime::Handle;

impl Module {
    fn display(self, zh: bool) -> (&'static str, &'static str) {
        match self {
            Self::Services => ("manager-app-server", tr(zh, "服务", "Services")),
            Self::Containers => ("manager-app-package", tr(zh, "容器", "Containers")),
            Self::Processes => ("manager-app-activity", tr(zh, "进程", "Processes")),
            Self::Tmux => ("manager-app-terminal", "tmux"),
        }
    }
}

#[derive(Clone, Copy)]
enum Sort {
    Cpu,
    Memory,
    Pid,
    Name,
}

impl Sort {
    fn label(self, zh: bool) -> &'static str {
        match self {
            Self::Cpu => "CPU %",
            Self::Memory => "RAM %",
            Self::Pid => "PID",
            Self::Name => tr(zh, "命令", "Command"),
        }
    }
}

impl Failure {
    fn message(self, zh: bool) -> &'static str {
        match self {
            Self::Timeout => tr(zh, "查询超时，请重试", "The query timed out. Try again."),
            Self::Docker => tr(
                zh,
                "SSH 会话找不到 Docker。群晖 NAS 请在套件中心检查 Container Manager 或 Docker 是否已安装。",
                "Docker was not found in the SSH session. On Synology NAS, check for Container Manager or Docker in Package Center.",
            ),
            Self::Tmux => tr(
                zh,
                "SSH 会话找不到 tmux。请确认远端已安装 tmux，且 SSH 会话的 PATH 包含其安装目录。",
                "tmux was not found in the SSH session. Check that tmux is installed on the remote host and available on the SSH PATH.",
            ),
            Self::Permission => tr(
                zh,
                "当前用户无权访问 Docker。点击 user 切换到拥有 Docker 权限的用户后重试。",
                "The current user cannot access Docker. Click user to switch to an account with Docker access.",
            ),
            Self::RootDenied => tr(
                zh,
                "当前提权用户仍无权访问 Docker。请检查该用户的 Docker 权限。",
                "The elevated account cannot access Docker. Check its Docker permissions.",
            ),
            Self::Truncated => tr(zh, "输出已截断，部分内容未显示", "Output was truncated"),
            Self::Query => tr(zh, "主机工具查询失败", "Host tool query failed"),
        }
    }
}

#[derive(PartialEq, Eq, Debug)]
enum Load {
    Idle,
    Poll,
    Manual,
    Queued,
}

impl Load {
    fn visible(&self) -> bool {
        matches!(self, Self::Manual | Self::Queued)
    }
}

struct Tools {
    app: AppHandle,
    runtime: Handle,
    id: String,
    revision: String,
    module: Module,
    filter: Entity<InputState>,
    lists: [Option<List>; 4],
    owner: WeakEntity<Workspace>,
    cache: Entity<state::Cache>,
    access: Access,
    elevated_sample: Option<std::time::Instant>,
    detail: state::Detail,
    scroll: ScrollHandle,
    sequence: u64,
    request: u64,
    load: Load,
    selected: Option<String>,
    limit: usize,
    sort: Sort,
}

impl Tools {
    fn new(
        ws: &Workspace,
        owner: WeakEntity<Workspace>,
        cache: Entity<state::Cache>,
        id: &str,
        revision: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let zh = ws.zh;

        let filter = cx.new(|cx| InputState::new(w, cx).placeholder(tr(zh, "搜索", "Search")));
        cx.subscribe(&filter, |tools, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                tools.limit = 100;
                tools.discard_hidden_detail(cx);
                tools.scroll.set_offset(Default::default());
                cx.notify();
            }
        })
        .detach();
        let tools = Tools {
            app: ws.store.app.clone(),
            runtime: ws.store.runtime.handle().clone(),
            id: id.into(),
            revision: revision.into(),
            module: cache.read(cx).module.unwrap_or(Module::Services),
            filter,
            lists: Default::default(),
            load: Load::Idle,
            owner,
            cache,
            access: Default::default(),
            elevated_sample: None,
            detail: Default::default(),
            scroll: ScrollHandle::new(),
            sequence: 0,
            request: 0,
            selected: None,
            limit: 100,
            sort: Sort::Cpu,
        };
        let weak = cx.weak_entity();
        cx.defer(move |cx| {
            let _ = weak.update(cx, |tools, cx| {
                #[cfg(test)]
                if tools.revision == "native-service-preview" {
                    tools.lists[Module::Services as usize] = Some(regression::preview_services());
                    cx.notify();
                    return;
                }
                if tools.request == 0 {
                    tools.restore(cx)
                }
            });
        });
        tools
    }
    fn modules(&self, entity: &Entity<Self>, p: Palette, zh: bool) -> Div {
        div()
            .flex()
            .flex_none()
            .p(unit(3.))
            .gap(unit(2.))
            .h(unit(36.))
            .border_1()
            .border_color(p.border)
            .rounded(unit(4.))
            .bg(p.input)
            .children(state::MODULES.map(|module| {
                let (name, label) = module.display(zh);
                let selected = module == self.module;
                let entity = entity.clone();
                let key = entity.clone();
                div()
                    .id(("host-module", module as usize))
                    .role(Role::Button)
                    .aria_selected(selected)
                    .aria_label(label)
                    .focusable()
                    .tab_stop(true)
                    .cursor_pointer()
                    .rounded(unit(4.))
                    .min_w_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .flex_1()
                    .gap(unit(4.))
                    .px(unit(2.))
                    .when_else(
                        selected,
                        |d| d.bg(p.section),
                        |d| d.hover(|s| s.bg(p.hover)),
                    )
                    .text_size(crate::ui::text(12.))
                    .text_color(if selected { p.text } else { p.muted })
                    .child(icon(name, 14., if selected { p.text } else { p.muted }))
                    .child(div().truncate().child(label))
                    .on_click(move |_, w, cx| {
                        entity.update(cx, |tools, cx| tools.change(module, w, cx))
                    })
                    .on_key_down(move |e: &KeyDownEvent, w, cx| {
                        if e.keystroke.modifiers != Modifiers::default() {
                            return;
                        }
                        let current = key.read(cx).module as usize;
                        let next = match e.keystroke.key.as_str() {
                            "enter" | "space" => module,
                            "left" | "up" => state::MODULES[(current + 3) % 4],
                            "right" | "down" => state::MODULES[(current + 1) % 4],
                            _ => return,
                        };
                        key.update(cx, |tools, cx| tools.change(next, w, cx));
                        w.prevent_default();
                        cx.stop_propagation();
                    })
                    .test_support()
            }))
    }

    fn detail(&self, row: &Row, p: Palette, zh: bool) -> Div {
        let label = |key| match key {
            "load" => tr(zh, "加载状态", "Load"),
            "description" => tr(zh, "说明", "Description"),
            "windows" => tr(zh, "窗口数", "Windows"),
            "clients" => tr(zh, "已连接客户端", "Attached clients"),
            "parent" => tr(zh, "父进程 PID", "Parent PID"),
            "elapsed" => tr(zh, "运行时长", "Elapsed"),
            "state" => tr(zh, "状态", "State"),
            "ports" => tr(zh, "端口", "Ports"),
            "image" => tr(zh, "镜像", "Image"),
            "id" => tr(zh, "容器 ID", "Container ID"),
            "CPU" => "CPU",
            "net" => tr(zh, "网络 I/O", "Network I/O"),
            "disk" => tr(zh, "磁盘 I/O", "Block I/O"),
            "pids" => tr(zh, "进程和线程数", "Processes and threads"),
            "summary" => tr(zh, "概况", "Summary"),
            "command" => tr(zh, "命令", "Command"),
            _ => tr(zh, "内存", "Memory"),
        };
        let sample = self.lists[self.module as usize]
            .as_ref()
            .and_then(|l| l.samples.get(&row.id));
        div()
            .flex()
            .flex_col()
            .line_height(crate::ui::text(18.))
            .gap(unit(4.))
            .px(unit(10.))
            .pt(unit(10.))
            .pb(unit(10.))
            .text_size(crate::ui::text(12.))
            .border_b_1()
            .border_color(p.border)
            .children(
                (self.module != Module::Services)
                    .then_some(("summary", row.summary.as_str()))
                    .into_iter()
                    .chain(
                        row.fields
                            .iter()
                            .chain(sample.into_iter().flatten())
                            .map(|(key, value)| (*key, value.as_str())),
                    )
                    .filter(|(_, v)| !v.is_empty())
                    .map(|(key, value)| {
                        div()
                            .flex()
                            .gap(unit(8.))
                            .child(
                                div()
                                    .flex_1()
                                    .min_w(unit(70.))
                                    .text_color(p.muted)
                                    .child(label(key)),
                            )
                            .child(
                                div()
                                    .min_w_0()
                                    .flex_1()
                                    .flex_grow(2.)
                                    .child(value.to_owned()),
                            )
                    }),
            )
    }

    fn contents(&self, entity: &Entity<Self>, p: Palette, zh: bool, cx: &App) -> Div {
        let index = self.module as usize;
        let filter = self.filter.read(cx).value().trim().to_lowercase();
        let list = self.lists[index].as_ref();
        let mut rows: Vec<_> = list
            .into_iter()
            .flat_map(|l| l.rows.iter().enumerate())
            .filter(|(_, row)| row.matches(&filter))
            .collect();
        if self.module == Module::Processes {
            rows.sort_by(|(_, a), (_, b)| match self.sort {
                Sort::Cpu => b.cpu.total_cmp(&a.cpu),
                Sort::Memory => b.memory.total_cmp(&a.memory),
                Sort::Pid => a.id.len().cmp(&b.id.len()).then(a.id.cmp(&b.id)),
                Sort::Name => a.name.cmp(&b.name),
            });
        }
        let error = list.and_then(|l| l.error);
        let line = || {
            div()
                .flex()
                .flex_none()
                .items_center()
                .px(unit(10.))
                .h(unit(24.))
                .gap(unit(8.))
                .border_b_1()
                .border_color(p.border)
        };
        let content = div()
            .flex()
            .flex_col()
            .w_full()
            .when(rows.is_empty() && error.is_none(), |d| {
                d.child(div().p(unit(12.)).text_center().text_color(p.muted).child(
                    if self.load.visible() {
                        tr(zh, "正在读取…", "Loading…")
                    } else {
                        tr(zh, "没有匹配的记录", "No matching records")
                    },
                ))
            })
            .children(
                rows.iter()
                    .take(self.limit)
                    .enumerate()
                    .map(|(i, (index, row))| {
                        let index = *index;
                        let selected = self.selected.as_deref() == Some(row.id.as_str());
                        let id = row.id.clone();
                        let keyboard = id.clone();
                        let handle = entity.clone();
                        let key = entity.clone();
                        let entity = entity.clone();
                        div()
                            .flex_none()
                            .flex()
                            .flex_col()
                            .when(i % 2 == 1, |d| d.bg(p.section))
                            .child(
                                line()
                                    .id(("host-tool-row", index))
                                    .role(Role::Button)
                                    .aria_expanded(selected)
                                    .focus_visible(move |s| s.border_2().border_color(p.outline))
                                    .aria_label(row.name.clone())
                                    .focusable()
                                    .tab_stop(true)
                                    .cursor_pointer()
                                    .text_size(crate::ui::text(11.))
                                    .when_else(
                                        selected,
                                        |d| d.bg(p.active),
                                        |d| d.hover(|s| s.bg(p.hover)),
                                    )
                                    .child(
                                        div()
                                            .min_w_0()
                                            .flex_1()
                                            .truncate()
                                            .font_family(if cfg!(target_os = "windows") {
                                                "Consolas"
                                            } else {
                                                "JetBrains Mono"
                                            })
                                            .child(row.name.clone()),
                                    )
                                    .child(
                                        div()
                                            .w(relative(0.39))
                                            .truncate()
                                            .text_color(p.muted)
                                            .child(list.expect("row from list").summary(row)),
                                    )
                                    .child(icon(
                                        if selected {
                                            "app-chevron-down"
                                        } else {
                                            "app-chevron-right"
                                        },
                                        12.,
                                        p.muted,
                                    ))
                                    .on_click(move |_, _, cx| {
                                        entity.update(cx, |t, cx| t.toggle_row(&id, cx))
                                    })
                                    .on_key_down(move |e: &KeyDownEvent, w, cx| {
                                        if matches!(e.keystroke.key.as_str(), "enter" | "space")
                                            || (selected && e.keystroke.key == "escape")
                                        {
                                            key.update(cx, |t, cx| t.toggle_row(&keyboard, cx));
                                            w.prevent_default();
                                            cx.stop_propagation();
                                        }
                                    })
                                    .test_support(),
                            )
                            .when(selected, |d| {
                                d.child(
                                    self.detail(row, p, zh)
                                        .child(self.detail_actions(&handle, row, p, zh)),
                                )
                            })
                    }),
            )
            .when(rows.len() > self.limit, |d| {
                let entity = entity.clone();
                d.child(
                    p.action_button("host-more")
                        .ghost()
                        .small()
                        .compact_label(tr(zh, "显示更多", "Show more"))
                        .on_click(move |_, _, cx| {
                            entity.update(cx, |tools, cx| {
                                tools.limit += 100;
                                cx.notify();
                            })
                        }),
                )
            });
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap(unit(8.))
            .text_size(crate::ui::text(12.))
            .when_some(error, |d, e| {
                d.child(
                    div()
                        .id("host-list-error")
                        .test_support()
                        .role(Role::Alert)
                        .text_color(p.muted)
                        .child(e.message(zh)),
                )
            })
            .when_some(list.and_then(|l| l.stats_error), |d, e| {
                d.child(
                    div()
                        .id("host-stats-error")
                        .test_support()
                        .role(Role::Status)
                        .text_color(p.muted)
                        .child(e.message(zh)),
                )
            })
            .when(list.is_some_and(|l| l.truncated), |d| {
                d.child(
                    div()
                        .id("host-truncated")
                        .role(Role::Status)
                        .text_color(p.muted)
                        .child(Failure::Truncated.message(zh)),
                )
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .rounded(unit(4.))
                    .border_1()
                    .border_color(p.border)
                    .overflow_hidden()
                    .bg(p.panel)
                    .when(self.module == Module::Services && !rows.is_empty(), |d| {
                        d.child(
                            line()
                                .bg(p.bg)
                                .text_color(p.muted)
                                .text_size(crate::ui::text(10.))
                                .child(div().flex_1().child(tr(zh, "服务名称", "Service")))
                                .child(div().w(relative(0.39)).child(tr(zh, "状态", "Status")))
                                .child(div().w(unit(12.))),
                        )
                    })
                    .child(
                        div().flex_1().min_h_0().child(crate::scroll::vertical(
                            div()
                                .id("host-tools-rows")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.scroll)
                                .child(content),
                            &self.scroll,
                            p,
                        )),
                    ),
            )
    }
}

impl Workspace {
    pub(crate) fn host_tools(&self, id: &str, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let height = if self.store.preferences["compactTabBar"] == true {
            36.
        } else {
            48.
        };
        div()
            .relative()
            .size_full()
            .bg(p.sidebar)
            .flex()
            .flex_col()
            .when(cfg!(target_os = "macos"), |d| {
                d.border_1()
                    .border_color(p.border_default)
                    .rounded(unit(14.))
                    .overflow_hidden()
            })
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(unit(8.))
                    .px(unit(16.))
                    .items_center()
                    .h(unit(if cfg!(target_os = "macos") {
                        height - 1.
                    } else {
                        height
                    }))
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(18.2))
                    .text_color(p.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .border_b_1()
                    .border_color(p.border_default)
                    .child(icon("app-server", 16., p.faint))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .truncate()
                            .window_control_area(WindowControlArea::Drag)
                            .child(tr(zh, "主机工具", "Host tools")),
                    )
                    .when(cfg!(target_os = "macos"), |d| {
                        d.child(
                            p.close_button("host-tools-close", true)
                                .accessibility_label(tr(zh, "收起主机工具", "Close host tools"))
                                .on_click(cx.listener(|ws, _, w, cx| ws.toggle_host_tools(w, cx))),
                        )
                    }),
            )
            .child(self.host_tools_body(id, w, cx))
    }

    fn host_tools_body(&self, id: &str, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let root = div()
            .flex_1()
            .flex()
            .flex_col()
            .min_h_0()
            .text_color(p.text);
        // The outer panel keeps its module even while the SSH target is unavailable.
        let cache = w.use_keyed_state("host-tool-cache", cx, |_, _| state::Cache::default());
        let session = &self.sessions.snapshot["sessions"][id];
        let tab = self
            .sessions
            .tabs
            .iter()
            .find(|tab| tab["id"] == id && tab["sessionType"] == "ssh");
        let Some((tab, revision)) =
            tab.zip(session["aiSessionRevision"].as_str())
                .filter(|(_, revision)| {
                    self.can_navigate()
                        && !revision.is_empty()
                        && self.sessions.active.as_deref() == Some(id)
                        && session["connected"] == true
                        && session["deviceMode"] != "network-device"
                        && session["capabilities"]["shellIntegration"] == true
                })
        else {
            return root.items_center().justify_center().child(
                div()
                    .text_size(crate::ui::text(16.))
                    .text_color(p.faint)
                    .child(tr(
                        zh,
                        "请选择已连接的 SSH 终端",
                        "Select a connected SSH terminal",
                    )),
            );
        };
        // The result lifetime is tied to this exact session revision. A closed
        // panel or a reconnected tab never reuses a previous session's data.
        let owner = cx.weak_entity();
        let entity = w.use_keyed_state(format!("host-tools-{id}-{revision}"), cx, |w, cx| {
            Tools::new(self, owner, cache, id, revision, w, cx)
        });
        let tools = entity.read(cx);
        let refresh = entity.clone();
        let sort = entity.clone();
        root.pt(unit(10.))
            .pb(unit(12.))
            .px(unit(12.))
            .gap(unit(8.))
            .child(
                div()
                    .text_color(p.muted)
                    .text_size(crate::ui::text(12.))
                    .line_height(crate::ui::text(17.))
                    .truncate()
                    .child(tab["title"].as_str().unwrap_or("SSH").to_owned()),
            )
            .child(tools.modules(&entity, p, zh))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(unit(8.))
                    .child(
                        div().flex_1().min_w_0().child(
                            Styled::h(crate::ui::form_input(&tools.filter, p, w, cx), unit(28.))
                                .text_size(crate::ui::text(crate::ui::small_control_font_size(
                                    p, w,
                                ))),
                        ),
                    )
                    .when(tools.module == Module::Containers, |d| {
                        d.child(tools.access_button(&entity, p, zh))
                    })
                    .child(
                        p.icon_button("host-refresh")
                            .ghost()
                            .small()
                            .w(unit(40.))
                            .h(unit(28.))
                            .map(crate::ui::button_tip(tr(zh, "刷新", "Refresh")))
                            .accessibility_label(tr(zh, "刷新", "Refresh"))
                            .loading(tools.load.visible())
                            .disabled(tools.load.visible())
                            .child(icon("app-refresh", 14., p.muted))
                            .on_click(move |_, _, cx| {
                                refresh.update(cx, |tools, cx| {
                                    tools.refresh(cx);
                                    cx.notify();
                                })
                            }),
                    ),
            )
            .when(tools.module == Module::Processes, |d| {
                let orders = [Sort::Cpu, Sort::Memory, Sort::Pid, Sort::Name];
                let selector = crate::ui::select::select(
                    "host-sort",
                    serde_json::json!(tools.sort as usize),
                    orders
                        .iter()
                        .enumerate()
                        .map(|(i, order)| (serde_json::json!(i), order.label(zh).to_owned()))
                        .collect(),
                    p,
                    cx,
                    move |_, value, _, cx| {
                        if let Some(ordering) = value.as_u64().and_then(|i| orders.get(i as usize))
                        {
                            sort.update(cx, |tools, cx| {
                                tools.sort = *ordering;
                                tools.scroll.set_offset(Default::default());
                                tools.limit = 100;
                                cx.notify();
                            })
                        }
                    },
                )
                .toolbar(false);
                d.child(div().flex().flex_none().child(selector))
            })
            .child(tools.contents(&entity, p, zh, cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn tools_require_shell_support_and_keep_module_after_reconnect(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let mut snapshot: serde_json::Value =
                    serde_json::from_str(include_str!("../fixture.json")).unwrap();
                let session = &mut snapshot["sessions"]["terminal-demo"];
                session["aiSessionRevision"] = "fixture-1".into();
                session["connected"] = true.into();
                session["capabilities"] = serde_json::json!({"shellIntegration":false});
                ws.sessions.apply(snapshot, cx);
                ws.sessions.active = Some("terminal-demo".into());
                ws.toggle_host_tools(w, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|w,cx|{
            w.render_frame(cx);
            let services = ("host-module", 0usize);
            let processes = ("host-module", 2usize);
            assert!(w.try_find(services).is_none());
            view.update(cx, |ws, cx| {
                ws.sessions.snapshot["sessions"]["terminal-demo"]["capabilities"]["shellIntegration"] = true.into();
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.find(services).selected(), Some(true));
            w.click(processes, cx);
            assert_eq!(w.find(processes).selected(), Some(true));
            w.press("right",cx);
            assert_eq!(w.find(("host-module",3usize)).selected(),Some(true));
            w.press("right",cx);
            assert_eq!(w.find(services).selected(),Some(true));
            w.press("left",cx);
            assert_eq!(w.find(("host-module",3usize)).selected(),Some(true));
            view.update(cx, |ws, cx| {
                ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = "fixture-2".into();
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.find(("host-module",3usize)).selected(),Some(true));
            w.click("host-tools-handle", cx);
            assert!(!view.read(cx).sessions.host_tools_open);
            #[cfg(target_os="macos")]
            {
                view.update(cx,|ws,cx|ws.toggle_host_tools(w,cx));
                w.render_frame(cx);
                w.click("host-tools-close",cx);
            }
            assert!(!view.read(cx).sessions.host_tools_open);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
