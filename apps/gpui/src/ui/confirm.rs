use super::{Palette, PanelButton, text};
use crate::ui::unit;
use gpui_kit::{component::dialog::AlertDialog, prelude::*, *};

use gpui_kit::component::{
    Disableable, FocusableExt,
    button::{ButtonVariant, ButtonVariants},
    dialog::{Cancel, Confirm, DialogEntrance},
};

// Override the toolkit's window-height slide for both dialogs and alerts.
pub(crate) const ENTRANCE: DialogEntrance = DialogEntrance::None;

// .modal-card, .ft-dialog and .confirm-action-dialog have distinct silhouettes.
pub(crate) const FORM_RADIUS: f32 = 16.;
pub(crate) const DIALOG_RADIUS: f32 = 14.;
const CONFIRM_RADIUS: f32 = 18.;

pub struct Confirmation {
    dialog: AlertDialog,
    footer: Actions,
}

#[derive(IntoElement)]
struct Actions {
    ok: SharedString,
    cancel: SharedString,
    cancel_focus: Option<FocusHandle>,
    variant: ButtonVariant,
    form: bool,
    extra: Option<AnyElement>,
    trailing: Option<AnyElement>,
    disabled: bool,
    submitting: bool,
}

impl FluentBuilder for Confirmation {}

fn compact(width: Pixels) -> bool {
    super::design(width) <= 640.
}

impl Confirmation {
    pub fn child(mut self, child: impl IntoElement) -> Self {
        self.dialog = self.dialog.child(child);
        self
    }

    // A scrolling body owns its padding so the scroll track meets the header and footer.
    pub fn scroll_body(mut self, content: impl IntoElement) -> Self {
        self.dialog = self.dialog.gap(unit(0.)).child(content);
        self
    }

    pub fn on_cancel(
        mut self,
        callback: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> Self {
        self.dialog = self.dialog.on_cancel(callback);
        self
    }

    pub fn in_window(mut self, w: &Window) -> Self {
        if compact(w.viewport_size().width) {
            self.dialog = self
                .dialog
                .width(unit(360.))
                .rounded(unit(16.))
                .px(unit(20.))
                .pt(unit(20.));
        }
        self
    }

    // Key import uses a form body inside Tauri's confirmation shell.
    pub fn confirmation_corners(mut self, w: &Window) -> Self {
        if !compact(w.viewport_size().width) {
            self.dialog = self.dialog.rounded(unit(CONFIRM_RADIUS));
        }
        self
    }

    pub fn ok_disabled(mut self, disabled: bool) -> Self {
        self.footer.disabled = disabled;
        self
    }
    pub(crate) fn submitting(mut self, busy: bool) -> Self {
        self.footer.submitting = busy;
        self.dialog = self.dialog.keyboard(!busy);
        self
    }

    pub fn ok_text(mut self, label: impl Into<SharedString>) -> Self {
        self.footer.ok = label.into();
        self
    }
    pub(crate) fn cancel_focus(mut self, focus: FocusHandle) -> Self {
        self.footer.cancel_focus = Some(focus);
        self
    }
    pub fn cancel_text(mut self, label: impl Into<SharedString>) -> Self {
        self.footer.cancel = label.into();
        self
    }
    pub fn custom_footer(self, footer: impl IntoElement) -> AlertDialog {
        self.dialog.footer(footer).on_ok(|_, _, _| false)
    }
    pub fn trailing(mut self, button: impl IntoElement) -> Self {
        self.footer.trailing = Some(button.into_any_element());
        self
    }
    pub fn extra(mut self, button: impl IntoElement) -> Self {
        self.footer.extra = Some(button.into_any_element());
        self
    }

    pub fn ok_variant(mut self, variant: ButtonVariant) -> Self {
        self.footer.variant = variant;
        self
    }
    pub fn on_ok(
        self,
        callback: impl Fn(&ClickEvent, &mut Window, &mut App) -> bool + 'static,
    ) -> AlertDialog {
        self.dialog.footer(self.footer).on_ok(callback)
    }
}

pub(crate) fn group(p: Palette, title: &'static str) -> Div {
    fieldset(p, title, 14.)
}

pub(crate) fn fieldset(p: Palette, title: &'static str, font_size: f32) -> Div {
    div()
        .relative()
        .flex()
        .flex_col()
        .flex_none()
        .min_w_0()
        .pb(unit(14.))
        .px(unit(16.))
        .gap(unit(10.))
        .child(
            div()
                .absolute()
                .inset_0()
                .top(text(9.))
                .border_1()
                .border_color(p.border_default),
        )
        .child(
            div()
                .id(title)
                .self_start()
                .flex_none()
                .whitespace_normal()
                .max_w_full()
                .px(unit(8.))
                .bg(p.modal)
                .text_size(text(font_size))
                .line_height(text(18.))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title)
                .test_support(),
        )
}

