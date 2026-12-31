use super::super::{Editor, picker::alias_matches, protocol};
use super::{Form, field};
use crate::{
    Workspace, tr,
    ui::{select::select, text, unit},
};
use gpui_kit::{
    component::input::{InputEvent, InputState},
    prelude::*,
    *,
};
use serde_json::Value;
use std::{cell::Cell, rc::Rc};

#[cfg(test)]
mod tests;

#[cfg(test)]
struct PickerPlatform(bool);
#[cfg(test)]
impl Global for PickerPlatform {}

fn native_picker(_cx: &App) -> bool {
    #[cfg(test)]
    if let Some(platform) = _cx.try_global::<PickerPlatform>() {
        return platform.0;
    }
    cfg!(target_os = "macos")
}

fn target(host: &Value) -> String {
    format!(
        "{}@{}:{}",
        host["user"].as_str().unwrap_or_default(),
        host["hostname"].as_str().unwrap_or_default(),
        host["port"].as_u64().unwrap_or(22)
    )
}

fn hint(selected: Option<&Value>, zh: bool, masked: bool) -> String {
    let Some(host) = selected.filter(|_| !masked) else {
        return tr(zh,
            "按 OpenSSH 规则解析（含 Host *、Include、Match host、ProxyJump）；不在配置中的名称会直接作为主机名使用。",
            "Resolved with OpenSSH rules (Host *, Include, Match host, ProxyJump). A name that is not in the config is used as the hostname."
        ).into();
    };
    let mut label = format!("{} {}", tr(zh, "将连接到", "Connects to"), target(host));
    if let Some(jump) = host["proxyJump"].as_str().filter(|s| !s.is_empty()) {
        label.push_str(&format!(" {} {jump}", tr(zh, "经由", "via")));
    }
    label
}

struct Alias {
    input: Entity<InputState>,
    revision: String,
    open: bool,
    highlighted: usize,
    scroll: ScrollHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
}

impl Alias {
    fn current<'a>(&self, ws: &'a mut Workspace) -> Option<&'a mut Editor> {
        if ws.store.locked {
            return None;
        }
        ws.editor.as_mut().filter(|e| {
            !e.testing && e.revision == self.revision && protocol(&e.form) == "ssh-config"
        })
    }

    fn choose(
        &mut self,
        ws: &mut Workspace,
        index: usize,
        version: &str,
        w: &mut Window,
        cx: &mut App,
    ) {
        let Some(editor) = self.current(ws) else {
            return;
        };
        if editor.endpoint_version != version {
            return;
        }
        let Some(alias) = editor
            .endpoints
            .get(index)
            .and_then(|item| item["alias"].as_str())
            .map(str::to_owned)
        else {
            return;
        };
        self.open = false;
        self.highlighted = 0;
        self.input
            .update(cx, |input, cx| input.set_value(alias.clone(), w, cx));
        editor.change("host", alias.into());
    }

    fn edit(
        &mut self,
        ws: &mut Workspace,
        event: &InputEvent,
        w: &mut Window,
        cx: &mut Context<Workspace>,
    ) {
        let Some(editor) = self.current(ws) else {
            return;
        };
        match event {
            InputEvent::Focus => self.open = !native_picker(cx),
            InputEvent::Change => {
                self.open = !native_picker(cx);
                self.highlighted = 0;
                self.scroll.set_offset(Default::default());
                editor.change("host", self.input.read(cx).value().to_string().into());
            }
            InputEvent::Blur => {
                self.open = false;
                let value = self.input.read(cx).value();
                if value.trim() != value.as_ref() {
                    self.input.update(cx, |input, cx| {
                        input.set_value(value.trim().to_owned(), w, cx)
                    });
                    editor.change("host", value.trim().into());
                }
            }
            InputEvent::PressEnter { .. } => ws.submit_editor(false, cx),
        }
        cx.notify();
    }
}

