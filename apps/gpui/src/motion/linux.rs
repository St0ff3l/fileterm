use ashpd::desktop::settings::{APPEARANCE_NAMESPACE, REDUCED_MOTION_KEY, ReducedMotion, Settings};
use futures_lite::StreamExt;
use gpui_kit::App;

const GNOME: (&str, &str) = ("org.gnome.desktop.interface", "enable-animations");

fn preference(standard: Option<ReducedMotion>, animations: Option<bool>) -> Option<bool> {
    standard
        .map(|mode| mode == ReducedMotion::ReducedMotion)
        .or_else(|| animations.map(|enabled| !enabled))
}

pub(crate) fn watch(cx: &mut App) {
    cx.spawn(async move |cx| {
        let Ok(settings) = Settings::new().await else {
            return;
        };
        // Subscribe before reading so a change during startup cannot be lost.
        let mut events = settings.receive_setting_changed().await.ok();
        loop {
            let standard = settings.reduced_motion().await.ok();
            let animations = if standard.is_none() {
                settings.read::<bool>(GNOME.0, GNOME.1).await.ok()
            } else {
                None
            };
            if let Some(reduced) = preference(standard, animations) {
                cx.update(|cx| cx.set_reduce_motion(reduced));
            }
            let Some(events) = &mut events else { return };
            loop {
                let Some(event) = events.next().await else {
                    return;
                };
                let key = (event.namespace(), event.key());
                if key == (APPEARANCE_NAMESPACE, REDUCED_MOTION_KEY)
                    || (standard.is_none() && key == GNOME)
                {
                    break;
                }
            }
        }
    })
    .detach();
}

#[test]
fn portal_precedes_legacy_animation_switch() {
    assert_eq!(preference(None, None), None);
    assert_eq!(preference(None, Some(false)), Some(true));
    assert_eq!(preference(None, Some(true)), Some(false));
    assert_eq!(
        preference(Some(ReducedMotion::ReducedMotion), Some(true)),
        Some(true)
    );
    assert_eq!(
        preference(Some(ReducedMotion::NoPreference), Some(false)),
        Some(false)
    );
}
