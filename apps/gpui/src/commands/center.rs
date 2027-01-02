//! Command drafts, target selection and temporary history belong to the
//! active terminal pane, independently of the command manager's form.
mod delivery;
mod history;
#[cfg(all(test, target_os = "macos"))]
mod previews;
mod targets;
#[cfg(test)]
mod tests;
mod view;

use super::{
    Workspace,
    parameters::{compare, indices, render},
};
use crate::{Palette, tr};
use delivery::{Request, Target};
use fileterm_lib::commands::{self, CommandSendPreferences as Preferences};
use gpui_kit::{
    App, Context, Div, Entity, SharedString, WeakEntity, Window,
    component::input::{InputEvent, InputState, TextareaState},
    div,
    prelude::*,
};
use history::History;
use serde_json::{Value, json};
use std::collections::BTreeMap;

const TEMPORARY: &str = "__temporary-command-editor__";

struct Center {
    owner: WeakEntity<Workspace>,
    source: Target,
    targets: Vec<Target>,
    preferences: Preferences,
    history: History,
    folder: String,
    folder_scroll: gpui_kit::ScrollHandle,
    param_scroll: gpui_kit::ScrollHandle,
    folders: Vec<Value>,
    templates: Vec<Value>,
    selected: Option<String>,
    params: BTreeMap<usize, Entity<InputState>>,
    template: Entity<TextareaState>,
    temporary: Entity<TextareaState>,
    editing: bool,
    edit_source: Option<Value>,
    append: bool,
    busy: Option<Request>,
    message: Option<Result<String, String>>,
    split: f32,
    width: f32,
    drag: Option<(f32, f32)>,
    zh: bool,
    p: Palette,
}

impl Workspace {
    pub(crate) fn command_center(&self, width: f32, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(source) = Target::current(self) else {
            return div().p(crate::ui::unit(12.)).child(tr(
                self.zh,
                "没有可用的发送目标",
                "No available targets",
            ));
        };
        let owner = cx.weak_entity();
        let key = SharedString::from(format!("command-center:{}", source.id));
        let center = w.use_keyed_state(key, cx, |w, cx| {
            Center::new(owner, source.clone(), self, w, cx)
        });
        center.update(cx, |center, cx| {
            if !center.source.same_binding(&source) {
                let previous = std::mem::take(&mut center.targets);
                *center = Center::new(center.owner.clone(), source, self, w, cx);
                center.targets = previous;
            } else {
                center.source.title = source.title;
            }
            center.sync(self, width, w, cx);
        });
        div()
            .flex_1()
            .min_w_0()
            .min_h_0()
            .overflow_hidden()
            .child(center)
    }
}

impl Center {
    fn new(
        owner: WeakEntity<Workspace>,
        source: Target,
        ws: &Workspace,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let preferences = if !source.local {
            commands::app_get_command_send_preferences(ws.store.app.clone())
                .ok()
                .filter(|p| p.remember_selection)
                .unwrap_or_default()
        } else {
            Preferences::default()
        };
        let history = History::load(ws, &source.profile);
        let template = cx.new(|cx| TextareaState::new(w, cx).rows(14).soft_wrap(true));
        let temporary = cx.new(|cx| {
            TextareaState::new(w, cx)
                .rows(14)
                .soft_wrap(true)
                .placeholder(tr(
                    ws.zh,
                    "输入临时命令，可使用多行编辑",
                    "Enter a temporary command, including multiple lines",
                ))
        });
        for input in [&template, &temporary] {
            cx.observe(input, |_, _, cx| cx.notify()).detach();
        }
        let mut center = Self {
            owner,
            source,
            targets: vec![],
            preferences,
            history,
            folder: "all".into(),
            folder_scroll: Default::default(),
            param_scroll: Default::default(),
            folders: vec![],
            templates: vec![],
            selected: None,
            params: BTreeMap::new(),
            template,
            temporary,
            editing: false,
            edit_source: None,
            append: true,
            busy: None,
            message: None,
            split: ws.panel_layout().width,
            width: 0.,
            drag: None,
            zh: ws.zh,
            p: ws.palette,
        };
        center.sync(ws, 0., w, cx);
        center
    }