impl Form<'_, '_> {
    pub(in crate::editor) fn alias_field(&mut self) -> Div {
        let zh = self.zh;
        let masked = self.mask_addresses;
        let hosts = &self.editor.endpoints;
        let native = native_picker(self.cx);
        let label = tr(zh, "SSH 别名", "SSH Alias");
        let pick = tr(
            zh,
            "输入或选择 ~/.ssh/config 中的 Host",
            "Type or pick a Host from ~/.ssh/config",
        );
        let placeholder = if hosts.is_empty() {
            tr(
                zh,
                "与 ssh 命令后面的名称相同，例如 my-server",
                "The name you type after ssh, e.g. my-server",
            )
        } else {
            pick
        };
        let value = self.editor.form["host"].as_str().unwrap_or_default();
        let query = value.trim().to_lowercase();
        let selected = hosts.iter().position(|host| {
            host["alias"]
                .as_str()
                .is_some_and(|a| a.to_lowercase() == query)
        });
        let hint = hint(selected.map(|i| &hosts[i]), zh, masked);
        let view = self.cx.weak_entity();
        let state = self.window.use_keyed_state(
            format!("{}-alias-{masked}", self.editor.revision),
            self.cx,
            |w, cx: &mut Context<Alias>| {
                let input = cx.new(|cx| {
                    InputState::new(w, cx)
                        .masked(masked)
                        .placeholder(placeholder)
                        .default_value(value.to_owned())
                });
                cx.subscribe_in(&input, w, move |alias, _, event: &InputEvent, w, cx| {
                    let _ = view.update(cx, |ws, cx| alias.edit(ws, event, w, cx));
                })
                .detach();
                Alias {
                    input,
                    revision: self.editor.revision.clone(),
                    open: false,
                    highlighted: 0,
                    scroll: ScrollHandle::new(),
                    bounds: Default::default(),
                }
            },
        );
        let input = state.read(self.cx).input.clone();
        let focused = input
            .read(self.cx)
            .focus_handle(self.cx)
            .is_focused(self.window);
        let presentation = input.read(self.cx).presentation();
        if presentation.placeholder().as_ref() != placeholder {
            input.update(self.cx, |s, cx| {
                s.set_placeholder(placeholder, self.window, cx)
            });
        }
        if masked && !focused && !presentation.is_masked() {
            input.update(self.cx, |s, cx| s.set_masked(true, self.window, cx));
        }
        let input = crate::ui::form_input(&input, self.palette, self.window, self.cx)
            .id("editor-input-host")
            .aria_label(label)
            .accessibility_id("host")
            .when(masked && focused, |i| i.mask_toggle())
            .disabled(self.editor.testing);
        let mut controls = field(label);
        let input = div().relative().flex_1().min_w_0().child(input);
        if native {
            controls = controls.child(input);
            if !hosts.is_empty() {
                let options = std::iter::once((Value::Null, pick.to_owned()))
                    .chain(hosts.iter().enumerate().map(|(index, host)| {
                        let caption = if masked {
                            format!("SSH Config {}", index + 1)
                        } else {
                            format!(
                                "{} — {}",
                                host["alias"].as_str().unwrap_or_default(),
                                target(host)
                            )
                        };
                        (Value::from(index), caption)
                    }))
                    .collect();
                let version = self.editor.endpoint_version.clone();
                controls = controls.child(
                    select(
                        "ssh-alias-picker",
                        Value::from(selected),
                        options,
                        self.palette,
                        self.cx,
                        move |ws, index, w, cx| {
                            if let Some(index) = index.as_u64() {
                                state.update(cx, |alias, inner| {
                                    alias.choose(ws, index as usize, &version, w, inner);
                                });
                                cx.notify();
                            }
                        },
                    )
                    .aria_label(pick)
                    .icon_picker(self.window)
                    .unavailable(vec![Value::Null])
                    .disabled(self.editor.testing),
                );
            }
        } else {
            controls = controls.child(self.alias_suggestions(state, input, &query, selected));
        }
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(unit(16.))
            .child(controls)
            .child(
                div()
                    .id("ssh-alias-hint")
                    .test_support()
                    .aria_label(hint.clone())
                    .min_w_0()
                    .ml(unit(82.))
                    .text_size(text(12.))
                    .line_height(text(19.2))
                    .text_color(self.palette.muted)
                    .whitespace_normal()
                    .child(hint),
            )
    }
}