// Both file elevation and container sudo use RootAccessModal in the renderer.
pub(crate) fn ssh_login(p: Palette, zh: bool, login: String) -> Div {
    div()
        .flex()
        .justify_between()
        .items_center()
        .gap(unit(8.))
        .px(unit(10.))
        .py(unit(7.))
        .line_height(text(18.))
        .bg(p.input)
        .rounded(unit(4.))
        .border_1()
        .border_color(p.border)
        .child(div().text_color(p.muted).child(crate::tr(
            zh,
            "当前 SSH 登录用户",
            "Current SSH login user",
        )))
        .child(
            div()
                .min_w_0()
                .truncate()
                .font_family(if cfg!(windows) {
                    "Consolas"
                } else {
                    "JetBrains Mono"
                })
                .font_weight(FontWeight::SEMIBOLD)
                .child(login),
        )
}

pub(crate) fn access_note(p: Palette, zh: bool, hint: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap(unit(8.))
        .p(unit(10.))
        .mb(unit(16.))
        .line_height(text(16.))
        .border_1()
        .border_color(p.outline.opacity(0.25))
        .bg(p.outline.opacity(0.07))
        .child(
            div()
                .font_weight(FontWeight::SEMIBOLD)
                .child(crate::tr(zh, "说明", "Note")),
        )
        .child(div().whitespace_normal().text_color(p.muted).child(hint))
}

/// List and multi-step dialogs keep their own content and cancellation logic.
pub(crate) fn panel_dialog(
    dialog: gpui_kit::component::dialog::Dialog,
    p: Palette,
    w: &Window,
    width: f32,
) -> gpui_kit::component::dialog::Dialog {
    dialog
        .close_button(false)
        .entrance(ENTRANCE)
        .centered()
        .width((w.viewport_size().width - unit(32.)).clamp(unit(240.), unit(width)))
        .bg(p.modal)
        .rounded(unit(DIALOG_RADIUS))
        .pt(unit(0.))
        .px(unit(16.))
        .overflow_hidden()
}

pub(crate) fn heading(
    p: Palette,
    title: impl Into<SharedString>,
    glyph: Option<&'static str>,
) -> Div {
    div()
        .flex()
        .items_center()
        .gap(unit(8.))
        .h(unit(44.))
        .mx(-unit(16.))
        .px(unit(16.))
        // A square header background paints over the rounded parent in GPUI.
        .border_b_1()
        .border_color(p.border)
        .text_color(p.text)
        .text_size(text(13.))
        .font_weight(FontWeight::MEDIUM)
        .when_some(glyph, |d, g| d.child(crate::icon(g, 16., p.faint)))
        .child(title.into())
}

pub(crate) fn closable_heading(
    p: Palette,
    title: impl Into<SharedString>,
    glyph: Option<&'static str>,
    busy: bool,
) -> Div {
    heading(p, title, glyph).when(!busy, |d| {
        d.child(div().flex_1())
            .child(base::DialogClose::new().trigger(|button| p.style_close(button, false)))
    })
}

