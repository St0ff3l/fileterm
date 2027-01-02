#[cfg(target_os = "linux")]
pub(crate) mod linux;
#[cfg(target_os = "macos")]
mod macos;
use crate::Page;
use crate::ui::unit;
use gpui_kit::{
    App, Window,
    base::{Transition, animation::cubic_bezier},
    prelude::*,
};
use std::time::{Duration, Instant};

// styles/tokens/foundations.css
const STAGE_MS: f32 = 240.;
pub const MOVE_MS: u64 = 180;
pub fn ease_out(progress: f32) -> f32 {
    cubic_bezier(0., 0., 0.58, 1.)(progress)
}
pub fn ease_in_out(progress: f32) -> f32 {
    cubic_bezier(0.42, 0., 0.58, 1.)(progress)
}
pub(crate) fn loading_ring(
    size: f32,
    track: gpui_kit::Hsla,
    stroke: gpui_kit::Hsla,
    period: Duration,
    cx: &App,
) -> gpui_kit::Div {
    use gpui_kit::{div, svg};
    // Match the track width to the quarter-circle SVG stroke.
    let path = if size == 10. {
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><path d="M1.818 1.818a4.5 4.5 0 0 1 6.364 0" stroke="black" stroke-width="1" fill="none"/></svg>"#.as_slice()
    } else if size == 12. {
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M2.464 2.464a5 5 0 0 1 7.072 0" stroke="black" stroke-width="2" fill="none"/></svg>"#.as_slice()
    } else {
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 18 18"><path d="M3.343 3.343a8 8 0 0 1 11.314 0" stroke="black" stroke-width="2" fill="none"/></svg>"#.as_slice()
    };
    let arc = svg()
        .data(path)
        .absolute()
        .inset_0()
        .size(unit(size))
        .text_color(stroke);
    let ring = div().relative().flex_shrink_0().size(unit(size)).child(
        div()
            .absolute()
            .inset_0()
            .rounded_full()
            .border(unit(if size == 10. { 1. } else { 2. }))
            .border_color(track),
    );
    spin(ring, arc, period, cx)
}

// .ft-btn__spinner leaves the right quarter transparent.
pub(crate) fn button_spinner(color: gpui_kit::Hsla, cx: &App) -> gpui_kit::Div {
    button_arc(color, 12., Duration::from_millis(600), cx)
}

// The legacy flat-button uses the same three-quarter ring at 14px, 0.75s.
pub(crate) fn action_spinner(color: gpui_kit::Hsla, cx: &App) -> gpui_kit::Div {
    button_arc(color, 14., Duration::from_millis(750), cx)
}

fn button_arc(color: gpui_kit::Hsla, size: f32, period: Duration, cx: &App) -> gpui_kit::Div {
    let data = if size == 14. {
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 14 14"><path d="M11.243 11.243a6 6 0 1 1 0-8.486" stroke="black" stroke-width="2" fill="none"/></svg>"#.as_slice()
    } else {
        br#"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 12 12"><path d="M9.536 9.536a5 5 0 1 1 0-7.072" stroke="black" stroke-width="2" fill="none"/></svg>"#.as_slice()
    };
    let arc = gpui_kit::svg()
        .data(data)
        .size(unit(size))
        .text_color(color);
    spin(
        gpui_kit::div().flex_shrink_0().size(unit(size)),
        arc,
        period,
        cx,
    )
}

fn spin(ring: gpui_kit::Div, arc: gpui_kit::Svg, period: Duration, cx: &App) -> gpui_kit::Div {
    use gpui_kit::{Animation, AnimationExt, Transformation, percentage};
    if cx.reduce_motion() {
        ring.child(arc)
    } else {
        ring.child(
            arc.with_animation("spin", Animation::new(period).repeat(), |icon, t| {
                icon.with_transformation(Transformation::rotate(percentage(t)))
            }),
        )
    }
}

