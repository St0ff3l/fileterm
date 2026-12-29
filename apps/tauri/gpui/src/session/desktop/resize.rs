use super::*;
type Request = (u16, u16, Option<u32>);

#[derive(Default)]
pub(super) struct Resize {
    pub target: Rc<Cell<Option<Request>>>,
    timer: Option<Task<()>>,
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
                let Some(d) = &ws.sessions.desktop else {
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
                if let Err(err) = d.send(DesktopInput::Resize {
                    width,
                    height,
                    scale,
                }) {
                    ws.show_error(err.into(), cx);
                }
            });
        }));
    }
}

#[cfg(test)]
mod tests {
    use super::{display, request};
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
