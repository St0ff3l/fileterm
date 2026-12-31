mod actions;
pub(crate) mod dashboard;
mod exchange;
pub(crate) use exchange::write_export;
pub(crate) mod hosts;
mod rows;
pub(crate) use rows::Preview;
#[cfg(test)]
mod tests;
mod tree;

use crate::ui::unit;
use std::collections::HashSet;

use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::{
    AnyWindowHandle, BoxShadow, Context, Div, Entity, Focusable, FontWeight, MouseButton, Pixels,
    ScrollHandle, Size, TestSupportExt, Window,
    component::{
        input::{Input, InputEvent, InputState},
        scroll::ScrollableElement,
    },
    container_query, div,
    prelude::*,
    rgba,
};
use serde_json::Value;

use crate::{Page, Workspace, icon, tr};

use tree::Tree;
pub(crate) use tree::ordered_profiles;
pub(crate) use tree::{Sort, natural_order};

pub(crate) struct Manager {
    // The native host opens at most one secondary window of each kind.
    // Share library records only. Focus, filter and transient edits are per window.
    handle: AnyWindowHandle,
    other: Option<Box<Manager>>,
    zh: bool,
    active: String,
    expanded: HashSet<String>,
    search: Entity<InputState>,
    sort: Sort,
    scroll: ScrollHandle,
    drawer: bool,
    folder_input: Entity<InputState>,
    editing: Option<String>,
    exchanging: bool,
    #[cfg(test)]
    pub(crate) hold_delete: bool,
}

