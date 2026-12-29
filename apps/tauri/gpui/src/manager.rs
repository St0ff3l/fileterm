mod actions;
mod exchange;
mod rows;
#[cfg(test)]
mod tests;
mod tree;

use std::collections::HashSet;

use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::{
    BoxShadow, Context, Div, Entity, Focusable, FontWeight, MouseButton, Pixels, ScrollHandle,
    Size, TestSupportExt, Window,
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        input::{Input, InputEvent, InputState},
        menu::{DropdownMenu, PopupMenuItem},
        scroll::ScrollableElement,
    },
    container_query, div,
    prelude::*,
    px, rgba,
};
use serde_json::Value;

use crate::{Page, Workspace, icon, tr};

pub(crate) use tree::ordered_profiles;
use tree::{Sort, Tree};

pub(crate) struct Manager {
    active: String,
    expanded: HashSet<String>,
    search: Entity<InputState>,
    sort: Sort,
    scroll: ScrollHandle,
    drawer: bool,
    folder_input: Entity<InputState>,
    editing: Option<String>,
    exchanging: bool,
}

impl Manager {
    fn sort_key(page: Page) -> String {
        if page == Page::Commands {
            "fileterm.command-manager.sort"
        } else {
            "fileterm.connection-manager.sort"
        }
        .into()
    }

    pub(crate) fn new(window: &mut Window, cx: &mut Context<Workspace>, zh: bool) -> Self {
        Self::build(window, cx, zh, Page::Connections)
    }

    pub(crate) fn for_commands(window: &mut Window, cx: &mut Context<Workspace>, zh: bool) -> Self {
        Self::build(window, cx, zh, Page::Commands)
    }

    fn search_placeholder(page: Page, zh: bool) -> &'static str {
        if page == Page::Commands {
            tr(zh, "筛选命令...", "Filter commands...")
        } else {
            tr(zh, "筛选连接...", "Filter connections...")
        }
    }

    pub(crate) fn set_locale(
        &self,
        page: Page,
        window: &mut Window,
        cx: &mut Context<Workspace>,
        zh: bool,
    ) {
        self.search.update(cx, |input, cx| {
            input.set_placeholder(Self::search_placeholder(page, zh), window, cx);
        });
        self.folder_input.update(cx, |input, cx| {
            input.set_placeholder(tr(zh, "文件夹名称", "Folder Name"), window, cx);
        });
    }

    fn build(window: &mut Window, cx: &mut Context<Workspace>, zh: bool, page: Page) -> Self {
        let search = cx
            .new(|cx| InputState::new(window, cx).placeholder(Self::search_placeholder(page, zh)));
        cx.subscribe(&search, move |view, _, event: &InputEvent, cx| {
            if let InputEvent::Change = event {
                view.manager_mut(page).scroll.set_offset(Default::default());
            }
            if matches!(
                event,
                InputEvent::Change | InputEvent::Focus | InputEvent::Blur
            ) {
                cx.notify();
            }
        })
        .detach();

        let folder_input = cx
            .new(|cx| InputState::new(window, cx).placeholder(tr(zh, "文件夹名称", "Folder Name")));
        cx.subscribe_in(
            &folder_input,
            window,
            move |view, input, event: &InputEvent, _, cx| {
                if !matches!(event, InputEvent::PressEnter { .. } | InputEvent::Blur) {
                    return;
                }
                let Some(id) = view.manager_mut(page).editing.take() else {
                    return;
                };
                let value = input.read(cx).value();
                let name = value.trim();
                let unchanged = view
                    .library(page)
                    .1
                    .iter()
                    .any(|f| f["id"] == id && f["name"] == name);
                if !name.is_empty() && !unchanged {
                    let result = if page == Page::Commands {
                        view.commands.save_folder(&view.store, &id, name)
                    } else {
                        view.store
                            .save_folder((!id.is_empty()).then_some(id.as_str()), name)
                    };
                    if let Err(err) = result {
                        view.manager_mut(page).editing = Some(id);
                        view.show_error(err, cx);
                    }
                }
                cx.notify();
            },
        )
        .detach();

        Self {
            active: String::new(),
            expanded: HashSet::new(),
            sort: Sort::default(),
            scroll: ScrollHandle::new(),
            search,
            folder_input,
            editing: None,
            drawer: false,
            exchanging: false,
        }
    }

    pub(crate) fn folder_name(&self, folders: &[Value], zh: bool) -> String {
        self.active_folder(folders)
            .unwrap_or(tr(zh, "全部连接", "All Connections"))
            .to_owned()
    }

    pub(crate) fn active_folder<'a>(&self, folders: &'a [Value]) -> Option<&'a str> {
        folders
            .iter()
            .find(|f| f["id"] == self.active)
            .and_then(|f| f["name"].as_str())
    }

    fn enter_folder(&mut self, id: String) {
        self.active = id;
        self.scroll.set_offset(Default::default());
    }
}