pub(crate) fn form(
    dialog: AlertDialog,
    w: &Window,
    cx: &App,
    title: impl Into<SharedString>,
    glyph: Option<&'static str>,
    width: f32,
    busy: bool,
) -> Confirmation {
    let p = *cx.global::<Palette>();
    let header = closable_heading(p, title, glyph, busy);
    form_with_header(dialog, w, cx, header, width, busy)
}

pub(crate) fn form_with_header(
    dialog: AlertDialog,
    w: &Window,
    cx: &App,
    header: Div,
    width: f32,
    busy: bool,
) -> Confirmation {
    let mut result = action(dialog, cx, header, None::<Div>);
    result.footer.form = true;
    result.dialog = result
        .dialog
        .gap(unit(16.))
        .width((w.viewport_size().width - unit(32.)).clamp(unit(240.), unit(width)))
        .pt(unit(0.))
        .px(unit(16.))
        .rounded(unit(FORM_RADIUS))
        .pb(unit(10.))
        .overflow_hidden()
        .keyboard(!busy);
    result.ok_disabled(busy)
}

pub(crate) fn form_actions(p: Palette) -> Div {
    div()
        .flex()
        .flex_none()
        .flex_wrap()
        .items_center()
        .justify_end()
        .gap(unit(10.))
        .px(unit(16.))
        .pt(unit(8.))
        .pb(unit(10.))
        .border_t_1()
        .border_color(p.border)
}

fn dialog_button_colors(p: Palette, variant: ButtonVariant) -> (Hsla, Hsla, Hsla) {
    match variant {
        ButtonVariant::Danger => (p.on_danger, p.danger_action, transparent_black()),
        ButtonVariant::Primary => (p.on_accent, p.accent, transparent_black()),
        _ => (
            p.secondary_colors()[3],
            p.secondary_colors()[0],
            p.secondary_border(),
        ),
    }
}

pub(crate) fn dialog_button(
    cx: &App,
    p: Palette,
    id: &'static str,
    label: impl Into<SharedString>,
    variant: ButtonVariant,
) -> gpui_kit::component::button::Button {
    let (fg, bg, border) = dialog_button_colors(p, variant);
    let variant = if variant == ButtonVariant::Secondary {
        let [_, hover, active, _] = p.secondary_colors();
        ButtonVariant::Custom(
            gpui_kit::component::button::ButtonCustomVariant::new(cx)
                .foreground(fg)
                .hover(hover)
                .active(active),
        )
    } else {
        variant
    };
    p.action_button(id)
        .with_variant(variant)
        .panel_label(label)
        .text_color(fg)
        .bg(bg)
        .border_1()
        .border_color(border)
        .min_w(unit(68.))
        .px(unit(14.))
}

impl RenderOnce for Actions {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = *cx.global::<Palette>();

