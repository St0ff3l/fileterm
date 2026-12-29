use crate::Page;
use crate::ui::unit;
use gpui_kit::{
    App, Window,
    base::{Transition, animation::cubic_bezier},
    prelude::*,
};
use std::time::{Duration, Instant};

// styles/tokens/foundations.css
pub const MOVE_MS: u64 = 180;
pub fn ease_out(progress: f32) -> f32 {
    cubic_bezier(0., 0., 0.58, 1.)(progress)
}
pub fn ease_in_out(progress: f32) -> f32 {
    cubic_bezier(0.42, 0., 0.58, 1.)(progress)
}
pub fn hover() -> Transition {
    Transition::new(Duration::from_millis(120)).ease(ease_out)
}
pub fn movement() -> Transition {
    Transition::new(Duration::from_millis(MOVE_MS)).ease(ease_in_out)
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
            direction: if (from as u8) > (to as u8) { -1. } else { 1. },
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
            ease_out((self.elapsed / 240.).min(1.))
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
