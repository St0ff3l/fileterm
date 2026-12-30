use crate::{Store, Workspace};
use fileterm_lib::storage;
use gpui_kit::{App, Bounds, Context, Pixels, Size, Window, WindowBounds, px, size};
use serde_json::{Value, json};
use std::{fs, path::Path, time::Duration};

const FILE: &str = "window-state.json";

pub(crate) fn main_minimum() -> Size<Pixels> {
    size(px(1150.), px(790.))
}

pub(crate) fn fit(
    desired: Size<Pixels>,
    minimum: Size<Pixels>,
    area: Size<Pixels>,
) -> (Size<Pixels>, Size<Pixels>) {
    let limit = size(
        (area.width - px(24.)).max(px(1.)),
        (area.height - px(48.)).max(px(1.)),
    );
    let minimum = minimum.min(&limit);
    (desired.min(&limit).max(&minimum), minimum)
}

fn work_area(w: &Window, cx: &App) -> Option<(Bounds<Pixels>, f32)> {
    let area = w.display(cx)?.visible_bounds();
    (area.size.width > px(0.) && area.size.height > px(0.)).then(|| (area, w.scale_factor()))
}

pub(crate) fn watch_display(w: &mut Window, minimum: Size<Pixels>, cx: &Context<Workspace>) {
    let previous = std::rc::Rc::new(std::cell::Cell::new(work_area(w, cx)));
    let observed = previous.clone();
    let update = move |w: &mut Window, cx: &mut App| {
        if !w.is_visible() {
            return;
        }
        let Some(current) = work_area(w, cx) else {
            return;
        };
        // Refresh-rate changes also notify display observers but must not move the window.
        if previous.replace(Some(current)) == Some(current) {
            return;
        }
        let area = current.0.size;
        if let WindowBounds::Windowed(bounds) = w.window_bounds() {
            let (target, _) = fit(bounds.size, minimum, area);
            if target != bounds.size {
                w.resize(target);
            }
            // GPUI dispatches the native resize asynchronously.
            #[cfg(windows)]
            w.on_next_frame(|w, _| crate::editor_window::placement::Anchor::keep_visible(w));
        }
    };
    w.observe_window_display(update.clone()).detach();
    let rescale = update.clone();
    cx.observe_window_bounds(w, move |_, w, cx| {
        if observed
            .get()
            .is_some_and(|(_, scale)| scale != w.scale_factor())
        {
            rescale(w, cx);
        }
    })
    .detach();
    let restore = update.clone();
    w.observe_window_visibility(move |visibility, w, cx| {
        if visibility.is_visible() {
            restore(w, cx);
        }
    })
    .detach();
    // Taskbar and dock changes can leave display ID, resolution and DPI unchanged.
    cx.observe_window_activation(w, move |_, w, cx| {
        if w.is_window_active() {
            update(w, cx);
        }
    })
    .detach();
}

fn restore(saved: &Value, area: Bounds<Pixels>) -> (WindowBounds, Size<Pixels>) {
    let valid = saved["width"]
        .as_f64()
        .zip(saved["height"].as_f64())
        .filter(|&(w, h)| w > 0. && h > 0. && saved["maximized"].is_boolean());
    let (width, height) = valid.unwrap_or((1280., 820.));
    let (fitted, min) = fit(
        size(px(width as f32), px(height as f32)),
        main_minimum(),
        area.size,
    );
    let bounds = Bounds::new(area.center() - fitted.center(), fitted);
    let state = if valid.is_some() && saved["maximized"] == true {
        WindowBounds::Maximized(bounds)
    } else {
        WindowBounds::Windowed(bounds)
    };
    (state, min)
}

pub fn initial(store: &Store, cx: &App) -> (WindowBounds, Size<Pixels>) {
    let area = cx
        .primary_display()
        .map(|d| d.visible_bounds())
        .unwrap_or_else(|| Bounds::centered(None, size(px(1304.), px(868.)), cx));
    let (state, minimum) = restore(&saved_geometry(store), area);
    // Windows fits its tracking minimum against the current display on every WM_GETMINMAXINFO.
    (
        state,
        if cfg!(windows) {
            main_minimum()
        } else {
            minimum
        },
    )
}

fn saved_geometry(store: &Store) -> Value {
    if store.preferences["rememberWindowSize"] == true {
        storage::workspace_file(&store.app, FILE)
            .ok()
            .and_then(|path| fs::read(path).ok())
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    } else {
        Value::Null
    }
}

fn persist(path: &Path, state: WindowBounds) -> Result<(), String> {
    // GPUI returns the normal restore rectangle even when maximized.
    let (bounds, maximized) = match state {
        WindowBounds::Windowed(b) => (b, false),
        WindowBounds::Maximized(b) => (b, true),
        WindowBounds::Fullscreen(_) => return Ok(()),
    };
    let width = f32::from(bounds.size.width);
    let height = f32::from(bounds.size.height);
    if !width.is_finite() || !height.is_finite() || width <= 0. || height <= 0. {
        return Ok(());
    }
    let value = json!({"width":width,"height":height,"maximized":maximized});
    let bytes = serde_json::to_vec_pretty(&value).map_err(|e| e.to_string())?;
    let staged = path.with_file_name(storage::new_id(".window-state.json.tmp"));
    if let Err(e) = fs::write(&staged, bytes) {
        let _ = fs::remove_file(staged);
        return Err(e.to_string());
    }
    storage::replace_file_atomically(&staged, path).map_err(|e| e.to_string())
}

