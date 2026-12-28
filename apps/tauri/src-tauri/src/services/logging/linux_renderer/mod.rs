//! Keep a per-window trail in Rust so a stalled page need not report its own failure.
use std::{
    collections::VecDeque,
    time::{Duration, Instant},
};

#[cfg(all(feature = "desktop", target_os = "linux"))]
mod native;
#[cfg(all(feature = "desktop", target_os = "linux"))]
pub(crate) use native::{attach, record, start};

const TIMEOUT: Duration = Duration::from_secs(10);

#[derive(Debug, Clone, Copy, serde::Deserialize, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Activity {
    Pulse,
    FramePending,
    Hidden,
    DropdownOpen,
    DropdownClose,
    GroupOpen,
    GroupClose,
    DeviceOpen,
    DeviceClose,
    ThemeOpen,
    ThemeClose,
    ThemeApply,
    #[serde(skip)]
    Resize,
    #[serde(skip)]
    Mapped,
    #[serde(skip)]
    Unmapped,
}

#[derive(Default)]
struct Monitor {
    unmapped: bool,
    pulse: Option<Instant>,
    frame: Option<Instant>,
    stalled: Option<&'static str>,
    recent: VecDeque<(Instant, Activity)>,
}

impl Monitor {
    fn record(&mut self, now: Instant, activity: Activity) {
        match activity {
            Activity::Mapped => self.unmapped = false,
            Activity::Unmapped => {
                *self = Self {
                    unmapped: true,
                    ..Self::default()
                };
            }
            // A queued pulse can arrive after GTK has hidden a window in the tray.
            _ if self.unmapped => (),
            Activity::Hidden => *self = Self::default(),
            Activity::Pulse | Activity::FramePending => {
                self.pulse = Some(now);
                if activity == Activity::Pulse || self.frame.is_none() {
                    self.frame = Some(now);
                }
            }
            _ => {
                if activity == Activity::Resize {
                    if let Some((at, Activity::Resize)) = self.recent.back_mut() {
                        *at = now;
                        return;
                    }
                }
                if self.recent.len() == 8 {
                    self.recent.pop_front();
                }
                self.recent.push_back((now, activity));
            }
        }
    }

    fn trail(&self, now: Instant) -> String {
        self.recent
            .iter()
            .map(|(at, action)| {
                format!(
                    "{action:?}@-{}ms",
                    now.saturating_duration_since(*at).as_millis()
                )
            })
            .collect::<Vec<_>>()
            .join(",")
    }

    fn needs_compatibility(&self) -> bool {
        // A missing heartbeat alone can also mean the machine was suspended.
        self.stalled == Some("animation-frame")
            || (self.stalled == Some("heartbeat")
                && self.recent.back().is_some_and(|(at, _)| {
                    self.pulse
                        .is_some_and(|pulse| pulse.saturating_duration_since(*at) < TIMEOUT)
                }))
    }

    fn check(&mut self, now: Instant) -> Option<String> {
        let pulse = now.saturating_duration_since(self.pulse?);
        let frame = now.saturating_duration_since(self.frame?);
        let status = if pulse >= TIMEOUT {
            Some("heartbeat")
        } else if frame >= TIMEOUT {
            Some("animation-frame")
        } else {
            None
        };
        if status == self.stalled {
            return None;
        }
        let previous = self.stalled;
        self.stalled = status;
        let event = if status.is_some() {
            "renderer-stalled"
        } else {
            "renderer-resumed"
        };
        Some(format!(
            "event={event} signal={} heartbeat_age_ms={} frame_age_ms={} recent=[{}]",
            status.or(previous)?,
            pulse.as_millis(),
            frame.as_millis(),
            self.trail(now)
        ))
    }
}

#[cfg(test)]
mod tests;