pub fn hover() -> Transition {
    Transition::new(Duration::from_millis(120)).ease(ease_out)
}
pub fn movement() -> Transition {
    Transition::new(Duration::from_millis(MOVE_MS)).ease(ease_in_out)
}

#[cfg(target_os = "macos")]
pub fn respect_system_settings(cx: &mut App) {
    let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
    let observer = macos::observe(move |reduced| {
        let _ = tx.send(reduced);
    });
    let mut observer = Some(observer);
    cx.on_app_quit(move |_| {
        drop(observer.take());
        std::future::ready(())
    })
    .detach();
    apply_motion_changes(cx, macos::reduced(), rx);
}

#[cfg(any(target_os = "macos", test))]
fn apply_motion_changes(
    cx: &mut App,
    initial: bool,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<bool>,
) {
    cx.set_reduce_motion(initial);
    cx.spawn(async move |cx| {
        while let Some(reduced) = rx.recv().await {
            cx.update(|cx| cx.set_reduce_motion(reduced));
        }
    })
    .detach();
}

#[cfg(windows)]
pub fn respect_system_settings(cx: &mut App) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SPI_GETCLIENTAREAANIMATION, SystemParametersInfoW,
    };
    let mut enabled = 1i32;
    // SAFETY: SPI_GETCLIENTAREAANIMATION writes one BOOL to the supplied pointer.
    let ok = unsafe {
        SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, (&raw mut enabled).cast(), 0)
    };
    if ok != 0 {
        cx.set_reduce_motion(enabled == 0);
    }
}

// A rapid switch back to a kept-alive session must cancel even an unfinished fade.
#[derive(Default)]
pub(crate) struct SessionEntrance {
    visited: std::collections::HashSet<String>,
    running: Option<(String, Instant)>,
}

impl SessionEntrance {
    pub fn forget(&mut self, id: &str) {
        self.visited.remove(id);
        if self
            .running
            .as_ref()
            .is_some_and(|(current, _)| current == id)
        {
            self.running = None;
        }
    }

    pub fn interrupt(&mut self) {
        self.running = None;
    }

    pub fn opacity(&mut self, id: &str, reduced: bool, now: Instant) -> f32 {
        if !self.visited.contains(id) {
            self.visited.insert(id.to_owned());
            self.running = Some((id.to_owned(), now));
        }
        if let Some((current, start)) = &self.running
            && current == id
            && !reduced
        {
            let progress = now.duration_since(*start).as_secs_f32() * 1000. / STAGE_MS;
            if progress < 1. {
                return ease_out(progress);
            }
        }
        self.interrupt();
        1.
    }
}

// home.css page-card-in-up/down. Use one clock per navigation so loading rows,
// re-rendering and resizing cannot restart the animation.
#[derive(Default)]
pub struct Entrance {
    start: Option<Instant>,
    elapsed: f32,
    direction: f32,
    stagger: bool,
    new_tab: bool,
}

impl Entrance {
    pub fn home() -> Self {
        Self {
            new_tab: true,
            ..Self::between(Page::Overview, Page::Overview)
        }
    }

    pub fn between(from: Page, to: Page) -> Self {
        Self {
            start: None,
            elapsed: 0.,
            direction: if from > to { -1. } else { 1. },
            stagger: !matches!(to, Page::Keys | Page::Records),
            new_tab: false,
        }
    }

    pub fn tick(&mut self, w: &mut Window, cx: &App) {
        if self.direction == 0. {
            return;
        }
        self.elapsed = self
            .start
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f32()
            * 1000.;
        if cx.reduce_motion() || self.elapsed >= if self.stagger { 680. } else { 420. } {
            self.direction = 0.;
        } else {
            w.request_animation_frame();
        }
    }

    fn progress(&self, index: usize) -> f32 {
        let delay = if self.stagger {
            20. + 60. * index.min(4) as f32
        } else {
            0.
        };
        ease_out(((self.elapsed - delay) / 420.).clamp(0., 1.))
    }