#[derive(Clone, Copy)]
enum Nav {
    Up,
    Down,
    Accept,
    Dismiss,
}

impl Alias {
    fn navigate(&mut self, ws: &mut Workspace, nav: Nav, w: &mut Window, cx: &mut App) -> bool {
        if self.input.read(cx).is_composing() {
            return false;
        }
        let Some(e) = self.current(ws) else {
            return false;
        };
        let matches = matching(&e.endpoints, e.form["host"].as_str().unwrap_or_default());
        let len = matches.len();
        match nav {
            Nav::Up | Nav::Down if !self.open || len == 0 => self.open = true,
            Nav::Up | Nav::Down => {
                let step = if matches!(nav, Nav::Down) { 1 } else { len - 1 };
                self.highlighted = (self.highlighted + step) % len;
                self.scroll.scroll_to_item(self.highlighted);
            }
            _ if !self.open || len == 0 => return false,
            Nav::Dismiss => self.open = false,
            Nav::Accept => {
                let index = matches[self.highlighted.min(len - 1)];
                let version = e.endpoint_version.clone();
                self.choose(ws, index, &version, w, cx);
            }
        }
        true
    }
}

fn matching(hosts: &[Value], query: &str) -> Vec<usize> {
    hosts
        .iter()
        .enumerate()
        .filter(|(_, h)| alias_matches(h, query))
        .map(|(i, _)| i)
        .collect()
}

fn key<A: Action>(
    state: &Entity<Alias>,
    owner: WeakEntity<Workspace>,
    nav: Nav,
) -> impl Fn(&A, &mut Window, &mut App) + use<A> {
    let state = state.clone();
    move |_, w, cx| {
        let _ = owner.update(cx, |ws, cx| {
            if state.update(cx, |alias, cx| alias.navigate(ws, nav, w, cx)) {
                w.prevent_default();
                cx.stop_propagation();
                cx.notify();
            }
        });
    }
}

