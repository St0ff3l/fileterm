use ironrdp_displaycontrol::pdu::{
    DeviceScaleFactor, DisplayControlMonitorLayout, MonitorLayoutEntry,
};
use ironrdp_pdu::gcc::{ClientMonitorData, Monitor, MonitorFlags};
use serde::Deserialize;
use serde_json::Value;

const MAX_SURFACE_WIDTH: u32 = 8192;
const MAX_SURFACE_HEIGHT: u32 = 4320;

#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalMonitorSpec {
    pub left: i32,
    pub top: i32,
    pub width: u32,
    pub height: u32,
    pub primary: bool,
    pub scale_percent: u32,
}

fn clamp_even_width(width: u32) -> u32 {
    let clamped = width.clamp(200, MAX_SURFACE_WIDTH);
    if clamped.is_multiple_of(2) {
        clamped
    } else {
        (clamped - 1).max(200)
    }
}

fn clamp_height(height: u32) -> u32 {
    height.clamp(200, MAX_SURFACE_HEIGHT)
}

fn make_entry(
    primary: bool,
    left: i32,
    top: i32,
    width: u32,
    height: u32,
    scale: Option<u32>,
) -> Result<MonitorLayoutEntry, String> {
    let w = clamp_even_width(width);
    let h = clamp_height(height);
    let mut entry = if primary {
        MonitorLayoutEntry::new_primary(w, h)
    } else {
        MonitorLayoutEntry::new_secondary(w, h)
    }
    .map_err(|e| e.to_string())?;
    entry = entry.with_position(left, top).map_err(|e| e.to_string())?;
    if let Some(scale_value) = scale.filter(|&s| (100..=500).contains(&s)) {
        entry = entry
            .with_desktop_scale_factor(scale_value)
            .map_err(|e| e.to_string())?
            .with_device_scale_factor(DeviceScaleFactor::from_desktop_scale_factor(scale_value));
    }
    Ok(entry)
}

pub(crate) fn build_monitor_layout(
    mode: &str,
    base_width: u32,
    base_height: u32,
    scale: Option<u32>,
    local_monitors: &[LocalMonitorSpec],
) -> Result<DisplayControlMonitorLayout, String> {
    match mode {
        "dual" => {
            let single_w = clamp_even_width(base_width.min(4096));
            let single_h = clamp_height(base_height);
            let primary = make_entry(true, 0, 0, single_w, single_h, scale)?;
            let secondary = make_entry(false, single_w as i32, 0, single_w, single_h, scale)?;
            DisplayControlMonitorLayout::new(&[primary, secondary]).map_err(|e| e.to_string())
        }
        "match-local" if local_monitors.len() > 1 => {
            if let Ok(layout) = build_from_local_monitors(local_monitors, scale) {
                return Ok(layout);
            }
            let primary = make_entry(true, 0, 0, base_width, base_height, scale)?;
            DisplayControlMonitorLayout::new(&[primary]).map_err(|e| e.to_string())
        }
        "match-local" if local_monitors.len() == 1 => {
            let m = &local_monitors[0];
            let effective_scale = scale.or_else(|| {
                (100..=500)
                    .contains(&m.scale_percent)
                    .then_some(m.scale_percent)
            });
            let primary = make_entry(true, 0, 0, m.width, m.height, effective_scale)?;
            DisplayControlMonitorLayout::new(&[primary]).map_err(|e| e.to_string())
        }
        _ => {
            let primary = make_entry(true, 0, 0, base_width, base_height, scale)?;
            DisplayControlMonitorLayout::new(&[primary]).map_err(|e| e.to_string())
        }
    }
}

