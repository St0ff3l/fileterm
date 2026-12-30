use gpui_kit::Window;
use std::time::{Duration, Instant};

// Native fullscreen changes outlive the desktop surface that requested them.
#[derive(Default)]
pub(in crate::session) struct Fullscreen {
    pub(super) expanded: bool,
    state: Native,
}

#[derive(Default)]
enum Native {
    #[default]
    Idle,
    Inherited,
    Owned,
    Pending {
        target: bool,
        deadline: Instant,
    },
}

impl Fullscreen {
    pub(super) fn set(&mut self, expanded: bool, w: &Window) {
        if expanded && matches!(self.state, Native::Idle) && w.is_fullscreen() {
            self.state = Native::Inherited;
        }
        self.expanded = expanded;
        self.sync(w);
    }

    pub(super) fn sync(&mut self, w: &Window) -> bool {
        let was_expanded = self.expanded;
        if self.needs_toggle(w.is_fullscreen(), Instant::now()) {
            w.toggle_fullscreen();
        }
        was_expanded && !self.expanded
    }

    fn needs_toggle(&mut self, native: bool, now: Instant) -> bool {
        match self.state {
            Native::Pending { deadline, .. } if now >= deadline => {
                // Do not treat a much later manual change as acknowledgement.
                self.state = Native::Idle;
                self.expanded = false;
                return false;
            }
            Native::Pending { target, .. } if target != native => return false,
            Native::Pending { .. } => {
                self.state = if native { Native::Owned } else { Native::Idle };
            }
            Native::Owned | Native::Inherited if !native => {
                self.state = Native::Idle;
                self.expanded = false;
                return false;
            }
            _ => {}
        }
        if self.expanded == native || (!self.expanded && !matches!(self.state, Native::Owned)) {
            return false;
        }
        self.state = Native::Pending {
            target: self.expanded,
            deadline: now + Duration::from_secs(3),
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn desktop_fullscreen_waits_for_late_native_changes() {
        let now = Instant::now();
        let mut f = Fullscreen {
            expanded: true,
            ..Default::default()
        };
        assert!(f.needs_toggle(false, now));
        f.expanded = false;
        assert!(!f.needs_toggle(false, now));
        assert!(f.needs_toggle(true, now));
        assert!(!f.needs_toggle(true, now));
        f.expanded = true;
        assert!(!f.needs_toggle(true, now));
        assert!(f.needs_toggle(false, now));
        assert!(!f.needs_toggle(true, now));
        assert!(f.expanded);
        assert!(!f.needs_toggle(false, now));
        assert!(!f.expanded);
        assert!(!f.needs_toggle(true, now));
    }

    #[test]
    fn desktop_fullscreen_ignores_unrelated_later_fullscreen() {
        let now = Instant::now();
        let mut f = Fullscreen {
            expanded: true,
            ..Default::default()
        };
        assert!(f.needs_toggle(false, now));
        f.expanded = false;
        assert!(!f.needs_toggle(true, now + Duration::from_secs(4)));
        assert!(!f.needs_toggle(true, now + Duration::from_secs(5)));
    }
}