        let narrow = compact(w.viewport_size().width);
        let mut button = |id: &'static str,
                          label: SharedString,
                          variant,
                          action: Box<dyn Action>| {
            let initial = self.cancel_focus.as_ref().filter(|_| id == "cancel");
            let focus = initial.cloned().unwrap_or_else(|| {
                w.use_keyed_state(id, cx, |_, cx| cx.focus_handle())
                    .read(cx)
                    .clone()
            });
            dialog_button(cx, p, id, label, variant)
                // The initial cancel target draws the two-layer dialog ring below.
                .focus_ring(initial.is_none() && !self.submitting && !(id == "ok" && self.disabled))
                .when(self.submitting && id == "ok", |b| {
                    // reserveLoadingSpace keeps the label in layout under a centered spinner.
                    let (fg, bg, _) = dialog_button_colors(p, variant);
                    b.relative().text_color(transparent_black()).child(
                        div()
                            .absolute()
                            .inset_0()
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(crate::motion::loading_ring(
                                12.,
                                fg,
                                bg,
                                std::time::Duration::from_millis(600),
                                cx,
                            )),
                    )
                })
                .when(self.submitting || (id == "ok" && self.disabled), |b| {
                    let alpha = if !self.form {
                        0.6
                    } else if variant == ButtonVariant::Secondary {
                        // The sudo prompt uses the legacy flat button for "Run once".
                        0.5
                    } else {
                        super::button::DISABLED_OPACITY
                    };
                    b.disabled(true).opacity(alpha)
                })
                .when(narrow, |b| b.w_full())
                .track_focus(&focus)
                .when(
                    initial.is_some()
                        && !self.submitting
                        && focus.is_focused(w)
                        && w.last_input_was_keyboard(),
                    |b| {
                        // GPUI paints shadows underneath transparent fills. Keep the ring outside the button.
                        b.bg(p.modal.blend(p.secondary_colors()[0]))
                            .shadow(vec![
                                BoxShadow::new(unit(0.), unit(0.), p.focus_ring)
                                    .spread_radius(unit(4.)),
                                BoxShadow::new(unit(0.), unit(0.), p.bg).spread_radius(unit(2.)),
                            ])
                            .border_color(p.highlight)
                    },
                )
                .capture_key_down(|e, w, _| {
                    if e.is_held && matches!(e.keystroke.key.as_str(), "enter" | "space") {
                        w.prevent_default();
                    }
                })
                .on_click(move |_, w, cx| focus.dispatch_action(&*action, w, cx))
        };
        div()
            .flex()
            .w_full()
            .justify_end()
            .items_center()
            .gap(unit(10.))
            .pt(unit(16.))
            .when(self.form, |d| {
                d.w_auto().mx(-unit(16.)).px(unit(16.)).pt(unit(8.))
            })
            .border_t_1()
            .border_color(p.border)
            .when(narrow, |s| s.flex_col_reverse())
            .when(!self.cancel.is_empty(), |d| {
                d.child(button(
                    "cancel",
                    self.cancel,
                    ButtonVariant::Secondary,
                    Box::new(Cancel),
                ))
            })
            .children(self.extra)
            .child(button(
                "ok",
                self.ok,
                self.variant,
                Box::new(Confirm { secondary: false }),
            ))
            .children(self.trailing)
    }
}

// Focus the heading so Enter cannot toggle an option or submit before the user chooses an action.
pub(crate) fn open_without_default(
    titles: (&'static str, &'static str),
    w: &mut Window,
    cx: &mut App,
    build: impl Fn(AlertDialog, AnyElement, bool, &mut Window, &mut App) -> AlertDialog + 'static,
) {
    use gpui_kit::component::WindowExt;
    let focus = cx.focus_handle();
    let heading = focus.clone();
    w.open_alert_dialog(cx, move |dialog, w, cx| {
        let zh = cx.global::<Palette>().zh;
        let title = super::tr(zh, titles.0, titles.1);
        let title = div()
            .id("confirmation-title")
            .role(Role::Heading)
            .aria_level(2)
            .aria_label(title)
            .test_support()
            .track_focus(&heading)
            .capture_key_down(|e, w, cx| {
                if matches!(e.keystroke.key.as_str(), "enter" | "space") {
                    w.prevent_default();
                    cx.stop_propagation();
                }
            })
            .child(title);
        build(dialog, title.into_any_element(), zh, w, cx)
    });
    focus.focus(w, cx);
}