impl Manager {
    pub(crate) fn sort_key(page: Page) -> String {
        match page {
            Page::Background => "fileterm.background-sessions.sort",
            Page::Commands => "fileterm.command-manager.sort",
            Page::Proxies => "fileterm.proxy-manager.sort",
            Page::Keys => "fileterm.ssh-key-manager.sort",
            _ => "fileterm.connection-manager.sort",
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
        let handle = window.window_handle();
        let search = cx
            .new(|cx| InputState::new(window, cx).placeholder(Self::search_placeholder(page, zh)));
        cx.subscribe(&search, move |view, _, event: &InputEvent, cx| {
            if !view.manager_live(page, handle) {
                return;
            }
            if let InputEvent::Change = event {
                view.manager_at_mut(page, handle)
                    .scroll
                    .set_offset(Default::default());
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
                if !view.manager_live(page, handle) || view.store.locked {
                    return;
                }
                let Some(id) = view.manager_at_mut(page, handle).editing.take() else {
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
                        view.manager_at_mut(page, handle).editing = Some(id);
                        view.show_error(err, cx);
                    }
                }
                cx.notify();
            },
        )
        .detach();

        Self {
            handle,
            other: None,
            zh,
            active: String::new(),
            expanded: HashSet::new(),
            sort: Sort::default(),
            scroll: ScrollHandle::new(),
            search,
            folder_input,
            editing: None,
            drawer: false,
            exchanging: false,
            #[cfg(test)]
            hold_delete: false,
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

    // Tauri broadcasts the sort preference to every window for this library.
    // Keep its two views in sync without sharing their filters or folder drafts.
    fn set_sort(&mut self, sort: Sort) {
        self.sort = sort;
        if let Some(child) = self.other.as_mut() {
            child.sort = sort;
        }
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
        .when(cfg!(target_os = "windows"), |row| row.pt(unit(3.)))
        .gap(unit(10.))
        .pl(unit(14.))
        .pr(unit(14.))
}

fn column(weight: f32) -> Div {
    div()
        .flex_grow(weight)
        .flex_basis(unit(0.))
        .min_w_0()
        .truncate()
}

fn fixed(width: f32) -> Div {
    div().w(unit(width)).flex_shrink_0().truncate()
}

impl Workspace {
    pub(crate) fn load_manager(&mut self, page: Page, cx: &mut Context<Self>) {
        if self.store.locked {
            return;
        }
        let commands = page == Page::Commands;
        if commands && let Err(err) = self.commands.load(&self.store) {
            self.show_error(err, cx);
        }
        match app_get_ui_state_item(self.store.app.clone(), Manager::sort_key(page)) {
            Ok(value) => self
                .manager_mut(page)
                .set_sort(Sort::parse(value.as_deref().unwrap_or_default(), commands)),
            Err(error) => self.show_error(error.to_string(), cx),
        }
    }

    fn manager_state(&self, page: Page) -> &Manager {
        if page == Page::Commands {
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

    fn manager_live(&self, page: Page, handle: AnyWindowHandle) -> bool {
        handle == self.main_window
            || (self
                .manager_state(page)
                .other
                .as_deref()
                .is_some_and(|m| m.handle == handle)
                && self.forms.iter().any(|f| f.handle == Some(handle)))
    }

    fn manager_at(&self, page: Page, handle: AnyWindowHandle) -> &Manager {
        let main = self.manager_state(page);
        main.other
            .as_deref()
            .filter(|m| m.handle == handle)
            .unwrap_or(main)
    }

    fn manager_at_mut(&mut self, page: Page, handle: AnyWindowHandle) -> &mut Manager {
        let main = self.manager_mut(page);
        if main.other.as_deref().is_some_and(|m| m.handle == handle) {
            return main.other.as_deref_mut().unwrap();
        }
        main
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
        page: Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let handle = window.window_handle();
        if handle != self.main_window {
            let zh = self.zh;
            if self.manager_at(page, handle).handle != handle {
                let mut child = Manager::build(window, cx, zh, page);
                child.sort = self.manager_state(page).sort;
                self.manager_mut(page).other = Some(Box::new(child));
            }
            let child = self.manager_at_mut(page, handle);
            if child.zh != zh {
                child.set_locale(page, window, cx, zh);
                child.zh = zh;
            }
        }
        if self
            .manager_at(page, handle)
            .active_folder(self.library(page).1)
            .is_none()
        {
            self.manager_at_mut(page, handle).active.clear();
        }
        container_query(cx.processor(move |view, size: Size<Pixels>, window, cx| {
            view.manager_content(page, crate::ui::design(size.width), window, cx)
        }))
    }

    pub(crate) fn standalone_header(
        &self,
        page: Page,
        search: impl IntoElement,
        cx: &Context<Self>,
    ) -> Div {
        let (glyph, title, id) = match page {
            Page::Settings => (
                "material-settings",
                tr(self.zh, "设置", "Settings"),
                "settings-close",
            ),
            Page::Commands => (
                "material-terminal",
                tr(self.zh, "命令管理器", "Command Manager"),
                "manager-close",
            ),
            _ => (
                "material-settings_ethernet",
                tr(self.zh, "连接管理器", "Connection Manager"),
                "manager-close",
            ),
        };
        let p = self.palette;
        let drag_space = || {
            div()
                .w(unit(8.))
                .flex_none()
                .min_w_0()
                .h_full()
                .window_control_area(gpui_kit::WindowControlArea::Drag)
        };
        div()
            .flex()
            .items_center()
            .flex_none()
            .h(unit(if page == Page::Settings { 44. } else { 48. }))
            .pr(unit(16.))
            .pl(unit(if page == Page::Settings {
                16.
            } else if cfg!(target_os = "windows") {
                22.
            } else {
                18.
            }))
            .gap(unit(8.))
            .bg(if page == Page::Settings && !p.dark {
                p.modal
            } else {
                p.sidebar
            })
            .border_b_1()
            .border_color(p.border)
            .child(icon(
                glyph,
                16.,
                if page == Page::Settings {
                    p.faint
                } else {
                    p.highlight
                },
            ))
            .child(
                div()
                    .flex_none()
                    .when(page == Page::Settings, |d| d.pr(unit(16.)))
                    .h_full()
                    .flex()
                    .items_center()
                    .window_control_area(gpui_kit::WindowControlArea::Drag)
                    .text_size(crate::ui::text(13.))
                    .font_weight(FontWeight::MEDIUM)
                    .child(title),
            )
            .when(page != Page::Settings, |d| d.child(drag_space()))
            .child(search)
            .when(page != Page::Settings, |d| d.child(drag_space()))
            .child(
                p.close_button(id, false)
                    .accessibility_label(tr(self.zh, "关闭", "Close"))
                    .on_click(cx.listener(|ws, _, w, cx| ws.close_form(w, cx))),
            )
    }

    fn manager_content(&self, page: Page, width: f32, window: &Window, cx: &Context<Self>) -> Div {
        let standalone = window.window_handle() != self.main_window;
        let viewport_width = crate::ui::design(window.viewport_size().width);
        let zh = self.zh;
        let p = self.palette;
        let commands = page == Page::Commands;
        let narrow = width < 740.;
        let inset = if standalone {
            0.
        } else if narrow {
            12.
        } else {
            24.
        };
        let sidebar_width = if standalone {
            crate::ui::layout(224., 112.)
        } else {
            224.
        };
        let table_width = width - 2. * inset - sidebar_width - if standalone { 0. } else { 2. };
        let (items, groups) = self.library(page);
        let tree = Tree::new(items, groups);
        let folders = tree.folders();
        let handle = window.window_handle();
        let controls = self.manager_at(page, handle);
        let query = controls.search.read(cx).value();
        let searching = !query.trim().is_empty();
        let entries = tree.visible(
            &controls.active,
            &controls.expanded,
            &query,
            controls.sort,
            self.store.preferences["maskConnectionAddresses"] == true,
        );
        let creating = controls.active.is_empty() && controls.editing.as_deref() == Some("");
        let mut rows = div()
            .id("connection-rows")
            // Only connection tables reserve a stable scrollbar gutter.
            .when(!commands, |d| d.pr(unit(8.)))
            .flex_1()
            .min_h_0()
            .when(!standalone, |d| {
                d.pb(unit(4. * crate::ui::layout(36., 32.)))
            })
            .overflow_y_scroll()
            .track_scroll(&controls.scroll)
            .when(creating, |body| {
                body.child(
                    self.folder_editor(page, window, 0, cx)
                        .when(!entries.is_empty(), |row| row.border_b_1()),
                )
            });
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
                    .id("manager-empty")
                    .test_support()
                    .aria_label(label)
                    .flex()
                    .items_center()
                    .justify_center()
                    .h(unit(96.))
                    .text_size(crate::ui::text(12.))
                    .text_color(p.faint)
                    .child(label),
            );
        }
        for (node, depth) in entries {
            rows = rows.child(self.connection_row(page, window, node, depth, cx));
            if node.folder()
                && !searching
                && controls.expanded.contains(node.id)
                && tree.children(node.id).is_empty()
            {
                rows = rows.child(
                    columns()
                        .h(unit(crate::ui::layout(36., 32.)))
                        .pl(unit((depth + 2) as f32 * 18.))
                        .bg(p.chip)
                        .border_l(unit((depth + 1) as f32))
                        .border_color(p.border)
                        .text_size(crate::ui::text(13.))
                        .text_color(p.faint)
                        .child(tr(zh, "空文件夹", "Empty Folder")),
                );
            }
        }

        let side = self
            .manager_side(sidebar_width)
            .when(standalone, |d| d.rounded_none())
            .child(self.folder_link(page, handle, None, 0, items.len(), cx))
            .children(folders.into_iter().map(|(node, depth, count)| {
                self.folder_link(page, handle, Some(node), depth, count, cx)
            }))
            .overflow_y_scrollbar();
        let data = div()
            .flex()
            .flex_col()
            .size_full()
            .min_w_0()
            .child(
                self.connection_header(page, handle, cx)
                    .id("manager-head")
                    .test_support(),
            )
            .child(crate::scroll::vertical(rows, &controls.scroll, p));
        let table = div()
            .relative()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(data)
            .child(self.drawer_at(page, handle, table_width, viewport_width, cx));
        let search = self.search_field(
            &controls.search,
            280.,
            Manager::search_placeholder(page, zh),
            window,
            cx,
            true,
        );
        let title = if standalone {
            self.standalone_header(page, search.flex_1().test_support(), cx)
        } else {
            div()
                .flex()
                .flex_shrink_0()
                .items_center()
                .pt(unit(8.))
                .pb(unit(16.))
                .gap(unit(12.))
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
                        .text_size(crate::ui::text(24.))
                        .font_weight(FontWeight::NORMAL)
                        .line_height(crate::ui::text(30.))
                        .child(if commands {
                            tr(zh, "命令管理器", "Command Manager")
                        } else {
                            tr(zh, "连接管理器", "Connection Manager")
                        }),
                )
                .child(search.ml(unit(12.)).mr(unit(12.)).test_support())
        };
        let entrance = crate::motion::Entrance::default();
        let motion = if standalone {
            &entrance
        } else {
            &self.entrance
        };
        div()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .min_w_0()
            .px(unit(inset))
            .when(!standalone, |d| d.pt(unit(18.)).pb(unit(12.)))
            .text_color(p.text)
            .child(motion.section(0, title))
            .child(
                motion
                    .section(
                        1,
                        self.manager_card()
                            .when(standalone, |d| d.rounded_none().border_0()),
                    )
                    .child(side)
                    .child(table)
                    .test_support(),
            )
            .when(standalone, |d| {
                let folder = controls
                    .active_folder(groups)
                    .unwrap_or_else(|| {
                        if commands {
                            tr(zh, "全部命令", "All Commands")
                        } else {
                            tr(zh, "全部连接", "All Connections")
                        }
                    })
                    .to_owned();
                d.child(
                    div()
                        .id("manager-footer")
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap(unit(9.))
                        .border_t_1()
                        .border_color(p.border)
                        .bg(if p.dark { p.bg } else { p.sidebar })
                        .h(unit(32.))
                        .px(unit(16.))
                        .text_size(crate::ui::text(12.))
                        .text_color(p.muted)
                        .child(format!(
                            "{} {}",
                            items.len(),
                            if commands {
                                tr(zh, "个命令", "commands")
                            } else {
                                tr(zh, "个连接", "connections")
                            }
                        ))
                        .child(div().flex_none().w(unit(1.)).h(unit(14.)).bg(p.border))
                        .child(format!("{} {}", groups.len(), tr(zh, "个分组", "folders")))
                        .child(div().flex_1())
                        .child(
                            div()
                                .id("manager-active-folder")
                                .aria_label(folder.clone())
                                .min_w_0()
                                .truncate()
                                .child(folder)
                                .test_support(),
                        )
                        .test_support(),
                )
            })
    }

    pub(crate) fn manager_search(
        &self,
        field: &Entity<InputState>,
        width: f32,
        label: &'static str,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        self.search_field(
            field,
            (width * 0.4).min(if window.window_handle() != self.main_window {
                260.
            } else {
                280.
            }),
            label,
            window,
            cx,
            true,
        )
        .test_support()
    }

    pub(crate) fn workspace_search(
        &self,
        field: &Entity<InputState>,
        width: f32,
        label: &'static str,
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        self.search_field(field, width, label, window, cx, false)
            .test_support()
    }

    fn search_field(
        &self,
        field: &Entity<InputState>,
        width: f32,
        label: &'static str,
        window: &Window,
        cx: &Context<Self>,
        manager: bool,
    ) -> gpui_kit::Stateful<Div> {
        let p = self.palette;
        let input = field.clone();
        let focused = field.focus_handle(cx).is_focused(window);
        div()
            .id("manager-search")
            .relative()
            .w(unit(width))
            .h(unit(36.))
            .flex()
            .items_center()
            .min_w_0()
            .px(unit(10.))
            .gap(unit(8.))
            .rounded(unit(6.))
            .bg(p.card)
            .border_1()
            .border_color(p.border)
            .when(focused && manager, |d| {
                // .connection-manager-search:focus-within uses --input-focus-shadow.
                // The inline card background remains unchanged underneath it.
                p.focused_field(d, "manager-search-focus-inset").bg(p.card)
            })
            .when(focused && !manager, |d| {
                d.border_color(p.border_default).shadow(vec![
                    BoxShadow::new(unit(0.), unit(2.), p.focus_ring)
                        .blur_radius(unit(6.))
                        .spread_radius(unit(1.)),
                ])
            })
            .on_mouse_down(MouseButton::Left, move |_, w, cx| {
                input.update(cx, |input, cx| input.focus(w, cx));
            })
            .child(icon("manager-app-search", 14., p.faint))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(!focused && field.read(cx).value().is_empty(), |d| {
                        d.opacity(0.76)
                    })
                    .child(
                        Input::new(field)
                            .aria_label(label)
                            .appearance(false)
                            .cleanable(true)
                            .px_0()
                            .text_size(crate::ui::text(13.)),
                    ),
            )
    }

    pub(crate) fn manager_side(&self, sidebar_width: f32) -> Div {
        let p = self.palette;
        div()
            .flex_shrink_0()
            .w(unit(sidebar_width))
            .h_full()
            .py(unit(12.))
            .px(unit(8.))
            .bg(p.sidebar)
            .rounded_tl(unit(9.))
            .rounded_bl(unit(9.))
            .border_r_1()
            .border_color(p.border)
    }

    pub(crate) fn manager_card(&self) -> gpui_kit::Stateful<Div> {
        let p = self.palette;
        div()
            .id("manager-card")
            .flex()
            .flex_1()
            .min_h_0()
            .min_w_0()
            .rounded(unit(10.))
            .border_1()
            .border_color(p.border)
            .bg(p.card)
            .shadow(vec![
                BoxShadow::new(unit(0.), unit(1.), rgba(0x0f172a0f).into()).blur_radius(unit(2.)),
            ])
            .overflow_hidden()
    }

    pub(crate) fn sort_menu<const N: usize>(
        &self,
        page: Page,
        sort: Sort,
        labels: [(&'static str, &'static str); N],
        cx: &Context<Self>,
    ) -> impl IntoElement + use<N> {
        let zh = self.zh;
        let default = match page {
            Page::Background => tr(zh, "默认顺序", "Default order"),
            Page::Proxies => tr(zh, "按协议分组", "Group by protocol"),
            _ => tr(zh, "手动排序", "Manual order"),
        };
        let mut options = vec![(Value::from("manual"), default.to_owned())];
        if page == Page::Proxies {
            options.push((
                Value::from("custom"),
                tr(zh, "手动排序", "Manual order").into(),
            ));
        }
        for (column, label) in labels {
            for descending in [false, true] {
                let choice = Sort { column, descending };
                options.push((choice.preference().into(), choice.heading((column, label))));
            }
        }
        crate::ui::select::select(
            "connection-sort",
            sort.preference().into(),
            options,
            self.palette,
            cx,
            move |ws, value, window, cx| {
                let handle = window.window_handle();
                let library = matches!(page, Page::Keys | Page::Proxies | Page::Background);
                if ws.store.locked
                    || (library && ws.page != page)
                    || (!library && !ws.manager_live(page, handle))
                {
                    return;
                }
                let Some(key) = value.as_str() else { return };
                let choice = if library {
                    Sort::library(key, page)
                } else {
                    Sort::parse(key, page == Page::Commands)
                };
                if choice.preference() != key {
                    return;
                }
                if let Err(e) = app_set_ui_state_item(
                    ws.store.app.clone(),
                    Manager::sort_key(page),
                    choice.preference(),
                ) {
                    ws.show_error(e.to_string(), cx);
                    return;
                }
                if library {
                    ws.library.set_sort(choice);
                } else {
                    ws.manager_mut(page).set_sort(choice);
                }
                cx.notify();
            },
        )
        .sort_header(labels[0].1, tr(zh, "排序方式", "Sort by"))
    }

    fn connection_header(&self, page: Page, handle: AnyWindowHandle, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let sort = self.manager_at(page, handle).sort;
        let commands = page == Page::Commands;
        let labels = [
            ("name", tr(zh, "名称", "Name")),
            if commands {
                ("command", tr(zh, "命令内容", "Command"))
            } else {
                ("host", tr(zh, "主机", "Host"))
            },
            ("type", tr(zh, "类型", "Type")),
        ];
        let menu = self.sort_menu(page, sort, labels, cx);
        columns()
            .when(!commands, |row| row.pr(unit(22.)))
            .h(unit(crate::ui::layout(34., 16.)))
            .border_b_1()
            .bg(self.palette.sidebar)
            .border_color(self.palette.border)
            .text_size(crate::ui::text(11.))
            .text_color(self.palette.faint)
            .font_weight(FontWeight::NORMAL)
            .child(column(if commands { 1.2 } else { 1.25 }).flex().child(menu))
            .when(commands, |row| {
                row.child(column(2.5).child(sort.heading(labels[1])))
                    .child(column(1.2).child(tr(zh, "说明", "Description")))
            })
            .when(!commands, |row| {
                row.child(column(1.1).child(sort.heading(labels[1])))
                    .child(fixed(52.).child(tr(zh, "端口", "Port")))
                    .child(column(0.75).child(tr(zh, "用户", "User")))
                    .child(fixed(64.).child(sort.heading(labels[2])))
                    .child(column(0.75).child(tr(zh, "备注", "Note")))
            })
            .child(
                fixed(74.)
                    .when(commands, |d| d.text_right())
                    .child(tr(zh, "操作", "Actions")),
            )
    }
}
