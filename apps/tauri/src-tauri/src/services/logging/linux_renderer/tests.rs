use super::*;

#[test]
fn reports_a_stopped_window_once_and_tracks_recovery_independently() {
    let now = Instant::now();
    let mut form = Monitor::default();
    let mut main = Monitor::default();
    form.record(now, Activity::Pulse);
    form.record(now, Activity::DeviceClose);
    main.record(now + TIMEOUT, Activity::Pulse);
    assert!(main.check(now + TIMEOUT).is_none());
    assert!(form
        .check(now + TIMEOUT - Duration::from_millis(1))
        .is_none());
    let event = form.check(now + TIMEOUT).unwrap();
    assert!(event.contains("renderer-stalled signal=heartbeat"));
    assert!(event.contains("DeviceClose@-10000ms"));
    assert!(form.needs_compatibility());
    assert!(form.check(now + TIMEOUT * 2).is_none());
    form.record(now + TIMEOUT * 2, Activity::Pulse);
    assert!(form
        .check(now + TIMEOUT * 2)
        .unwrap()
        .contains("renderer-resumed"));
    assert!(form.check(now + TIMEOUT * 2).is_none());
    assert!(!form.needs_compatibility());
}

#[test]
fn pending_frames_are_distinct_from_missing_pulses_and_hidden_time_is_ignored() {
    let now = Instant::now();
    let mut monitor = Monitor::default();
    monitor.record(now, Activity::Pulse);
    monitor.record(now + TIMEOUT, Activity::FramePending);
    assert!(monitor
        .check(now + TIMEOUT)
        .unwrap()
        .contains("signal=animation-frame"));
    assert!(monitor.needs_compatibility());
    monitor.record(now + TIMEOUT, Activity::Hidden);
    assert!(!monitor.needs_compatibility());
    assert!(monitor.check(now + TIMEOUT * 3).is_none());
    monitor.record(now + TIMEOUT * 3, Activity::Pulse);
    assert!(monitor.check(now + TIMEOUT * 3).is_none());
}

#[test]
fn operations_are_bounded_and_never_deserialize_form_content() {
    let mut monitor = Monitor::default();
    let now = Instant::now();
    for _ in 0..12 {
        monitor.record(now, Activity::ThemeApply);
    }
    for _ in 0..100 {
        monitor.record(now, Activity::Resize);
    }
    assert_eq!(monitor.recent.len(), 8);
    assert_eq!(monitor.trail(now).matches("Resize").count(), 1);
    assert_eq!(
        serde_json::from_str::<Activity>(r#""device-open""#).unwrap(),
        Activity::DeviceOpen
    );
    for value in [
        r#""resize""#,
        r#""user-entered-label""#,
        r#"{"group":"private"}"#,
    ] {
        assert!(serde_json::from_str::<Activity>(value).is_err());
    }
}

#[test]
fn queued_renderer_messages_cannot_rearm_an_unmapped_native_window() {
    let mut monitor = Monitor::default();
    let now = Instant::now();
    monitor.record(now, Activity::Pulse);
    monitor.record(now, Activity::Unmapped);
    monitor.record(now, Activity::Hidden);
    monitor.record(now, Activity::Pulse);
    assert!(monitor.check(now + TIMEOUT).is_none());
    monitor.record(now + TIMEOUT, Activity::Mapped);
    monitor.record(now + TIMEOUT, Activity::Pulse);
    assert!(monitor.check(now + TIMEOUT * 2).is_some());
}

#[test]
fn idle_heartbeat_loss_does_not_schedule_rendering_recovery() {
    let mut monitor = Monitor::default();
    let now = Instant::now();
    monitor.record(now, Activity::Resize);
    monitor.record(now + TIMEOUT * 2, Activity::Pulse);
    assert!(monitor.check(now + TIMEOUT * 3).is_some());
    assert!(!monitor.needs_compatibility());
}