    fn current(&self, ws: &Workspace) -> bool {
        !ws.store.locked
            && Target::current(ws).is_some_and(|target| target.same_binding(&self.source))
    }
    fn sync(&mut self, ws: &Workspace, width: f32, w: &mut Window, cx: &mut Context<Self>) {
        let targets = Target::available(ws, &self.source);
        let split = ws.panel_layout().width;
        let mut changed = self.width != width
            || self.split != split
            || targets != self.targets
            || self.zh != ws.zh
            || self.p.bg != ws.palette.bg
            || self.p.accent != ws.palette.accent;
        self.split = split;
        self.width = width;
        self.zh = ws.zh;
        self.p = ws.palette;
        self.sync_targets(targets, cx);
        let mut folders = ws.commands.folders.clone();
        let mut templates = ws.commands.templates.clone();
        folders.sort_by(compare);
        templates.sort_by(compare);
        if self.folders != folders || self.templates != templates {
            let previous = self.row().cloned();
            self.folders = folders;
            self.templates = templates;
            if (self.folder == "ungrouped" && self.visible().next().is_none())
                || (!matches!(self.folder.as_str(), "all" | "ungrouped" | TEMPORARY)
                    && !self.folders.iter().any(|v| v["id"] == self.folder))
            {
                self.folder = "all".into();
            }
            if !self.temporary_mode() {
                let next = self
                    .visible()
                    .find(|v| Some(*v) == self.row())
                    .or_else(|| self.visible().next())
                    .and_then(|v| v["id"].as_str())
                    .map(str::to_owned);
                if next != self.selected || previous.as_ref() != self.row() {
                    if self.editing {
                        // Preserve a draft received before another window's save.
                        self.message = Some(Err(tr(
                            self.zh,
                            "命令已更改，切换命令后重新核对。",
                            "Command changed. Review it before continuing.",
                        )
                        .into()));
                    } else {
                        self.choose(next, w, cx);
                    }
                }
            }
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    fn temporary_mode(&self) -> bool {
        self.folder == TEMPORARY
    }
    fn row(&self) -> Option<&Value> {
        let id = self.selected.as_deref()?;
        self.templates.iter().find(|v| v["id"] == id)
    }
    fn visible(&self) -> impl Iterator<Item = &Value> {
        self.templates
            .iter()
            .filter(|row| belongs(row, &self.folder))
    }
    fn change_folder(&mut self, folder: String, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() || self.folder == folder {
            return;
        }
        self.folder = folder;
        let next = self
            .visible()
            .next()
            .and_then(|v| v["id"].as_str())
            .map(str::to_owned);
        self.choose(next, w, cx);
        if self.temporary_mode() {
            self.append = self
                .history
                .selected()
                .map(|item| item.append)
                .unwrap_or(true);
            if self.history.selected().is_none() {
                self.temporary.update(cx, |state, cx| state.focus(w, cx));
            }
        }
    }
    fn choose(&mut self, id: Option<String>, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        self.selected = id;
        self.message = None;
        self.editing = false;
        self.edit_source = None;
        self.params.clear();
        let (append, numbers) = self
            .row()
            .map(|v| {
                (
                    v["appendCarriageReturn"] != false,
                    indices(v["command"].as_str().unwrap_or_default()),
                )
            })
            .unwrap_or((true, vec![]));
        self.append = append;
        for number in numbers {
            let field = cx.new(|cx| InputState::new(w, cx).placeholder(format!("[p#{number}]")));
            cx.subscribe_in(
                &field,
                w,
                |s: &mut Self, field, event: &InputEvent, w, cx| {
                    if !s.params.values().any(|input| input == field)
                        || s.temporary_mode()
                        || s.busy.is_some()
                    {
                        return;
                    }
                    match event {
                        InputEvent::Change if s.editing => cx.notify(),
                        InputEvent::Change => s.update_preview(w, cx),
                        InputEvent::PressEnter { shift: false, .. } => s.send(w, cx),
                        _ => {}
                    }
                },
            )
            .detach();
            self.params.insert(number, field);
        }
        self.update_preview(w, cx);
        cx.notify();
    }
    fn resolved(&self, keep_empty: bool, cx: &App) -> String {
        let text = self
            .row()
            .and_then(|v| v["command"].as_str())
            .unwrap_or_default();
        let values = self
            .params
            .iter()
            .map(|(n, v)| (*n, v.read(cx).value().to_string()))
            .collect();
        render(text, &values, keep_empty)
    }
    fn update_preview(&self, w: &mut Window, cx: &mut Context<Self>) {
        let preview = self.resolved(!self.source.local, cx);
        self.template
            .update(cx, |input, cx| input.set_value(preview, w, cx));
        cx.notify();
    }
    fn edit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        if self.temporary_mode() {
            self.history.editing = true;
            self.temporary.update(cx, |input, cx| input.focus(w, cx));
        } else if let Some(row) = self.row() {
            let text = row["command"].as_str().unwrap_or_default().to_owned();
            self.edit_source = Some(row.clone());
            self.editing = true;
            self.template.update(cx, |input, cx| {
                input.set_value(text, w, cx);
                input.focus(w, cx);
            });
        }
        cx.notify();
    }
    fn save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy.is_some() {
            return;
        }
        if self.temporary_mode() {
            self.save_history(w, cx);
            return;
        }
        if !self.editing {
            return;
        }
        let Some(row) = self.edit_source.clone() else {
            return;
        };
        let draft = self.template.read(cx).value();
        if draft.trim().is_empty() {
            self.message = Some(Err(tr(self.zh, "请填写命令内容", "Enter a command").into()));
            cx.notify();
            return;
        }
        let payload = json!({"name":row["name"],"parentId":row["parentId"],"order":row["order"],"description":row["description"],"command":draft.as_ref(),"appendCarriageReturn":self.append});
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        if !self.current(owner.read(cx)) {
            return;
        }
        let result = owner.update(cx, |ws, cx| {
            let result = ws
                .commands
                .save_checked(&ws.store, Some(&row), payload, ws.zh);
            cx.notify();
            result
        });
        match result {
            Ok(()) => {
                self.editing = false;
                self.templates = owner.read(cx).commands.templates.clone();
                self.templates.sort_by(compare);
                self.choose(self.selected.clone(), w, cx);
            }
            Err(error) => self.message = Some(Err(error)),
        }
        cx.notify();
    }
    fn to_library(&self, w: &mut Window, cx: &mut Context<Self>) {
        let value = self.temporary.read(cx).value();
        let command = value.trim();
        if !self.temporary_mode() || self.busy.is_some() || command.is_empty() {
            return;
        }
        let source = json!({"command":command,"appendCarriageReturn":self.append});
        let _ = self.owner.update(cx, |ws, cx| {
            if self.current(ws) {
                ws.open_command_form(Some(source), w, cx);
            }
        });
    }
}

pub(crate) fn belongs(row: &Value, folder: &str) -> bool {
    match folder {
        "all" => true,
        "ungrouped" => row["parentId"].as_str().is_none_or(str::is_empty),
        TEMPORARY => false,
        _ => row["parentId"] == folder,
    }
}