fn build_from_local_monitors(
    monitors: &[LocalMonitorSpec],
    override_scale: Option<u32>,
) -> Result<DisplayControlMonitorLayout, String> {
    let primary_idx = monitors.iter().position(|m| m.primary).unwrap_or(0);
    let origin_x = monitors[primary_idx].left;
    let origin_y = monitors[primary_idx].top;

    let mut normalized: Vec<(bool, i32, i32, u32, u32, Option<u32>)> = Vec::new();
    for (idx, m) in monitors.iter().take(16).enumerate() {
        let is_primary = idx == primary_idx;
        let left = if is_primary {
            0
        } else {
            m.left.saturating_sub(origin_x)
        };
        let top = if is_primary {
            0
        } else {
            m.top.saturating_sub(origin_y)
        };
        let eff_scale = override_scale.or_else(|| {
            (100..=500)
                .contains(&m.scale_percent)
                .then_some(m.scale_percent)
        });
        normalized.push((
            is_primary,
            left,
            top,
            clamp_even_width(m.width),
            clamp_height(m.height),
            eff_scale,
        ));
    }

    if let Ok(built) = try_entries(&normalized) {
        return Ok(built);
    }

    // Fallback when OS monitor coordinates have rounding gaps/overlaps across mixed DPIs:
    // arrange monitors cleanly side-by-side starting with the primary monitor at (0, 0).
    let mut cursor_x = 0_i32;
    let mut linear = Vec::with_capacity(normalized.len());
    let primary = normalized[primary_idx];
    linear.push((true, 0, 0, primary.3, primary.4, primary.5));
    cursor_x = cursor_x.saturating_add(primary.3 as i32);
    for (idx, item) in normalized.iter().enumerate() {
        if idx == primary_idx {
            continue;
        }
        if cursor_x + item.3 as i32 > MAX_SURFACE_WIDTH as i32 {
            break;
        }
        linear.push((false, cursor_x, 0, item.3, item.4, item.5));
        cursor_x = cursor_x.saturating_add(item.3 as i32);
    }
    try_entries(&linear)
}

type MonitorEntrySpec = (bool, i32, i32, u32, u32, Option<u32>);

fn try_entries(specs: &[MonitorEntrySpec]) -> Result<DisplayControlMonitorLayout, String> {
    let mut entries = Vec::with_capacity(specs.len());
    for &(primary, left, top, w, h, scale) in specs {
        entries.push(make_entry(primary, left, top, w, h, scale)?);
    }
    DisplayControlMonitorLayout::new(&entries).map_err(|e| e.to_string())
}

pub(super) fn initial_gcc_monitor_layout(
    profile: &Value,
    base_width: u16,
    base_height: u16,
) -> Option<ClientMonitorData> {
    if profile["rdpMonitorLayout"].as_str() != Some("dual") {
        return None;
    }
    let w = i32::from(base_width.min(4096));
    let h = i32::from(base_height);
    Some(ClientMonitorData {
        monitors: vec![
            Monitor {
                left: 0,
                top: 0,
                right: w - 1,
                bottom: h - 1,
                flags: MonitorFlags::PRIMARY,
            },
            Monitor {
                left: w,
                top: 0,
                right: w * 2 - 1,
                bottom: h - 1,
                flags: MonitorFlags::empty(),
            },
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_single_dual_and_match_local_layouts() {
        let single = build_monitor_layout("single", 2560, 1440, Some(150), &[]).unwrap();
        assert_eq!(single.monitors().len(), 1);
        assert_eq!(single.monitors()[0].dimensions(), (2560, 1440));
        assert_eq!(single.monitors()[0].desktop_scale_factor(), Some(150));

        let dual = build_monitor_layout("dual", 2560, 1440, None, &[]).unwrap();
        assert_eq!(dual.monitors().len(), 2);
        assert!(dual.monitors()[0].is_primary());
        assert_eq!(dual.monitors()[0].position(), Some((0, 0)));
        assert_eq!(dual.monitors()[1].position(), Some((2560, 0)));

        let local = vec![
            LocalMonitorSpec {
                left: -1920,
                top: 0,
                width: 1920,
                height: 1080,
                primary: false,
                scale_percent: 100,
            },
            LocalMonitorSpec {
                left: 0,
                top: 0,
                width: 2560,
                height: 1440,
                primary: true,
                scale_percent: 200,
            },
        ];
        let matched = build_monitor_layout("match-local", 1280, 800, None, &local).unwrap();
        assert_eq!(matched.monitors().len(), 2);
        assert!(matched.monitors()[1].is_primary());
        assert_eq!(matched.monitors()[1].position(), Some((0, 0)));
        assert_eq!(matched.monitors()[0].position(), Some((-1920, 0)));
    }
}
