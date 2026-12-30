//! The server dashboard, topology and system inspector share the renderer's
//! MaskedAddressText interaction. No cleartext in element IDs or tooltips.
use crate::{Palette, motion, ui::unit};
use gpui_kit::{base::transition, prelude::*, *};
use std::hash::{DefaultHasher, Hash, Hasher};

#[derive(IntoElement)]
pub(crate) struct Address {
    id: SharedString,
    value: String,
    masked: bool,
    p: Palette,
    focusable: bool,
    owner: Option<FocusHandle>,
}

impl Address {
    pub(crate) fn new(
        id: impl Into<SharedString>,
        value: impl Into<String>,
        masked: bool,
        p: Palette,
    ) -> Self {
        let value = value.into();
        Self {
            id: id.into(),
            masked: masked && !matches!(value.as_str(), "" | "-" | "—"),
            value,
            p,
            focusable: true,
            owner: None,
        }
    }

    pub(crate) fn passive(mut self) -> Self {
        self.focusable = false;
        self
    }

    pub(crate) fn inside(mut self, focus: FocusHandle) -> Self {
        self.owner = Some(focus);
        self.passive()
    }

    pub(crate) fn key(&self) -> SharedString {
        // A row can be reused for another endpoint during a live sort or refresh.
        let mut identity = DefaultHasher::new();
        self.value.hash(&mut identity);
        format!("address-{}-{}", self.id, identity.finish()).into()
    }
}

fn reveal(active: bool, keyboard: bool, focused: bool, hovered: bool) -> bool {
    active && if keyboard { focused } else { hovered }
}

impl RenderOnce for Address {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        if !self.masked {
            return div()
                .min_w_0()
                .truncate()
                .child(self.value)
                .into_any_element();
        }
        let key = self.key();
        let (hover, focus, show, amount) = w.with_element_namespace(key, |w| {
            let hover = w.use_keyed_state("over", cx, |_, _| false);
            let focus = self.owner.or_else(|| {
                self.focusable.then(|| {
                    w.use_keyed_state("focus", cx, |_, cx| cx.focus_handle())
                        .read(cx)
                        .clone()
                })
            });
            let active = w.is_window_active();
            let show = reveal(
                active,
                w.last_input_was_keyboard(),
                focus.as_ref().is_some_and(|f| f.is_focused(w)),
                *hover.read(cx),
            );
            let progress = transition(
                "visibility",
                if show { 1_f32 } else { 0. },
                motion::hover(),
                w,
                cx,
            );
            (hover, focus, show, if active { progress } else { 0. })
        });
        let p = self.p;
        div()
            .id(self.id)
            .aria_label(if show {
                self.value.clone()
            } else {
                "••••••••".to_owned()
            })
            .min_w_0()
            .w_full()
            .relative()
            .overflow_hidden()
            .when_some(focus.filter(|_| self.focusable), |d, f| {
                d.track_focus(&f).tab_stop(true).focus_visible(move |s| {
                    s.rounded(unit(3.)).border_2().border_color(p.focus_ring)
                })
            })
            .on_hover(move |inside, w, cx| {
                let next = *inside && w.is_window_active();
                hover.update(cx, |v, cx| {
                    if *v != next {
                        *v = next;
                        cx.notify();
                    }
                });
            })
            .child(div().truncate().opacity(1. - amount).child("••••••••"))
            .when(amount > 0., |d| {
                d.child(
                    div()
                        .absolute()
                        .top_0()
                        .left_0()
                        .w_full()
                        .truncate()
                        .opacity(amount)
                        .text_color(p.highlight)
                        .child(self.value),
                )
            })
            .test_support()
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{Address, reveal};
    #[test]
    fn background_focus_and_recycled_address_rows_stay_masked() {
        assert!(reveal(true, true, true, false));
        assert!(reveal(true, false, false, true));
        assert!(!reveal(false, true, true, true));
        assert!(!reveal(true, false, true, false));
        assert!(!reveal(true, true, false, true));
        assert!(!reveal(true, false, false, false));
        let p = crate::Palette::new("light");
        let first = Address::new("endpoint", "192.0.2.10", true, p);
        let next = Address::new("endpoint", "192.0.2.11", true, p);
        assert_ne!(first.key(), next.key());
        assert!(!first.key().contains("192.0.2.10"));
        assert!(!Address::new("empty", "-", true, p).masked);
    }
}
