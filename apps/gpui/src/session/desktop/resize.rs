use super::*;
type Request = (u16, u16, Option<u32>);

#[derive(Default)]
pub(super) struct Resize {
    pub viewport: Rc<Cell<Size<Pixels>>>,
    pub target: Rc<Cell<Option<Request>>>,
    timer: Option<Task<()>>,
    feedback: Option<(bool, Task<()>)>,
}

impl Resize {
    pub(super) fn waiting(&self) -> bool {
        matches!(self.feedback, Some((true, _)))
    }

    pub(super) fn clear_feedback(&mut self) {
        self.feedback = None;
    }

    pub(super) fn show_feedback(&mut self, waiting: bool, cx: &mut Context<Workspace>) {
        let task = cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_secs(if waiting { 10 } else { 4 }))
                .await;
            let _ = view.update(cx, |ws, cx| {
                let Some(d) = ws.sessions.desktop.as_mut() else {
                    return;
                };
                if waiting {
                    d.resize.show_feedback(false, cx);
                } else {
                    d.resize.clear_feedback();
                    cx.notify();
                }
            });
        });
        self.feedback = Some((waiting, task));
        cx.notify();
    }

    pub(super) fn message(&self, zh: bool) -> Option<&'static str> {
        self.feedback.as_ref().map(|(waiting, _)| {
            if *waiting {
                tr(
                    zh,
                    "等待远端调整分辨率…",
                    "Waiting for the remote desktop to resize…",
                )
            } else {
                tr(zh, "远端分辨率未变化", "Remote resolution unchanged")
            }
        })
    }
}

pub(super) fn reconnect_resolution(view: Size<Pixels>, dpr: f32) -> Option<String> {
    if view.width <= px(0.) || view.height <= px(0.) {
        return None;
    }
    let factor = dpr.clamp(1., 2.);
    let width = (f32::from(view.width) * factor).clamp(320., 3840.) as u16 & !1;
    let height = (f32::from(view.height) * factor).clamp(240., 2160.) as u16 & !1;
    Some(format!("{width}x{height}"))
}

pub(super) fn request(
    view: Size<Pixels>,
    dpr: f32,
    resolution: &str,
    rdp: bool,
    scale: Option<u32>,
) -> Option<Request> {
    let (width, height) = if resolution == "follow" {
        if view.width <= px(0.) || view.height <= px(0.) {
            return None;
        }
        (
            ((f32::from(view.width) * dpr).clamp(320., 8192.) as u16) & !1,
            (f32::from(view.height) * dpr).round().clamp(200., 4320.) as u16,
        )
    } else {
        let (w, h) = resolution.split_once('x')?;
        (w.parse().ok()?, h.parse().ok()?)
    };
    let scale = if rdp {
        scale.or_else(|| {
            if dpr <= 1.05 {
                return None;
            }
            let target = (dpr * 100.).round() as u32;
            [100u32, 125, 150, 175, 200, 250, 300, 400, 500]
                .into_iter()
                .min_by_key(|v| v.abs_diff(target))
        })
    } else {
        None
    };
    Some((width, height, scale))
}
impl Workspace {
    pub(super) fn queue_desktop_resize(
        &mut self,
        generation: Option<u32>,
        next: Option<Request>,
        cx: &mut Context<Self>,
    ) {
        let Some(d) = &mut self.sessions.desktop else {
            return;
        };
        if d.surface.as_ref().map(Surface::generation) != generation
            || next != d.resize.target.get()
        {
            return;
        }
        d.resize.timer = None;
        let Some((width, height, scale)) = next else {
            return;
        };
        d.resize.timer = Some(cx.spawn(async move |view, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(250))
                .await;
            let _ = view.update(cx, |ws, cx| {
                let Some(d) = &mut ws.sessions.desktop else {
                    return;
                };
                let Some(o) = ws.sessions.desktop_settings.get(&d.id) else {
                    return;
                };
                if ws.store.locked
                    || ws.sessions.active.as_ref() != Some(&d.id)
                    || o.read_only
                    || d.resize.target.get() != next
                    || d.surface.as_ref().map(Surface::generation) != generation
                    || (d.size == (width, height) && (scale.is_none() || scale == o.rdp_scale))
                {
                    return;
                }
                if o.connection_busy || !o.pending.is_empty() || d.resize.waiting() {
                    // Retry this pending size on the first frame after the display change.
                    d.resize.target.set(None);
                    return;
                }
                if let Err(err) = d.send(DesktopInput::Resize {
                    width,
                    height,
                    scale,
                }) {
                    ws.show_error(err.into(), cx);
                } else {
                    d.resize.show_feedback(true, cx);
                }
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::{display, display_scale, reconnect_resolution, request};
    #[test]
    fn status_reports_device_scale_and_independent_stretch_axes() {
        let view = size(px(960.), px(540.));
        assert_eq!(display_scale(view, (1920, 1080), "fit", 1.5), "75%");
        assert_eq!(display_scale(view, (1920, 1080), "actual", 1.5), "100%");
        assert_eq!(display_scale(view, (800, 480), "fit", 2.), "200%");
        assert_eq!(display_scale(view, (1920, 720), "stretch", 2.), "50% × 75%");
        assert_eq!(display_scale(view, (960, 720), "stretch", 2.), "100% × 75%");
    }
    #[test]
    fn legacy_resize_matches_viewport_with_even_bounded_dimensions() {
        for (w, h, dpr, expected) in [
            (0., 600., 1., None),
            (803., 601., 1.5, Some("1204x900")),
            (803., 601., 3., Some("1606x1202")),
            (100., 99., 1., Some("320x240")),
            (5000., 3000., 1., Some("3840x2160")),
        ] {
            assert_eq!(
                reconnect_resolution(size(px(w), px(h)), dpr).as_deref(),
                expected
            );
        }
    }
    use gpui_kit::{Bounds, point, px, size};
    #[test]
    fn fit_never_upscales_and_actual_accounts_for_device_pixels() {
        let area = Bounds::new(point(px(0.), px(0.)), size(px(1200.), px(800.)));
        assert_eq!(
            display(area, (800, 600), "fit", 2.).size,
            size(px(800.), px(600.))
        );
        assert_eq!(
            display(area, (800, 600), "actual", 2.).size,
            size(px(400.), px(300.))
        );
        assert_eq!(display(area, (800, 600), "stretch", 2.).size, area.size);
        assert_eq!(
            request(size(px(801.), px(600.)), 1.5, "follow", true, None),
            Some((1200, 900, Some(150)))
        );
        assert_eq!(request(area.size, 2., "keep", false, None), None);
    }
}
