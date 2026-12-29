mod query;

use crate::ui::unit;
use crate::{Palette, Workspace, icon, tr};
use fileterm_lib::runtime::AppHandle;
use gpui_kit::{
    component::{
        Disableable, Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
        menu::{DropdownMenu, PopupMenuItem},
        scroll::ScrollableElement,
    },
    prelude::*,
    *,
};
use query::{Failure, List, Module, Row, query};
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
                "SSH 会话找不到 Docker。",
                "Docker is unavailable in this SSH session.",
            ),
            Self::Tmux => tr(
                zh,
                "SSH 会话找不到 tmux。",
                "tmux is unavailable in this SSH session.",
            ),
            Self::Permission => tr(
                zh,
                "当前用户无权访问 Docker。",
                "The current user cannot access Docker.",
            ),
            Self::Query => tr(zh, "主机工具查询失败", "Host tool query failed"),
        }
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
    loading: [bool; 4],
    selected: Option<usize>,
    limit: usize,
    sort: Sort,
}

impl Tools {
    fn refresh(&mut self, cx: &mut Context<Self>) {
        let module = self.module;
        let index = module as usize;
        if self.loading[index] {
            return;
        }
        self.selected = None;
        self.limit = 100;
        if cfg!(test) {
            self.lists[index].get_or_insert_with(List::default);
            return;
        }
        self.loading[index] = true;
        let request = self.runtime.spawn(query(
            self.app.clone(),
            self.id.clone(),
            self.revision.clone(),
            module,
        ));
        cx.spawn(async move |this, cx| {
            let result = request.await.unwrap_or(Err(Failure::Query));
            let _ = this.update(cx, |tools, cx| {
                tools.loading[index] = false;
                tools.lists[index] = Some(result.unwrap_or_else(|error| List {
                    error: Some(error),
                    ..List::default()
                }));
                if tools.module == module {
                    tools.selected = None;
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn modules(&self, entity: &Entity<Self>, p: Palette, zh: bool) -> Div {
        div()
            .flex()
            .flex_none()
            .p(unit(3.))
            .gap(unit(2.))
            .h(unit(32.))
            .rounded(unit(6.))
            .bg(p.input)
            .children(
                [
                    Module::Services,
                    Module::Containers,
                    Module::Processes,
                    Module::Tmux,
                ]
                .map(|module| {
                    let (name, label) = module.display(zh);
                    let selected = module == self.module;
                    let entity = entity.clone();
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
                        .child(icon(name, 14., p.text))
                        .child(div().truncate().child(label))
                        .on_click(move |_, w, cx| {
                            entity.update(cx, |tools, cx| {
                                if tools.module == module {
                                    return;
                                }
                                tools.module = module;
                                tools
                                    .filter
                                    .update(cx, |filter, cx| filter.set_value("", w, cx));
                                tools.limit = 100;
                                tools.selected = None;
                                if tools.lists[module as usize].is_none() {
                                    tools.refresh(cx);
                                }
                                cx.notify();
                            })
                        })
                        .test_support()
                }),
            )
    }

    fn detail(row: &Row, p: Palette, zh: bool) -> Div {
        let label = |key| match key {
            "load" => tr(zh, "加载", "Load"),
            "description" => tr(zh, "说明", "Description"),
            "windows" => tr(zh, "窗口", "Windows"),
            "clients" => tr(zh, "客户端", "Clients"),
            "parent" => tr(zh, "父进程", "Parent PID"),
            "elapsed" => tr(zh, "已运行", "Elapsed"),
            "state" => tr(zh, "状态", "State"),
            "ports" => tr(zh, "端口", "Ports"),
            "image" => tr(zh, "镜像", "Image"),
            "id" => "ID",
            "CPU" => "CPU",
            _ => "RAM",
        };
        div()
            .flex()
            .flex_col()
            .gap(unit(4.))
            .px(unit(10.))
            .py(unit(6.))
            .text_size(crate::ui::text(12.))
            .border_b_1()
            .border_color(p.border)
            .child(row.name.clone())
            .child(div().text_color(p.muted).child(row.summary.clone()))
            .children(
                row.fields
                    .iter()
                    .filter(|(_, v)| !v.is_empty())
                    .map(|(key, value)| {
                        div()
                            .flex()
                            .gap(unit(8.))
                            .child(
                                div()
                                    .w(unit(86.))
                                    .flex_none()
                                    .text_color(p.muted)
                                    .child(label(*key)),
                            )
                            .child(div().min_w_0().flex_1().child(value.clone()))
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
                d.child(
                    div()
                        .p(unit(12.))
                        .text_color(p.muted)
                        .child(if self.loading[index] {
                            tr(zh, "正在读取…", "Loading…")
                        } else {
                            tr(zh, "没有匹配的记录", "No matching records")
                        }),
                )
            })
            .children(
                rows.iter()
                    .take(self.limit)
                    .enumerate()
                    .map(|(i, (index, row))| {
                        let index = *index;
                        let selected = self.selected == Some(index);
                        let entity = entity.clone();
                        div()
                            .flex_none()
                            .when(i % 2 == 1, |d| d.bg(p.section))
                            .child(
                                line()
                                    .id(("host-tool-row", index))
                                    .role(Role::Button)
                                    .aria_expanded(selected)
                                    .aria_label(row.name.clone())
                                    .focusable()
                                    .tab_stop(true)
                                    .cursor_pointer()
                                    .text_size(crate::ui::text(11.))
                                    .when_else(
                                        selected,
                                        |d| d.bg(p.selected),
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
                                            .child(row.summary.clone()),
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
                                        entity.update(cx, |tools, cx| {
                                            tools.selected = (!selected).then_some(index);
                                            cx.notify();
                                        })
                                    })
                                    .test_support(),
                            )
                            .when(selected, |d| d.child(Self::detail(row, p, zh)))
                    }),
            )
            .when(rows.len() > self.limit, |d| {
                let entity = entity.clone();
                d.child(
                    Button::new("host-more")
                        .ghost()
                        .small()
                        .label(tr(zh, "显示更多", "Show more"))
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
                d.child(div().text_color(p.muted).child(e.message(zh)))
            })
            .when(list.is_some_and(|l| l.truncated), |d| {
                d.child(div().text_color(p.muted).child(tr(
                    zh,
                    "输出已截断，部分内容未显示",
                    "Output was truncated",
                )))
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
                        div()
                            .flex_1()
                            .min_h_0()
                            .child(content)
                            .overflow_y_scrollbar(),
                    ),
            )
    }
}

impl Workspace {
    pub(super) fn host_tools(&self, id: &str, w: &mut Window, cx: &mut Context<Self>) -> Div {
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
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .border_l_1()
                    .border_color(p.border_default),
            )
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(unit(8.))
                    .px(unit(16.))
                    .items_center()
                    .h(unit(height))
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(18.2))
                    .text_color(p.muted)
                    .font_weight(FontWeight::MEDIUM)
                    .border_b_1()
                    .border_color(p.border_default)
                    .child(icon("app-server", 16., p.faint))
                    .child(tr(zh, "主机工具", "Host tools")),
            )
            .child(self.host_tools_body(id, w, cx))
            .child(
                div()
                    .id("host-tools-handle")
                    .role(Role::Button)
                    .focusable()
                    .tab_stop(true)
                    .aria_label(tr(zh, "收起主机工具", "Close host tools"))
                    .absolute()
                    .left(unit(-13.))
                    .top(relative(0.5))
                    .mt(unit(if cfg!(target_os = "macos") {
                        -21.
                    } else {
                        -34.
                    }))
                    .w(unit(17.))
                    .h(unit(42.))
                    .rounded(unit(10.))
                    .border_1()
                    .border_color(p.border_default)
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_pointer()
                    .bg(p.input)
                    .hover(move |s| s.bg(p.hover))
                    .child(icon("app-chevron-right", 12., p.faint))
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.sessions.host_tools_open = false;
                        cx.notify();
                    }))
                    .test_support(),
            )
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
        let entity = w.use_keyed_state(
            format!("host-tools-{id}-{revision}"),
            cx,
            |w, cx: &mut Context<Tools>| {
                let filter =
                    cx.new(|cx| InputState::new(w, cx).placeholder(tr(zh, "搜索", "Search")));
                cx.subscribe(&filter, |tools, _, e: &InputEvent, cx| {
                    if matches!(e, InputEvent::Change) {
                        tools.limit = 100;
                        cx.notify();
                    }
                })
                .detach();
                let mut tools = Tools {
                    app: self.store.app.clone(),
                    runtime: self.store.runtime.handle().clone(),
                    id: id.into(),
                    revision: revision.into(),
                    module: Module::Services,
                    filter,
                    lists: Default::default(),
                    loading: [false; 4],
                    selected: None,
                    limit: 100,
                    sort: Sort::Cpu,
                };
                tools.refresh(cx);
                tools
            },
        );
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
                            Input::new(&tools.filter)
                                .small()
                                .text_size(crate::ui::text(12.)),
                        ),
                    )
                    .when(tools.module == Module::Containers, |d| {
                        d.child(
                            div()
                                .bg(p.input)
                                .px(unit(6.))
                                .rounded(unit(4.))
                                .text_size(crate::ui::text(12.))
                                .child("user"),
                        )
                    })
                    .child(
                        Button::new("host-refresh")
                            .ghost()
                            .small()
                            .accessibility_label(tr(zh, "刷新", "Refresh"))
                            .disabled(tools.loading[tools.module as usize])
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
                d.child(
                    Button::new("host-sort")
                        .small()
                        .w_full()
                        .label(tools.sort.label(zh))
                        .dropdown_menu(move |mut menu, _, _| {
                            for ordering in [Sort::Cpu, Sort::Memory, Sort::Pid, Sort::Name] {
                                let entity = sort.clone();
                                menu = menu.item(PopupMenuItem::new(ordering.label(zh)).on_click(
                                    move |_, _, cx| {
                                        entity.update(cx, |tools, cx| {
                                            tools.sort = ordering;
                                            tools.limit = 100;
                                            cx.notify();
                                        })
                                    },
                                ));
                            }
                            menu
                        }),
                )
            })
            .child(tools.contents(&entity, p, zh, cx))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn tools_require_shell_support_and_reset_after_reconnect(cx: &mut gpui_kit::TestAppContext) {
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
                ws.sessions.host_tools_open = true;
            });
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
            view.update(cx, |ws, cx| {
                ws.sessions.snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = "fixture-2".into();
                cx.notify();
            });
            w.render_frame(cx);
            assert_eq!(w.find(services).selected(), Some(true));
            w.click("host-tools-handle", cx);
            assert!(!view.read(cx).sessions.host_tools_open);
            assert!(w.try_find(services).is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
