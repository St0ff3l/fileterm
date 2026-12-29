use crate::Palette;
use crate::ui::unit;
use gpui_kit::{
    component::{
        IndexPath,
        select::{Select, SelectEvent, SelectItem, SelectState},
    },
    prelude::*,
    *,
};
use serde_json::Value;
use std::rc::Rc;

#[derive(Clone)]
pub(crate) struct Choice(pub String, pub String);

impl SelectItem for Choice {
    type Value = String;
    fn title(&self) -> SharedString {
        self.1.clone().into()
    }
    fn value(&self) -> &String {
        &self.0
    }
}

#[derive(Clone)]
struct OptionItem(Choice, bool, Option<String>);
impl SelectItem for OptionItem {
    type Value = String;
    fn title(&self) -> SharedString {
        self.0.title()
    }
    fn value(&self) -> &String {
        self.0.value()
    }
    fn display_title(&self) -> Option<AnyElement> {
        self.2
            .as_ref()
            .map(|v| div().truncate().child(v.clone()).into_any_element())
    }
    fn disabled(&self) -> bool {
        self.1
    }
}
type Picker = SelectState<Vec<OptionItem>>;

pub(crate) fn field<T: SelectItem + Clone + 'static>(
    state: &Entity<SelectState<Vec<T>>>,
    p: Palette,
) -> Select<Vec<T>> {
    Select::new(state)
        .appearance(false)
        .menu_max_h(unit(280.))
        .bg(p.input)
        .text_color(p.text)
        .font_weight(FontWeight::NORMAL)
        .line_height(crate::ui::text(15.6))
        .border_1()
        .border_color(p.border)
        .rounded(unit(4.))
        .px(unit(10.))
        .h(unit(36.))
        .text_size(crate::ui::text(13.5))
}

type Change = Rc<dyn Fn(Value, &mut Window, &mut App)>;
struct Model {
    picker: Entity<Picker>,
    items: Vec<(Value, String)>,
    unavailable: Vec<Value>,
    change: Change,
}

#[derive(IntoElement)]
pub(crate) struct Dropdown {
    header: Option<(String, String)>,
    compact: bool,
    disabled: bool,
    id: &'static str,
    current: Value,
    options: Vec<(Value, String)>,
    unavailable: Vec<Value>,
    palette: Palette,
    change: Change,
}

impl Dropdown {
    pub(crate) fn sort_header(mut self, name: &str, aria: &str) -> Self {
        self.header = Some((name.to_owned(), aria.to_owned()));
        self
    }
    pub(crate) fn unavailable(mut self, values: Vec<Value>) -> Self {
        self.unavailable = values;
        self
    }
    pub(crate) fn compact(mut self, disabled: bool) -> Self {
        self.compact = true;
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for Dropdown {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let index = self
            .options
            .iter()
            .position(|(v, _)| v == &self.current)
            .map(IndexPath::new);
        let title = index
            .map(|i| self.options[i.row].1.clone())
            .unwrap_or_else(|| self.current.as_str().unwrap_or("—").to_owned());
        let items = || {
            self.options
                .iter()
                .map(|(v, label)| {
                    OptionItem(
                        Choice(v.to_string(), label.clone()),
                        self.unavailable.contains(v),
                        self.header.as_ref().map(|(name, _)| {
                            if matches!(v.as_str(), Some("name-asc" | "name-desc")) {
                                label.clone()
                            } else {
                                name.clone()
                            }
                        }),
                    )
                })
                .collect::<Vec<_>>()
        };
        let model = w.use_keyed_state(self.id, cx, |w, cx: &mut Context<Model>| {
            let picker = cx.new(|cx| SelectState::new(items(), index, w, cx));
            cx.subscribe_in(
                &picker,
                w,
                |model, _, event: &SelectEvent<Vec<OptionItem>>, w, cx| {
                    if let SelectEvent::Confirm(Some(key)) = event
                        && let Ok(value) = serde_json::from_str::<Value>(key)
                        && !model.unavailable.contains(&value)
                        && model.items.iter().any(|(v, _)| v == &value)
                    {
                        (model.change)(value, w, cx);
                    }
                },
            )
            .detach();
            Model {
                picker,
                items: self.options.clone(),
                unavailable: self.unavailable.clone(),
                change: self.change.clone(),
            }
        });
        let picker = model.update(cx, |model, cx| {
            model.change = self.change;
            let changed = model.items != self.options || model.unavailable != self.unavailable;
            if changed
                || model.picker.read(cx).selected_value().map(String::as_str)
                    != index.map(|i| self.options[i.row].0.to_string()).as_deref()
            {
                model.picker.update(cx, |picker, cx| {
                    if changed {
                        picker.set_items(items(), w, cx);
                    }
                    picker.set_selected_index(index, w, cx);
                });
                model.items = self.options.clone();
                model.unavailable = self.unavailable.clone();
            }
            model.picker.clone()
        });
        let header = self.header.as_ref();
        let aria = header.map_or_else(|| title.clone(), |(_, aria)| format!("{aria} · {title}"));
        div()
            .id(self.id)
            .h(unit(if self.compact { 27. } else { 36. }))
            .min_w(unit(if self.compact { 0. } else { 100. }))
            .when(self.compact, |d| d.flex_1())
            .when_some(header, |d, (label, _)| {
                d.ml(unit(-4.))
                    .min_w_0()
                    .w(unit(40. + label.chars().count() as f32 * 11.))
                    .h(unit(22.))
                    .rounded(unit(4.))
                    .hover(|s| s.bg(self.palette.hover))
            })
            .max_w_full()
            .test_support()
            .child(
                field(&picker, self.palette)
                    .accessibility_id(self.id)
                    .accessibility_label(aria)
                    .placeholder(title)
                    .disabled(self.disabled)
                    .when(header.is_some(), |s| {
                        s.h(unit(22.))
                            .min_w_0()
                            .px(unit(4.))
                            .py(unit(2.))
                            .gap(unit(6.))
                            .bg(transparent_black())
                            .border_color(transparent_black())
                            .text_color(self.palette.faint)
                            .text_size(crate::ui::text(11.))
                            .menu_width(unit(190.))
                    })
                    .when(self.compact, |s| {
                        s.h(unit(27.))
                            .min_w_0()
                            .px(unit(3.))
                            .bg(transparent_black())
                            .border_color(transparent_black())
                            .text_color(self.palette.muted)
                            .text_size(crate::ui::text(12.))
                            .menu_width(unit(190.))
                    }),
            )
    }
}

pub(crate) fn select<T: 'static, F: Fn(&mut T, Value, &mut Window, &mut Context<T>) + 'static>(
    id: &'static str,
    current: Value,
    options: Vec<(Value, String)>,
    palette: Palette,
    cx: &Context<T>,
    handler: F,
) -> Dropdown {
    let view = cx.weak_entity();
    Dropdown {
        header: None,
        compact: false,
        unavailable: vec![],
        disabled: false,
        id,
        current,
        options,
        palette,
        change: Rc::new(move |value, w, cx| {
            let _ = view.update(cx, |ws, cx| handler(ws, value, w, cx));
        }),
    }
}
