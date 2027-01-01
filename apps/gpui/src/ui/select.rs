use crate::Palette;
use crate::ui::{button::AlignedText, unit};
use gpui_kit::{
    component::{
        IndexPath,
        select::{Select, SelectDelegate, SelectEvent, SelectItem, SelectState},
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
pub(crate) struct OptionItem(Choice, bool, Option<String>);
impl SelectItem for OptionItem {
    type Value = String;
    fn title(&self) -> SharedString {
        self.0.title()
    }
    fn value(&self) -> &String {
        self.0.value()
    }
    fn display_title(&self) -> Option<AnyElement> {
        let value = self
            .2
            .as_ref()
            .map_or_else(|| self.title(), |v| v.clone().into());
        Some(
            div()
                .id("dropdown-value")
                .test_support()
                .truncate()
                .child(AlignedText::field(value))
                .into_any_element(),
        )
    }
    fn disabled(&self) -> bool {
        self.1
    }
}
pub(crate) struct MenuItems {
    theme_config: bool,
    options: Vec<OptionItem>,
    font: Option<f32>,
}

impl From<Vec<Choice>> for MenuItems {
    fn from(items: Vec<Choice>) -> Self {
        Self {
            theme_config: false,
            options: items
                .into_iter()
                .map(|choice| OptionItem(choice, false, None))
                .collect(),
            font: None,
        }
    }
}

impl MenuItems {
    pub(crate) fn index(index: usize) -> IndexPath {
        IndexPath::new(0).section(index)
    }
}

impl SelectDelegate for MenuItems {
    type Item = OptionItem;

    // The native select paints hover and keyboard focus outside the label.
    // Section spacing keeps the gap outside that hit area too.
    fn sections_count(&self, _: &App) -> usize {
        self.options.len()
    }
    fn render_section_header(&self, _: usize, _: &mut Window, _: &mut App) -> Option<AnyElement> {
        Some(div().w(unit(1.)).h(unit(2.)).flex_none().into_any_element())
    }
    fn items_count(&self, section: usize) -> usize {
        usize::from(section < self.options.len())
    }

    fn item(&self, ix: IndexPath) -> Option<&Self::Item> {
        self.options.get(ix.section).filter(|_| ix.row == 0)
    }

    fn position<V: PartialEq>(&self, value: &V) -> Option<IndexPath>
    where
        Self::Item: SelectItem<Value = V>,
    {
        self.options.position(value).map(|ix| Self::index(ix.row))
    }

    fn render_item(
        &self,
        ix: IndexPath,
        item: &OptionItem,
        checked: bool,
        w: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let p = *cx.global::<Palette>();
        // The context-menu skins override the generic selected color. Only
        // light-skin.css restores --accent-highlight on the checked option.
        let color = if self.theme_config && checked && !p.dark {
            p.highlight
        } else {
            p.menu_text
        };
        let font = self.font.unwrap_or_else(|| super::field_font_size(p, w));
        Some(
            div()
                .id(("dropdown-option", ix.section))
                .test_support()
                .flex()
                .w_full()
                .min_w_0()
                .items_center()
                .h(unit(18.))
                .gap(unit(8.))
                .text_size(super::text(if self.theme_config {
                    font
                } else {
                    font.min(12.)
                }))
                .text_color(color)
                .when(self.theme_config, |row| row.font_weight(FontWeight::NORMAL))
                .when(checked, |row| row.font_weight(FontWeight::MEDIUM))
                .when(item.disabled(), |row| row.opacity(0.45))
                .child(div().size(unit(14.)).flex_none().when(checked, |slot| {
                    slot.child(
                        div()
                            .id("dropdown-checked")
                            .size_full()
                            .child(super::icon("app-check", 14., color))
                            .test_support(),
                    )
                }))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .truncate()
                        .child(AlignedText::button(item.title())),
                )
                .into_any_element(),
        )
    }
}

type Picker = SelectState<MenuItems>;

fn field(state: &Entity<Picker>, p: Palette) -> Select<MenuItems> {
    Select::new(state)
        .appearance(false)
        .menu_max_h(unit(320.))
        .bg(p.input)
        .text_color(p.text)
        .font_weight(FontWeight::NORMAL)
        .line_height(crate::ui::text(15.6))
        .border_1()
        .border_color(p.border)
        .rounded(unit(4.))
        .px(unit(10.))
        .h(unit(36.))
        .text_size(crate::ui::text(13.))
}

type Change = Rc<dyn Fn(Value, &mut Window, &mut App)>;
struct Model {
    trigger: FocusHandle,
    dpr: f32,
    picker: Entity<Picker>,
    disabled: bool,
    header: Option<String>,
    items: Vec<(Value, String)>,
    font: Option<f32>,
    unavailable: Vec<Value>,
    change: Change,
}

#[derive(Clone, Copy, PartialEq)]
enum FieldStyle {
    Standard,
    PromptLabel,
    IconPicker(Pixels),
    ThemeConfig,
    Pane,
    Compact,
    Inline {
        max: u16,
        icon: Option<&'static str>,
    },
    Toolbar,
    TransferToolbar,
    Panel,
}

#[derive(IntoElement)]
pub(crate) struct Dropdown {
    autofocus: bool,
    aria_label: Option<&'static str>,
    header: Option<(String, String)>,
    style: FieldStyle,
    disabled: bool,
    id: &'static str,
    current: Value,
    options: Vec<(Value, String)>,
    unavailable: Vec<Value>,
    palette: Palette,
    change: Change,
}

impl Dropdown {
    /// Keep the trigger square while allowing the popup to show the full option labels.
    pub(crate) fn icon_picker(mut self, w: &Window) -> Self {
        let width = self.options.iter().fold(unit(144.), |width, (_, option)| {
            width.max(label_width(w, option, 12.) + unit(14. + 8. + 16. + 8.) + px(2.))
        });
        self.style = FieldStyle::IconPicker(width.min(w.viewport_size().width - unit(16.)));
        self
    }

    pub(crate) fn aria_label(mut self, label: &'static str) -> Self {
        self.aria_label = Some(label);
        self
    }

    pub(crate) fn theme_config(mut self) -> Self {
        self.style = FieldStyle::ThemeConfig;
        self
    }

    pub(crate) fn autofocus(mut self) -> Self {
        self.autofocus = true;
        self
    }

    pub(crate) fn sort_header(mut self, name: &str, aria: &str) -> Self {
        self.header = Some((name.to_owned(), aria.to_owned()));
        self
    }
    pub(crate) fn unavailable(mut self, values: Vec<Value>) -> Self {
        self.unavailable = values;
        self
    }
    pub(crate) fn pane(mut self, disabled: bool) -> Self {
        self.style = FieldStyle::Pane;
        self.disabled(disabled)
    }
    pub(crate) fn inline_value(
        mut self,
        max: u16,
        icon: Option<&'static str>,
        disabled: bool,
    ) -> Self {
        self.style = FieldStyle::Inline { max, icon };
        self.disabled(disabled)
    }
    pub(crate) fn compact(mut self, disabled: bool) -> Self {
        self.style = FieldStyle::Compact;
        self.disabled(disabled)
    }
    pub(crate) fn panel(mut self, disabled: bool) -> Self {
        self.style = FieldStyle::Panel;
        self.disabled(disabled)
    }
    pub(crate) fn toolbar(mut self, disabled: bool) -> Self {
        self.style = FieldStyle::Toolbar;
        self.disabled(disabled)
    }
    pub(crate) fn transfer_toolbar(mut self, disabled: bool) -> Self {
        self.style = FieldStyle::TransferToolbar;
        self.disabled(disabled)
    }
    pub(crate) fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

fn label_width(w: &Window, label: &str, font: f32) -> Pixels {
    let mut style = w.text_style();
    style.font_weight = FontWeight::NORMAL;
    w.text_system()
        .shape_line(
            label.to_owned().into(),
            super::text(font).to_pixels(w.rem_size()),
            &[style.to_run(label.len())],
            None,
        )
        .width()
        .ceil()
}

impl RenderOnce for Dropdown {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let index = self
            .options
            .iter()
            .position(|(v, _)| v == &self.current)
            .map(MenuItems::index);
        let title = index
            .map(|i| self.options[i.section].1.clone())
            .unwrap_or_else(|| self.current.as_str().unwrap_or("—").to_owned());
        let font = if self.style == FieldStyle::Panel {
            Some(12.)
        } else if matches!(
            self.style,
            FieldStyle::Toolbar | FieldStyle::TransferToolbar
        ) {
            Some(super::small_control_font_size(self.palette, w))
        } else if self.header.is_some() || self.style == FieldStyle::Pane {
            Some(11.)
        } else {
            (self.style == FieldStyle::Compact).then_some(12.)
        };
        let items = || MenuItems {
            theme_config: self.style == FieldStyle::ThemeConfig,
            font,
            options: self
                .options
                .iter()
                .map(|(v, label)| {
                    OptionItem(
                        Choice(v.to_string(), label.clone()),
                        self.unavailable.contains(v),
                        if matches!(self.style, FieldStyle::IconPicker(_)) {
                            Some(String::new())
                        } else {
                            self.header.as_ref().map(|(name, _)| {
                                if matches!(v.as_str(), Some("name-asc" | "name-desc")) {
                                    label.clone()
                                } else {
                                    name.clone()
                                }
                            })
                        },
                    )
                })
                .collect::<Vec<_>>(),
        };
        let model = w.use_keyed_state(self.id, cx, |w, cx: &mut Context<Model>| {
            let picker = cx.new(|cx| SelectState::new(items(), index, w, cx));
            if self.autofocus && !self.disabled {
                picker.read(cx).focus_handle(cx).focus(w, cx);
            }
            cx.subscribe_in(
                &picker,
                w,
                |model, _, event: &SelectEvent<MenuItems>, w, cx| {
                    if let SelectEvent::Confirm(Some(key)) = event
                        && !model.disabled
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
                trigger: picker.read(cx).focus_handle(cx),
                dpr: super::control_dpr(w.scale_factor()),
                picker,
                disabled: self.disabled,
                header: self.header.as_ref().map(|(name, _)| name.clone()),
                items: self.options.clone(),
                font,
                unavailable: self.unavailable.clone(),
                change: self.change.clone(),
            }
        });
        let picker = model.update(cx, |model, cx| {
            let dpr = super::control_dpr(w.scale_factor());
            let rescaled = std::mem::replace(&mut model.dpr, dpr) != dpr;
            model.change = self.change;
            model.disabled = self.disabled;
            let header = self.header.as_ref().map(|(name, _)| name);
            let changed = model.font != font
                || model.items != self.options
                || model.unavailable != self.unavailable
                || model.header.as_ref() != header;
            if changed
                || model.picker.read(cx).selected_value().map(String::as_str)
                    != index
                        .map(|i| self.options[i.section].0.to_string())
                        .as_deref()
            {
                model.picker.update(cx, |picker, cx| {
                    if changed {
                        picker.set_items(items(), w, cx);
                    }
                    picker.set_selected_index(index, w, cx);
                });
                model.header = header.cloned();
                model.font = font;
                model.items = self.options.clone();
                model.unavailable = self.unavailable.clone();
            } else if rescaled
                && !self.disabled
                && model.picker.read(cx).focus_handle(cx) != model.trigger
            {
                // Remeasuring rows changes the scroll extent. Keep End pinned
                // without committing a value or moving a mid-list highlight.
                let picker = model.picker.clone();
                let last = model
                    .items
                    .iter()
                    .rposition(|(v, _)| !model.unavailable.contains(v))
                    .map(MenuItems::index);
                let focus = picker.read(cx).focus_handle(cx);
                if last.is_some() && picker.read(cx).selected_index(cx) == last {
                    w.defer(cx, move |w, cx| {
                        if focus.contains_focused(w, cx)
                            && picker.read(cx).selected_index(cx) == last
                            && picker.read(cx).focus_handle(cx) == focus
                        {
                            focus.dispatch_action(&gpui_kit::base::actions::SelectLast, w, cx);
                        }
                    });
                }
            }
            model.picker.clone()
        });
        let aria = match (self.aria_label, &self.header) {
            (Some(label), _) => label.into(),
            (_, Some((_, aria))) => format!("{aria} · {title}").into(),
            _ => SharedString::from(title.clone()),
        };
        Trigger {
            font,
            id: self.id.into(),
            picker,
            palette: self.palette,
            header: self.header.map(|(name, _)| {
                let label = if matches!(self.current.as_str(), Some("name-asc" | "name-desc")) {
                    title.clone()
                } else {
                    name
                };
                // Auto-width context menu with a check slot, gap and horizontal padding.
                let menu = self.options.iter().fold(unit(144.), |width, (_, option)| {
                    width.max(label_width(w, option, 11.) + unit(14. + 8. + 16. + 8.) + px(2.))
                });
                (label, menu)
            }),
            style: self.style,
            disabled: self.disabled,
            title: title.into(),
            aria,
        }
    }
}

#[derive(IntoElement)]
pub(crate) struct Trigger {
    font: Option<f32>,
    id: SharedString,
    picker: Entity<Picker>,
    palette: Palette,
    header: Option<(String, Pixels)>,
    style: FieldStyle,
    disabled: bool,
    title: SharedString,
    aria: SharedString,
}

pub(crate) fn form_field<T: Into<SharedString>>(
    picker: &Entity<Picker>,
    palette: Palette,
    label: &'static str,
    placeholder: T,
    disabled: bool,
) -> Trigger {
    Trigger {
        font: None,
        id: format!("form-select-{}", picker.entity_id()).into(),
        picker: picker.clone(),
        palette,
        header: None,
        style: FieldStyle::Standard,
        disabled,
        title: placeholder.into(),
        aria: label.into(),
    }
}

impl Trigger {
    /// Render an unmatched value as a normal trigger label. Keep selection
    /// empty so opening the popup never checks a synthetic option.
    pub(crate) fn prompt_label(mut self) -> Self {
        self.style = FieldStyle::PromptLabel;
        self
    }
}

impl RenderOnce for Trigger {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let picker = self.picker;
        let prompt =
            self.style == FieldStyle::PromptLabel && picker.read(cx).selected_value().is_none();
        // SelectState exposes the list focus handle only while its popup is open.
        let focus = picker.read(cx).focus_handle(cx);
        let state = w.use_keyed_state(("dropdown-focus", picker.entity_id()), cx, |_, _| {
            (focus.clone(), false)
        });
        let open = state.update(cx, |(trigger, previous), cx| {
            let open = focus != *trigger;
            if open
                && !*previous
                && !self.disabled
                && !matches!(self.style, FieldStyle::IconPicker(_))
            {
                w.defer(cx, move |w, cx| {
                    if focus.contains_focused(w, cx) {
                        focus.dispatch_action(&gpui_kit::base::actions::SelectFirst, w, cx);
                    }
                });
            }
            *previous = open;
            open
        });
        let header = self.header.as_ref();
        let icon_picker = match self.style {
            FieldStyle::IconPicker(width) => Some(width),
            _ => None,
        };
        let compact = self.style == FieldStyle::Compact;
        let panel = self.style == FieldStyle::Panel;
        let transfer = self.style == FieldStyle::TransferToolbar;
        let toolbar = self.style == FieldStyle::Toolbar || panel || transfer;
        let pane = self.style == FieldStyle::Pane;
        let inline = match self.style {
            FieldStyle::Inline { max, icon } => Some((max, icon)),
            _ => None,
        };
        let leading = inline.and_then(|(_, icon)| icon);
        let standard = header.is_none() && !compact && inline.is_none();
        let p = self.palette;
        let hover_border = if self.style == FieldStyle::ThemeConfig {
            p.outline
        } else {
            p.field_hover_border()
        };
        let (height, inset, arrow) = if icon_picker.is_some() {
            (36., 9., 16.)
        } else if pane {
            (22., 6., 12.)
        } else if panel {
            (32., 10., 16.)
        } else if toolbar {
            (28., 8., 14.)
        } else if standard {
            (36., 10., 16.)
        } else if inline.is_some() {
            (27., 5., 9.)
        } else if compact {
            (27., 4., 12.)
        } else {
            (34., 5., 10.)
        };
        let angle = w.with_element_namespace(self.id.clone(), |w| {
            base::transition(
                "dropdown-arrow",
                if open { 0.5f32 } else { 0. },
                base::Transition::new(std::time::Duration::from_millis(150))
                    .ease(crate::motion::ease_out),
                w,
                cx,
            )
        });
        let focused = (standard || inline.is_some())
            && !self.disabled
            && (open || picker.read(cx).focus_handle(cx).contains_focused(w, cx));
        let font = if inline.is_some() {
            9.
        } else {
            self.font.unwrap_or_else(|| super::field_font_size(p, w))
        };
        div()
            .id(self.id.clone())
            .relative()
            .h(unit(height))
            .min_w(unit(if compact || toolbar || pane || inline.is_some() {
                0.
            } else {
                100.
            }))
            .when(standard, |d| {
                d.rounded(unit(4.))
                    .border_1()
                    .border_color(p.border)
                    .bg(if toolbar && !transfer {
                        p.card
                    } else {
                        p.input
                    })
                    .when(!self.disabled && !focused, |d| {
                        d.hover(move |s| s.border_color(hover_border))
                    })
                    .when(focused, |d| p.focused_field(d, "dropdown-focus-inset"))
            })
            .when(compact || toolbar, |d| d.flex_1())
            .when(icon_picker.is_some(), |d| {
                d.flex_none().min_w_0().w(unit(36.))
            })
            .when_some(inline, |d, (max, icon)| {
                let width = label_width(w, &self.title, font);
                d.w((width + unit(if icon.is_some() { 34. } else { 8. })).min(unit(max as f32)))
                    .min_w(unit(20.))
                    .when(icon.is_some(), |d| d.flex_shrink_0())
                    .rounded(unit(4.))
                    .border_1()
                    .border_color(transparent_black())
                    .when(!self.disabled, |d| {
                        d.hover(|h| h.bg(p.hover).border_color(p.border))
                    })
                    .when(focused, |d| {
                        p.focused_field(d.bg(p.hover), "dropdown-focus-inset")
                    })
            })
            .when_some(header, |d, (label, _)| {
                // ManagerSortHeader sizes to the displayed name column,
                // including the direction suffix only for a name sort.
                let width = label_width(w, label, font);
                d.ml(unit(-4.))
                    .min_w_0()
                    .w(width + unit(8. + 6. + arrow) + px(2.))
                    .rounded(unit(4.))
                    .hover(|s| s.bg(self.palette.hover))
                    .when(open, |d| {
                        p.focused_field(d, "dropdown-focus-inset")
                            .bg(transparent_black())
                    })
            })
            .max_w_full()
            .test_support()
            .child(
                field(&picker, self.palette)
                    .accessibility_id(self.id)
                    .accessibility_label(self.aria)
                    .placeholder(if prompt {
                        SharedString::default()
                    } else {
                        self.title.clone()
                    })
                    .disabled(self.disabled)
                    // Select forces an XSmall muted icon. Reserve its slot and paint FileTerm's arrow above it.
                    .icon(
                        component::Icon::new(component::IconName::ChevronDown)
                            .invisible()
                            .min_w(unit(arrow + if standard { 4. } else { 0. }))
                            .when(
                                inline.is_some() || header.is_some() || icon_picker.is_some(),
                                |i| i.hidden(),
                            ),
                    )
                    .text_size(super::text(font))
                    // Select wraps the input in an auto-height div. A percentage height
                    // there collapses to the line box instead of filling the bordered trigger.
                    .when(standard, |s| {
                        s.border_0()
                            .py_0()
                            .h(unit(height) - px(2.))
                            .bg(transparent_black())
                    })
                    .when_some(icon_picker, |s, width| {
                        s.min_w_0().px_0().gap_0().menu_width(width)
                    })
                    .when(pane, |s| {
                        s.min_w_0()
                            .py_0()
                            .px(unit(7.))
                            .gap(unit(4.))
                            .line_height(unit(14.))
                            .text_color(if focused { p.highlight } else { p.faint })
                            .menu_width(unit(if p.zh { 126. } else { 184. }))
                    })
                    .when(toolbar, |s| {
                        s.min_w_0()
                            .px(unit(8.))
                            .when(!transfer, |s| s.font_weight(FontWeight::SEMIBOLD))
                    })
                    .when_some(header, |s, (_, width)| {
                        s.h(unit(height))
                            .min_w_0()
                            .pl(unit(4.))
                            .pr(unit(4. + 6. + arrow))
                            .py(unit(2.))
                            .gap_0()
                            .bg(transparent_black())
                            .border_color(transparent_black())
                            .text_color(self.palette.faint)
                            .menu_width(*width)
                    })
                    .when(inline.is_some(), |s| {
                        s.h(unit(height) - px(2.))
                            .min_w_0()
                            .py_0()
                            .gap_0()
                            .pl(unit(if leading.is_some() { 16. } else { 2. }))
                            .pr(unit(if leading.is_some() { 14. } else { 2. }))
                            .font_weight(FontWeight::NORMAL)
                            .bg(transparent_black())
                            .border_color(transparent_black())
                            .text_color(if leading.is_some() { p.text } else { p.faint })
                            .menu_width(unit(190.))
                    })
                    .when(compact, |s| {
                        s.h(unit(height))
                            .min_w_0()
                            .px(unit(3.))
                            .bg(transparent_black())
                            .border_color(transparent_black())
                            .text_color(self.palette.muted)
                            .menu_width(unit(190.))
                    }),
            )
            .when(prompt, |d| {
                d.child(
                    div()
                        .id("dropdown-prompt")
                        .aria_label(self.title.clone())
                        .test_support()
                        .absolute()
                        .left(unit(inset))
                        .right(unit(inset + arrow + 8.))
                        .top_0()
                        .bottom_0()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .overflow_hidden()
                        .text_color(p.text)
                        .text_size(super::text(font))
                        .font_weight(FontWeight::NORMAL)
                        .line_height(super::text(15.6))
                        .when(self.disabled, |d| d.opacity(0.55))
                        .child(div().truncate().child(AlignedText::field(self.title))),
                )
            })
            .when_some(leading, |d, name| {
                d.child(
                    div()
                        .absolute()
                        .top(unit(8.5) - px(1.))
                        .left(unit(5.) - px(1.))
                        .size(unit(10.))
                        .child(super::icon(name, 10., p.faint)),
                )
            })
            .when(inline.is_none() || leading.is_some(), |d| {
                d.child(
                    div()
                        .id("dropdown-chevron")
                        .absolute()
                        .right(unit(inset))
                        .top(unit(
                            (height - arrow) / 2.
                                - if standard || inline.is_some() { 1. } else { 0. },
                        ))
                        .size(unit(arrow))
                        .when(self.disabled, |d| d.opacity(0.55))
                        .child(
                            super::icon(
                                "app-chevron-down",
                                arrow,
                                if header.is_some() {
                                    p.faint
                                } else if pane && focused {
                                    p.highlight
                                } else {
                                    p.muted
                                },
                            )
                            .with_transformation(Transformation::rotate(percentage(angle))),
                        )
                        .test_support(),
                )
            })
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
        autofocus: false,
        aria_label: None,
        header: None,
        style: FieldStyle::Standard,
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

#[cfg(test)]
mod tests {
    use super::{Palette, select};
    use gpui_kit::{Window, div, prelude::*, px, test::TestWindowExt};
    use serde_json::Value;

    #[gpui_kit::test]
    fn form_selection_preserves_raw_ids_on_cancel_and_relabel(cx: &mut gpui_kit::TestAppContext) {
        use super::{Choice, MenuItems, Picker, form_field};
        use gpui_kit::Entity;
        struct Form(Entity<Picker>);
        impl Render for Form {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                form_field(&self.0, *cx.global::<Palette>(), "Type", "", false)
            }
        }
        let items = |label: &str| {
            MenuItems::from(vec![
                Choice("ssh".into(), "SSH".into()),
                Choice("http".into(), label.into()),
            ])
        };
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_global(Palette::new("fileterm-light")));
        let (form, cx) = cx.add_window_view(|w, cx| {
            Form(cx.new(|cx| Picker::new(items("HTTP 隧道"), Some(MenuItems::index(1)), w, cx)))
        });
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("dropdown-chevron", cx);
            w.render_frame(cx);
        });
        cx.simulate_keystrokes("home escape");
        cx.update(|w, cx| {
            let picker = form.read(cx).0.clone();
            assert_eq!(picker.read(cx).selected_value().unwrap(), "http");
            picker.update(cx, |state, cx| {
                state.set_items(items("HTTP tunnel"), w, cx);
                state.set_selected_value(&"http".to_owned(), w, cx);
            });
            w.render_frame(cx);
            assert_eq!(picker.read(cx).selected_value().unwrap(), "http");
            w.click("dropdown-chevron", cx);
            w.render_frame(cx);
        });
        cx.simulate_keystrokes("enter");
        cx.update(|_, cx| assert_eq!(form.read(cx).0.read(cx).selected_value().unwrap(), "ssh"));
    }

    #[gpui_kit::test]
    fn pane_value_and_chevron_share_the_trigger_center(cx: &mut gpui_kit::TestAppContext) {
        struct Pane;
        impl Render for Pane {
            fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
                div().w(px(92.)).child(
                    select(
                        "mode",
                        false.into(),
                        vec![
                            (false.into(), "本地文件".into()),
                            (true.into(), "远程目录树".into()),
                        ],
                        Palette::new("fileterm-light"),
                        cx,
                        |_, _, _, _| {},
                    )
                    .pane(false),
                )
            }
        }
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_global(Palette::new("fileterm-light")));
        let (_, cx) = cx.add_window_view(|_, _| Pane);
        cx.update(|w, cx| {
            for open in [false, true] {
                if open {
                    w.click("mode", cx);
                }
                w.render_frame(cx);
                let bounds = w.find("mode").bounds();
                assert_eq!(bounds.size.height, px(22.));
                for id in ["dropdown-value", "dropdown-chevron"] {
                    assert!(
                        (w.find(id).bounds().center().y - bounds.center().y).abs() <= px(0.5),
                        "{id}"
                    );
                }
            }
        });
    }

    struct Sample(Value);
    impl Render for Sample {
        fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            div().w(px(200.)).child(
                select(
                    "sample-select",
                    self.0.clone(),
                    vec![
                        (0.into(), "Disabled".into()),
                        (1.into(), "One".into()),
                        (2.into(), "Two".into()),
                    ],
                    Palette::new("fileterm-light"),
                    cx,
                    |owner, value, _, cx| {
                        owner.0 = value;
                        cx.notify();
                    },
                )
                .unavailable(vec![0.into()]),
            )
        }
    }

    #[gpui_kit::test]
    fn opening_keeps_trigger_size_and_keyboard_selection(cx: &mut gpui_kit::TestAppContext) {
        cx.update(gpui_kit::init);
        cx.update(|cx| cx.set_global(Palette::new("fileterm-light")));
        let (view, cx) = cx.add_window_view(|_, _| Sample(1.into()));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let bounds = w.find("sample-select").bounds();
            assert_eq!(bounds.size.height, px(36.));
            let arrow = w.find("dropdown-chevron").bounds();
            assert_eq!(arrow.size.width, px(16.));
            assert_eq!(arrow.center().y, bounds.center().y);
            assert!(
                (w.find("dropdown-value").bounds().center().y - bounds.center().y).abs() <= px(0.5)
            );
            assert_eq!(bounds.right() - arrow.right(), px(11.));
            assert!(w.try_find("dropdown-focus-inset").is_none());
            w.click("dropdown-chevron", cx);
            w.render_frame(cx);
            assert_eq!(w.find("sample-select").bounds(), bounds);
            let inset = w.find("dropdown-focus-inset").bounds();
            assert_eq!(inset.center(), bounds.center());
            assert_eq!(inset.size.width, bounds.size.width - px(2.));
            assert_eq!(inset.size.height, bounds.size.height - px(2.));
            assert_eq!(w.find("dropdown-chevron").bounds(), arrow);
            w.render_frame(cx);
            let check = w.find("dropdown-checked").bounds();
            assert_eq!(check.size.width, px(14.));
            assert!(check.right() < bounds.center().x);
            let selected = w.find(("dropdown-option", 1usize)).bounds();
            let next = w.find(("dropdown-option", 2usize)).bounds();
            assert_eq!(next.top() - selected.top(), px(28.));
        });
        cx.simulate_keystrokes("down enter");
        cx.update(|_, cx| assert_eq!(view.read(cx).0, 2));
        for (keys, expected) in [
            ("escape", 2),
            ("down up escape", 2),
            ("enter", 1),
            ("end enter", 2),
            ("home enter", 1),
            ("up enter", 2),
            ("end down enter", 1),
            ("down space", 2),
        ] {
            cx.update(|w, cx| {
                w.render_frame(cx);
                w.click("sample-select", cx);
                w.render_frame(cx);
                w.render_frame(cx);
            });
            cx.simulate_keystrokes(keys);
            cx.update(|_, cx| assert_eq!(view.read(cx).0, expected, "{keys}"));
        }
    }
}
