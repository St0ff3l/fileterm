use fileterm_lib::commands::native_desktop::LocalMonitorSpec;
use x11rb::protocol::{randr::ConnectionExt as _, xproto::ConnectionExt as _};

// GPUI's X11Display represents an X screen, which can span several outputs.
pub(super) fn monitors(window: u32, scale: f32) -> Option<Vec<LocalMonitorSpec>> {
    let (conn, _) = x11rb::connect(None).ok()?;
    let geometry = conn.get_geometry(window).ok()?.reply().ok()?;
    let root = geometry.root;
    let version = conn.randr_query_version(1, 5).ok()?.reply().ok()?;
    if (version.major_version, version.minor_version) < (1, 5) {
        return None;
    }
    let position = conn
        .translate_coordinates(window, root, 0, 0)
        .ok()?
        .reply()
        .ok()?;
    let reply = conn.randr_get_monitors(root, true).ok()?.reply().ok()?;
    let mut outputs: Vec<_> = reply
        .monitors
        .into_iter()
        .filter(|m| m.width > 0 && m.height > 0)
        .map(|m| LocalMonitorSpec {
            left: m.x.into(),
            top: m.y.into(),
            width: m.width.into(),
            height: m.height.into(),
            primary: m.primary,
            scale_percent: (scale * 100.).round().clamp(100., 500.) as u32,
        })
        .collect();
    let x = i32::from(position.dst_x);
    let y = i32::from(position.dst_y);
    select_current(&mut outputs, x, y, geometry.width, geometry.height)?;
    Some(outputs)
}

fn select_current(
    outputs: &mut [LocalMonitorSpec],
    x: i32,
    y: i32,
    width: u16,
    height: u16,
) -> Option<()> {
    let right = x + i32::from(width);
    let bottom = y + i32::from(height);
    let (index, _) = outputs.iter().enumerate().max_by_key(|(_, m)| {
        let w = (right.min(m.left + m.width as i32) - x.max(m.left)).max(0);
        let h = (bottom.min(m.top + m.height as i32) - y.max(m.top)).max(0);
        (i64::from(w) * i64::from(h), m.primary)
    })?;
    for (i, output) in outputs.iter_mut().enumerate() {
        output.primary = i == index;
    }
    Some(())
}

#[test]
fn window_overlap_beats_primary_and_hot_unplug_falls_back() {
    let screen = |left, primary| LocalMonitorSpec {
        left,
        top: 0,
        width: 1920,
        height: 1080,
        scale_percent: 100,
        primary,
    };
    let mut screens = vec![screen(-1920, false), screen(0, true)];
    select_current(&mut screens, -800, 0, 1000, 600).unwrap();
    assert!(screens[0].primary && !screens[1].primary);
    screens.remove(0);
    select_current(&mut screens, -800, 0, 1000, 600).unwrap();
    assert!(screens[0].primary);
    assert!(select_current(&mut [], 0, 0, 1000, 600).is_none());
}