fn columns() -> Div {
    div()
        .flex()
        .items_center()
        .w_full()
        .min_w_0()
        .flex_shrink_0()
        // DirectWrite lays out the entire line box higher than the web grid on Windows.
        // Keep the icons, actions and labels together in the same alignment context.
        .when(cfg!(target_os = "windows"), |row| row.pt(px(3.)))
        .gap(px(10.))
        .pl(px(14.))
        // Both header and body reserve the renderer's 8px scrollbar gutter.
        .pr(px(22.))
}

fn column(weight: f32) -> Div {
    div()
        .flex_grow(weight)
        .flex_basis(px(0.))
        .min_w_0()
        .truncate()
}

fn fixed(width: f32) -> Div {
    div().w(px(width)).flex_shrink_0().truncate()
}

impl Workspace {
    pub(crate) fn load_manager(&mut self, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        let commands = self.page == Page::Commands;
        if commands && let Err(err) = self.commands.load(&self.store) {
            self.show_error(err, cx);
        }
        match app_get_ui_state_item(self.store.app.clone(), Manager::sort_key(self.page)) {
            Ok(value) => {
                self.manager_mut(self.page).sort =
                    Sort::parse(value.as_deref().unwrap_or_default(), commands)
            }
            Err(error) => self.show_error(error.to_string(), cx),
        }
    }

    fn manager_state(&self) -> &Manager {
        if self.page == Page::Commands {
            &self.commands.controls
        } else {
            &self.manager
        }
    }

    fn manager_mut(&mut self, page: Page) -> &mut Manager {
        if page == Page::Commands {
            &mut self.commands.controls
        } else {
            &mut self.manager
        }
    }

    fn library(&self, page: Page) -> (&[Value], &[Value]) {
        if page == Page::Commands {
            (&self.commands.templates, &self.commands.folders)
        } else {
            (&self.store.profiles, &self.store.folders)
        }
    }

    pub(crate) fn manager(
        &mut self,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        if self
            .manager_state()
            .active_folder(self.library(self.page).1)
            .is_none()
        {
            self.manager_mut(self.page).active.clear();
        }
        container_query(cx.processor(|view, size: Size<Pixels>, window, cx| {
            view.manager_content(f32::from(size.width), window, cx)
        }))
    }