impl Workspace {
    pub(crate) fn schedule_geometry_save(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.geometry_save = Some(cx.spawn_in(w, async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(300))
                .await;
            let _ = view.update_in(cx, |ws, w, _| ws.save_geometry(w));
        }));
    }

    pub(crate) fn save_geometry(&self, w: &Window) {
        if !w.is_visible() || w.window_handle() != self.main_window {
            return;
        }
        let result = storage::workspace_file(&self.store.app, FILE)
            .map_err(|e| e.to_string())
            .and_then(|path| persist(&path, self.undocked_bounds(w)));
        if let Err(e) = result {
            eprintln!("FileTerm window geometry: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use gpui_kit::point;

    #[test]
    fn restore_fits_small_displays_and_rejects_bad_sizes() {
        let area = Bounds::new(point(px(-1024.), px(30.)), size(px(1024.), px(720.)));
        let (state, min) = restore(&json!({"width":3000,"height":900,"maximized":true}), area);
        assert_eq!(min, size(px(1000.), px(672.)));
        let WindowBounds::Maximized(b) = state else {
            panic!()
        };
        assert_eq!(b.size, min);
        assert_eq!(b.center(), area.center());
        let large = Bounds::new(point(px(0.), px(0.)), size(px(1920.), px(1080.)));
        let (state, _) = restore(&json!({"width":-1,"height":900,"maximized":true}), large);
        let WindowBounds::Windowed(b) = state else {
            panic!()
        };
        assert_eq!(b.size, size(px(1280.), px(820.)));
    }

    #[gpui_kit::test]
    fn hidden_display_change_is_applied_once_on_restore(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::WindowVisibility::{Hidden, Visible};
        let (_view, cx, root) = crate::visual::open_workspace(cx);
        let (id, area) = cx.update(|w, cx| {
            let display = w.display(cx).unwrap();
            (display.id(), display.visible_bounds().size)
        });
        let oversized = area + size(px(200.), px(200.));
        cx.simulate_resize(oversized);
        cx.simulate_display_refresh_interval_change(id, Some(Duration::from_millis(8)));
        cx.run_until_parked();
        assert_eq!(cx.update(|w, _| w.bounds().size), oversized);
        cx.simulate_visibility_change(Hidden);
        let handle = cx.update(|w, _| w.window_handle());
        cx.simulate_window_scale_factor_change(handle, 1.5);
        cx.run_until_parked();
        assert_eq!(cx.update(|w, _| w.bounds().size), oversized);
        cx.simulate_visibility_change(Visible);
        cx.run_until_parked();
        assert_eq!(
            cx.update(|w, _| w.bounds().size),
            fit(oversized, main_minimum(), area).0
        );
        cx.simulate_resize(oversized);
        cx.simulate_visibility_change(Hidden);
        cx.simulate_visibility_change(Visible);
        cx.run_until_parked();
        assert_eq!(cx.update(|w, _| w.bounds().size), oversized);
        cx.simulate_window_scale_factor_change(handle, 1.25);
        cx.run_until_parked();
        assert_eq!(
            cx.update(|w, _| w.bounds().size),
            fit(oversized, main_minimum(), area).0
        );
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn moving_between_displays_restores_the_design_minimum() {
        let small = size(px(1024.), px(720.));
        let large = size(px(1920.), px(1080.));
        let normal = size(px(1280.), px(820.));
        for minimum in [
            main_minimum(),
            size(px(1040.), px(620.)),
            size(px(760.), px(520.)),
        ] {
            let (shrunk, _) = fit(normal, minimum, small);
            assert_eq!(shrunk, size(px(1000.), px(672.)));
            assert_eq!(fit(shrunk, minimum, large).0, shrunk.max(&minimum));
            assert_eq!(fit(normal, minimum, large).0, normal);
        }
    }

    #[test]
    fn main_window_state_round_trip() {
        let (mut store, root) = crate::visual::fixture();
        let path = storage::workspace_file(&store.app, FILE).unwrap();
        let b = Bounds::new(Default::default(), size(px(1450.5), px(880.)));
        persist(&path, WindowBounds::Windowed(b)).unwrap();
        persist(&path, WindowBounds::Maximized(b)).unwrap();
        persist(&path, WindowBounds::Fullscreen(Bounds::default())).unwrap();
        let value: Value = serde_json::from_slice(&fs::read(path).unwrap()).unwrap();
        assert_eq!(
            value,
            json!({"width":1450.5,"height":880.0,"maximized":true})
        );
        store.preferences["rememberWindowSize"] = false.into();
        assert_eq!(saved_geometry(&store), Value::Null);
        store.preferences["rememberWindowSize"] = true.into();
        assert_eq!(saved_geometry(&store), value);
        fs::remove_dir_all(root).unwrap();
    }
}