pub fn action(
    dialog: AlertDialog,
    cx: &App,
    title: impl IntoElement,
    description: Option<impl IntoElement>,
) -> Confirmation {
    let p = cx.global::<Palette>();
    let header = div()
        .flex()
        .flex_col()
        .min_w_0()
        .gap(unit(10.))
        .whitespace_normal()
        .child(
            div()
                .text_color(p.text)
                .text_size(text(18.))
                .line_height(text(21.6))
                .font_weight(FontWeight::SEMIBOLD)
                .child(title),
        )
        .children(description.map(|body| {
            div()
                .min_w_0()
                .text_color(p.muted)
                .font_weight(FontWeight::NORMAL)
                .text_size(text(14.))
                .line_height(text(23.1))
                .child(body)
        }));
    let dialog = dialog
        .entrance(ENTRANCE)
        .confirm()
        .shadow(vec![
            BoxShadow::new(unit(0.), unit(24.), black().opacity(0.28))
                .blur_radius(unit(48.))
                .spread_radius(unit(-12.)),
            BoxShadow::new(unit(0.), unit(0.), black().opacity(0.1)).spread_radius(unit(1.)),
        ])
        .centered()
        .width(unit(540.))
        .max_w_full()
        .close_button(false)
        .bg(p.modal)
        .rounded(unit(CONFIRM_RADIUS))
        .border_1()
        // The dark workstation skin overrides .modal-card, including confirmations.
        .border_color(if p.dark { p.border_default } else { p.border })
        .px(unit(24.))
        .pt(unit(24.))
        .pb(unit(12.))
        .gap(unit(12.))
        .title(header);
    Confirmation {
        dialog,
        footer: Actions {
            ok: "OK".into(),
            cancel: "Cancel".into(),
            cancel_focus: None,
            variant: ButtonVariant::Primary,
            form: false,
            extra: None,
            trailing: None,
            disabled: false,
            submitting: false,
        },
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    #[test]
    fn compact_boundary_uses_design_pixels() {
        assert!(super::compact(super::unit(640.)));
        assert!(!super::compact(super::unit(641.)));
    }

    #[gpui_kit::test]
    fn form_close_uses_dialog_cancellation(cx: &mut gpui_kit::TestAppContext) {
        let (_ws, cx, root) = crate::visual::open_workspace(cx);
        let canceled = std::rc::Rc::new(std::cell::Cell::new(false));
        cx.update(|w, cx| {
            let flag = canceled.clone();
            w.open_alert_dialog(cx, move |d, w, cx| {
                let flag = flag.clone();
                super::form(d, w, cx, "Form", None, 440., false)
                    .on_cancel(move |_, _, _| {
                        flag.set(true);
                        true
                    })
                    .on_ok(|_, _, _| panic!("unexpected confirmation"))
            });
            w.render_frame(cx);
            assert_eq!(w.find("close").bounds().size.width, super::unit(28.));
            w.click("close", cx);
        });
        cx.run_until_parked();
        assert!(canceled.get());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn cancel_is_first_and_primary_requires_explicit_selection(cx: &mut gpui_kit::TestAppContext) {
        let (_ws, cx, root) = crate::visual::open_workspace(cx);
        let first_frame = cx.update(|w, cx| {
            cx.set_reduce_motion(false);
            w.open_alert_dialog(cx, |d, _, cx| {
                super::action(d, cx, "Title", Some("Message"))
                    .ok_text("OK")
                    .cancel_text("Cancel")
                    .on_ok(|_, _, _| panic!("unexpected confirmation"))
            });
            w.render_frame(cx);
            w.find("cancel").bounds()
        });
        cx.run_until_parked();
        cx.executor()
            .advance_clock(std::time::Duration::from_millis(500));
        cx.update(|w, cx| {
            w.render_frame(cx);
            let cancel = w.find("cancel").bounds();
            assert_eq!(first_frame, cancel, "dialog moved after its first frame");
            let ok = w.find("ok").bounds();
            assert_eq!(ok.size.height, super::unit(32.));
            assert!(ok.size.width >= super::unit(68.));
            assert_eq!(ok.origin.x - cancel.right(), super::unit(10.));
        });
        cx.update(|w, cx| w.press("enter", cx));
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