    pub fn section<E: Styled>(&self, index: usize, element: E) -> E {
        if self.direction == 0. {
            return element;
        }
        let t = self.progress(index);
        let fade = if self.new_tab {
            ease_out((self.elapsed / STAGE_MS).min(1.))
        } else {
            1.
        };
        element
            .relative()
            .top(unit(self.direction * 26. * (1. - t)))
            .opacity(t * fade)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[gpui_kit::test]
    fn motion_notifications_apply_initial_state_and_latest_change(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        cx.update(|cx| {
            apply_motion_changes(cx, true, rx);
            assert!(cx.reduce_motion());
        });
        for value in [false, true, false] {
            tx.send(value).unwrap();
            cx.run_until_parked();
            cx.update(|cx| assert_eq!(cx.reduce_motion(), value));
        }
        drop(tx);
        cx.run_until_parked();
        cx.update(|cx| assert!(!cx.reduce_motion()));
    }

    #[gpui_kit::test]
    fn reduced_motion_finishes_active_page_without_replaying_it(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            for (reduced, page, direction) in [
                (false, Some(Page::Settings), 1.),
                (true, None, 0.),
                (true, Some(Page::Overview), 0.),
                (false, None, 0.),
                (false, Some(Page::Settings), 1.),
            ] {
                cx.set_reduce_motion(reduced);
                if let Some(page) = page {
                    view.update(cx, |ws, cx| ws.navigate(page, cx));
                }
                w.render_frame(cx);
                assert_eq!(view.read(cx).entrance.direction, direction);
            }
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn returning_from_transfers_uses_the_destination_home_page(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.navigate(Page::Settings, cx);
                assert_eq!(ws.entrance.direction, 1.);
                ws.navigate(Page::Transfers, cx);
                assert_eq!(ws.entrance.direction, 0.);
                ws.navigate(Page::Settings, cx);
                assert_eq!(ws.entrance.direction, 0.);
                ws.navigate(Page::Overview, cx);
                ws.navigate(Page::Transfers, cx);
                ws.navigate(Page::Connections, cx);
                assert_eq!(ws.entrance.direction, 1.);
                ws.new_home(cx);
                assert!(ws.entrance.new_tab);
                ws.switch_tab(0, w, cx);
                assert_eq!(ws.entrance.direction, 0.);
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn session_fade_is_once_per_open_tab_and_obeys_reduced_motion() {
        let mut fade = SessionEntrance::default();
        let now = Instant::now();
        let at = |ms| now + Duration::from_millis(ms);
        assert_eq!(fade.opacity("a", false, now), 0.);
        assert_eq!(fade.opacity("a", false, at(120)), ease_out(0.5));
        assert_eq!(fade.opacity("b", false, at(130)), 0.);
        assert_eq!(fade.opacity("a", false, at(140)), 1.);
        assert_eq!(fade.opacity("b", false, at(150)), 1.);
        assert_eq!(fade.opacity("c", true, at(160)), 1.);
        assert_eq!(fade.opacity("c", false, at(170)), 1.);
        fade.forget("a");
        assert_eq!(fade.opacity("a", false, at(200)), 0.);
        assert_eq!(fade.opacity("a", false, at(440)), 1.);
        assert_eq!(fade.opacity("d", false, at(450)), 0.);
        fade.interrupt();
        assert_eq!(fade.opacity("d", false, at(455)), 1.);
    }

    #[test]
    fn css_section_order_direction_and_delays() {
        let mut enter = Entrance::home();
        enter.elapsed = 60.;
        assert!(enter.progress(0) > 0.);
        assert_eq!(enter.progress(1), 0.);
        enter.elapsed = 680.;
        assert_eq!(enter.progress(5), 1.);
        let mut back = Entrance::between(Page::Records, Page::Keys);
        assert_eq!(back.direction, -1.);
        back.elapsed = 120.;
        assert_eq!(back.progress(0), back.progress(1));
        assert!(back.progress(0) > 0. && back.progress(0) < 1.);
    }
}