impl Form<'_, '_> {
    fn alias_suggestions(
        &self,
        state: Entity<Alias>,
        input: Div,
        query: &str,
        selected: Option<usize>,
    ) -> Stateful<Div> {
        use gpui_kit::component::input::{Enter, Escape, MoveDown, MoveUp};
        let data = state.read(self.cx);
        let hosts = &self.editor.endpoints;
        let matches = matching(hosts, query);
        let showing = data.open && !matches.is_empty() && !self.editor.testing;
        let bounds = data.bounds.clone();
        let input = input
            .id("ssh-alias-combobox")
            .role(Role::EditableComboBox)
            .aria_expanded(showing)
            .capture_action(key::<MoveDown>(&state, self.cx.weak_entity(), Nav::Down))
            .capture_action(key::<MoveUp>(&state, self.cx.weak_entity(), Nav::Up))
            .capture_action(key::<Enter>(&state, self.cx.weak_entity(), Nav::Accept))
            .capture_action(key::<Escape>(&state, self.cx.weak_entity(), Nav::Dismiss))
            .child(
                canvas(|_, _, _| (), move |rect, _, _, _| bounds.set(rect))
                    .absolute()
                    .inset_0(),
            );
        if !showing {
            return input;
        }
        let p = self.palette;
        let rect = data.bounds.get();
        let height = unit((8. + 30. * matches.len() as f32).min(280.));
        let above = rect.bottom() + unit(4.) + height
            > self.window.viewport_size().height - unit(8.)
            && rect.top() - height - unit(4.) > unit(8.);
        let dismiss = state.clone();
        let menu = div()
            .id("ssh-alias-menu")
            .test_support()
            .role(Role::ListBox)
            .absolute()
            .left_0()
            .right_0()
            .when(above, |d| d.bottom(unit(40.)))
            .when(!above, |d| d.top(unit(40.)))
            .occlude()
            .h(height)
            .p(unit(4.))
            .rounded(unit(10.))
            .border_1()
            .border_color(p.menu_border)
            .bg(p.context_menu)
            .shadow(vec![if p.dark {
                BoxShadow::new(unit(0.), unit(16.), rgba(0x00000057).into()).blur_radius(unit(40.))
            } else {
                BoxShadow::new(unit(0.), unit(12.), rgba(0x0f172a1f).into()).blur_radius(unit(32.))
            }])
            .text_color(p.menu_text)
            .on_mouse_down_out(move |ev, w, cx| {
                if !rect.contains(&ev.position) {
                    dismiss.update(cx, |s, _| s.open = false);
                    w.refresh();
                }
            })
            .child(crate::scroll::vertical(
                div()
                    .id("ssh-alias-scroll")
                    .size_full()
                    .flex()
                    .flex_col()
                    .gap(unit(2.))
                    .overflow_y_scroll()
                    .children(matches.into_iter().enumerate().map(|(position, index)| {
                        let item = &hosts[index];
                        let (name, description) = if self.mask_addresses {
                            (format!("SSH Config {}", index + 1), String::new())
                        } else {
                            (
                                item["alias"].as_str().unwrap_or_default().to_owned(),
                                target(item),
                            )
                        };
                        let hover = state.clone();
                        let choose = state.clone();
                        let version = self.editor.endpoint_version.clone();
                        div()
                            .id(("ssh-alias-option", index))
                            .test_support()
                            .role(Role::ListBoxOption)
                            .aria_selected(selected == Some(index))
                            .aria_label(format!("{name} {description}"))
                            .flex()
                            .items_center()
                            .justify_between()
                            .h(unit(28.))
                            .flex_none()
                            .gap(unit(12.))
                            .px(unit(8.))
                            .rounded(unit(4.))
                            .cursor_pointer()
                            .when(data.highlighted == position, |d| d.bg(p.active))
                            .when(selected == Some(index), |d| {
                                d.font_weight(FontWeight::MEDIUM)
                            })
                            .child(div().min_w_0().truncate().text_size(text(12.)).child(name))
                            .child(
                                div()
                                    .flex_none()
                                    .text_size(text(11.))
                                    .text_color(p.faint)
                                    .child(description),
                            )
                            .on_hover(move |inside, w, cx| {
                                if *inside && hover.read(cx).highlighted != position {
                                    hover.update(cx, |s, _| s.highlighted = position);
                                    w.refresh();
                                }
                            })
                            .on_mouse_down(MouseButton::Left, |_, w, cx| {
                                w.prevent_default();
                                cx.stop_propagation();
                            })
                            .on_click(self.cx.listener(move |ws, _, w, cx| {
                                choose.update(cx, |s, cx| s.choose(ws, index, &version, w, cx));
                                cx.stop_propagation();
                                cx.notify();
                            }))
                    })),
                &data.scroll,
                p,
            ));
        let menu = if self.cx.reduce_motion() {
            deferred(menu)
        } else {
            deferred(menu.with_animation(
                "ssh-alias-enter",
                Animation::new(std::time::Duration::from_millis(180)),
                move |menu, t| {
                    let progress = crate::motion::ease_out(t);
                    menu.opacity(progress)
                        .when(above, |m| m.mb(unit(4. * progress - 4.)))
                        .when(!above, |m| m.mt(unit(4. * progress - 4.)))
                },
            ))
        };
        input.child(menu.with_priority(40))
    }
}
