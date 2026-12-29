use gpui_kit::{Pixels, px};
use serde_json::Value;
use std::cell::Cell;

// All windows share one theme on GPUI's foreground thread. Device DPI remains GPUI's responsibility.
thread_local! {
    static GROWTH: Cell<f32> = const { Cell::new(0.) };
    static ZOOM: Cell<f32> = const { Cell::new(1.) };
}

pub(super) fn install(prefs: &Value) -> f32 {
    let zoom = prefs["uiZoomPercent"]
        .as_f64()
        .unwrap_or(100.)
        .clamp(80., 200.)
        / 100.;
    let font = prefs["uiFontScalePercent"]
        .as_f64()
        .unwrap_or(100.)
        .clamp(80., 150.)
        / 100.;
    ZOOM.set(zoom as f32);
    let text = (zoom * font).min(2.);
    GROWTH.set((text / zoom - 1.).max(0.) as f32);
    text as f32
}

// ui-font-scale.ts uses 16, 32, 56 and 112 for xs through lg.
pub fn layout(base: f32, extra: f32) -> f32 {
    base + (GROWTH.get() * extra * 100.).round() / 100.
}

pub fn unit(size: f32) -> Pixels {
    px(size * ZOOM.get())
}

pub fn design(size: Pixels) -> f32 {
    f32::from(size) / ZOOM.get()
}