    fn manager_content(&self, width: f32, window: &Window, cx: &Context<Self>) -> Div {
        let viewport_width = f32::from(window.viewport_size().width);
        let zh = self.zh;
        let p = self.palette;
        let commands = self.page == Page::Commands;
        let narrow = width < 740.;
        let inset = if narrow { 12. } else { 24. };
        let sidebar_width = if narrow {
            (width * 0.25).max(148.)
        } else {
            224.
        };
        let table_width = width - 2. * inset - sidebar_width - 2.;
        let (items, groups) = self.library(self.page);
        let tree = Tree::new(items, groups);
        let folders = tree.folders();
        let controls = self.manager_state();
        let query = controls.search.read(cx).value();
        let searching = !query.trim().is_empty();
        let entries = tree.visible(
            &controls.active,
            &controls.expanded,
            &query,
            controls.sort,
            self.store.preferences["maskConnectionAddresses"] == true,
        );
        let creating = controls.editing.as_deref() == Some("");
        let mut rows = div()
            .id("connection-rows")
            .flex_1()
            .min_h_0()
            .pb(px(144.))
            .overflow_y_scroll()
            .track_scroll(&controls.scroll)
            .when(creating, |body| body.child(self.folder_editor(0, cx)));
        if entries.is_empty() && !creating {
            let label = match (commands, searching) {
                (true, true) => tr(zh, "没有匹配的命令", "No matching commands"),
                (true, false) => tr(
                    zh,
                    "当前分类下还没有命令",
                    "No commands in this category yet.",
                ),
                (false, true) => tr(zh, "没有匹配的连接", "No matching connections"),
                (false, false) => tr(zh, "暂无连接", "No connections yet"),
            };
            rows = rows.child(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(px(96.))
                    .text_size(px(12.))
                    .text_color(p.faint)
                    .child(label),
            );
        }
        for (node, depth) in entries {
            if controls.editing.as_deref() == Some(node.id) {
                rows = rows.child(self.folder_editor(depth, cx));
            } else {
                rows = rows.child(self.connection_row(node, depth, cx));
            }
            if node.folder()
                && !searching
                && controls.expanded.contains(node.id)
                && tree.children(node.id).is_empty()
            {
                rows = rows.child(
                    columns()
                        .h(px(36.))
                        .pl(px((depth + 2) as f32 * 18.))
                        .border_color(p.border)
                        .text_size(px(13.))
                        .text_color(p.faint)
                        .child(tr(zh, "空文件夹", "Empty Folder")),
                );
            }
        }

        let side = div()
            .flex_shrink_0()
            .w(px(sidebar_width))
            .h_full()
            .py(px(12.))
            .px(px(8.))
            .bg(p.sidebar)
            .rounded_tl(px(9.))
            .rounded_bl(px(9.))
            .border_r_1()
            .border_color(p.border)
            .child(self.folder_link(None, 0, items.len(), cx))
            .children(
                folders
                    .into_iter()
                    .map(|(node, depth, count)| self.folder_link(Some(node), depth, count, cx)),
            )
            .overflow_y_scrollbar();
        let data = div()
            .flex()
            .flex_col()
            .size_full()
            .min_w(px(if commands { 410. } else { 610. }))
            .child(self.connection_header(cx).id("manager-head").test_support())
            .child(rows.vertical_scrollbar(&controls.scroll));
        let table = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(div().size_full().child(data).overflow_x_scrollbar())
            .child(self.manager_drawer(table_width, viewport_width, cx));
        let field = &controls.search;
        let focused = field.focus_handle(cx).is_focused(window);
        let search = div()
            .id("manager-search")
            .w(px((width * 0.4).min(280.)))
            .h(px(36.))
            .flex()
            .items_center()
            .min_w_0()
            .px(px(10.))
            .gap(px(8.))
            .rounded(px(6.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .when(focused, |d| {
                d.border_color(p.border_default).shadow(vec![
                    BoxShadow::new(px(0.), px(2.), p.focus_ring)
                        .blur_radius(px(6.))
                        .spread_radius(px(1.)),
                ])
            })
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|ws, _, w, cx| {
                    ws.manager_state()
                        .search
                        .update(cx, |input, cx| input.focus(w, cx));
                }),
            )
            .child(icon("manager-app-search", 14., p.faint))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!focused && query.is_empty(), |d| d.opacity(0.76))
                    .child(
                        Input::new(field)
                            .aria_label(Manager::search_placeholder(self.page, zh))
                            .appearance(false)
                            .cleanable(true)
                            .px_0()
                            .text_size(px(13.)),
                    ),
            )
            .test_support();
        let title = div()
            .flex()
            .flex_shrink_0()
            .items_center()
            .pt(px(8.))
            .pb(px(16.))
            .pr(px(if narrow { 0. } else { 12. }))
            .gap(px(12.))
            .child(icon(
                if commands {
                    "material-terminal"
                } else {
                    "material-settings_ethernet"
                },
                26.,
                p.highlight,
            ))
            .child(
                div()
                    .flex_1()
                    .truncate()
                    .text_size(px(if narrow { 20. } else { 24. }))
                    .font_weight(FontWeight::NORMAL)
                    .line_height(px(30.))
                    .child(if commands {
                        tr(zh, "命令管理器", "Command Manager")
                    } else {
                        tr(zh, "连接管理器", "Connection Manager")
                    }),
            )
            .child(search);
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .px(px(inset))
            .pt(px(18.))
            .pb(px(12.))
            .text_color(p.text)
            .child(title)
            .child(
                div()
                    .id("manager-card")
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .min_w_0()
                    .rounded(px(10.))
                    .border_1()
                    .border_color(p.border)
                    .bg(p.card)
                    .shadow(vec![
                        BoxShadow::new(px(0.), px(1.), rgba(0x0f172a0f).into()).blur_radius(px(2.)),
                    ])
                    .overflow_hidden()
                    .child(side)
                    .child(table)
                    .test_support(),
            )
    }

    fn connection_header(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let sort = self.manager_state().sort;
        let commands = self.page == Page::Commands;
        let labels = [
            ("name", tr(zh, "名称", "Name")),
            if commands {
                ("command", tr(zh, "命令内容", "Command"))
            } else {
                ("host", tr(zh, "主机", "Host"))
            },
            ("type", tr(zh, "类型", "Type")),
        ];
        let arrow = |desc: bool| if desc { "↓" } else { "↑" };
        let heading = |(key, label): (&str, &str)| {
            if sort.column == key {
                format!("{label} {}", arrow(sort.descending))
            } else {
                label.to_owned()
            }
        };
        let view = cx.weak_entity();
        let menu = Button::new("connection-sort")
            .ghost()
            .xsmall()
            .compact()
            .accessibility_label(tr(zh, "排序", "Sort"))
            .px(px(1.))
            .gap(px(6.))
            .text_size(px(11.))
            .font_weight(FontWeight::NORMAL)
            .text_color(self.palette.faint)
            .label(heading(labels[0]))
            .child(icon("manager-app-chevron-down", 10., self.palette.muted))
            .dropdown_menu(move |menu, _, _| {
                let item = |label: String, choice: Sort| {
                    let view = view.clone();
                    PopupMenuItem::new(label)
                        .checked(choice == sort)
                        .on_click(move |_, _, cx| {
                            let _ = view.update(cx, |ws, cx| {
                                if ws.store.locked {
                                    return;
                                }
                                if let Err(e) = app_set_ui_state_item(
                                    ws.store.app.clone(),
                                    Manager::sort_key(ws.page),
                                    choice.preference(),
                                ) {
                                    ws.show_error(e.to_string(), cx);
                                }
                                let manager = ws.manager_mut(ws.page);
                                manager.sort = choice;
                                manager.scroll.set_offset(Default::default());
                                cx.notify();
                            });
                        })
                };
                let mut menu = menu.item(item(
                    tr(zh, "手动排序", "Manual order").to_owned(),
                    Sort::default(),
                ));
                for (column, label) in labels {
                    for descending in [false, true] {
                        menu = menu.item(item(
                            format!("{label} {}", arrow(descending)),
                            Sort { column, descending },
                        ));
                    }
                }
                menu
            });
        columns()
            .h(px(34.))
            .rounded_tr(px(9.))
            .border_b_1()
            .bg(self.palette.sidebar)
            .border_color(self.palette.border)
            .text_size(px(11.))
            .text_color(self.palette.faint)
            .font_weight(FontWeight::NORMAL)
            .child(column(if commands { 1.2 } else { 1.25 }).flex().child(menu))
            .when(commands, |row| {
                row.child(column(2.5).child(heading(labels[1])))
                    .child(column(1.2).child(tr(zh, "说明", "Description")))
            })
            .when(!commands, |row| {
                row.child(column(1.1).child(heading(labels[1])))
                    .child(fixed(52.).child(tr(zh, "端口", "Port")))
                    .child(column(0.75).child(tr(zh, "用户", "User")))
                    .child(fixed(64.).child(heading(labels[2])))
                    .child(column(0.75).child(tr(zh, "备注", "Note")))
            })
            .child(fixed(74.).child(tr(zh, "操作", "Actions")))
    }
}
