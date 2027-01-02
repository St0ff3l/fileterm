use super::*;
use crate::ui::{text, unit};
use gpui_kit::component::button::ButtonVariants;

#[derive(Default)]
pub(super) struct Stats {
    frames: u64,
    bytes: u64,
    read: Duration,
    pub(super) draw: Rc<Cell<Option<Duration>>>,
    sample: Option<Sample>,
    timer: Option<Task<()>>,
    opened: bool,
    latency_ms: Option<u32>,
}

#[derive(Clone, Copy)]
struct Sample {
    fps: f64,
    kib: f64,
    read: Duration,
    draw: Option<Duration>,
}

impl Stats {
    fn sample(&mut self, elapsed: Duration) {
        let seconds = elapsed.as_secs_f64().max(0.001);
        self.sample = Some(Sample {
            fps: std::mem::take(&mut self.frames) as f64 / seconds,
            kib: std::mem::take(&mut self.bytes) as f64 / 1024. / seconds,
            read: self.read,
            draw: self.draw.get(),
        });
    }

    pub(super) fn record(&mut self, bytes: u64, read: Duration, cx: &mut Context<Workspace>) {
        self.read = read;
        if self.timer.is_some() {
            self.frames += 1;
            self.bytes += bytes;
            return;
        }
        // The frame that makes the canvas ready is the baseline for Tauri's first sample.
        let mut last = cx.background_executor().now();
        self.timer = Some(cx.spawn(async move |view, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let now = cx.background_executor().now();
                if view
                    .update(cx, |ws, cx| {
                        if let Some(d) = ws.sessions.desktop.as_mut() {
                            d.stats.sample(now - last);
                            let latency = d.surface.as_ref().and_then(Surface::latency_ms);
                            let changed = d.stats.latency_ms != latency;
                            d.stats.latency_ms = latency;
                            if d.stats.opened || changed {
                                cx.notify();
                            }
                        }
                    })
                    .is_err()
                {
                    break;
                }
                last = now;
            }
        }));
    }
}

impl Desktop {
    pub(super) fn scale_label(&self, o: &Options, w: &Window) -> Option<String> {
        let view = self.resize.viewport.get();
        if view.width <= px(0.) || view.height <= px(0.) || self.size.0 == 0 || self.size.1 == 0 {
            return None;
        }
        let dpr = if o.retina {
            w.scale_factor().clamp(1., 3.)
        } else {
            1.
        };
        Some(display_scale(
            view,
            self.monitor.region(self.size).1,
            &o.view_mode,
            dpr,
        ))
    }
}

fn rate(kib: f64) -> String {
    if kib >= 1024. {
        format!("{:.1} MiB/s", kib / 1024.)
    } else {
        format!("{kib:.1} KiB/s")
    }
}

fn bars(color: Hsla) -> Div {
    div().flex().items_end().gap(unit(1.5)).children(
        [3., 6., 9., 11.].map(|h| div().w(unit(2.)).h(unit(h)).rounded(unit(1.)).bg(color)),
    )
}

impl Workspace {
    pub(super) fn desktop_stats(
        &self,
        id: &str,
        rdp: bool,
        standard: bool,
        ready: bool,
        w: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let title = tr(zh, "会话统计", "Session stats");
        let d = self
            .sessions
            .desktop
            .as_ref()
            .filter(|d| ready && d.id == id);
        let o = self.sessions.desktop_settings.get(id);
        let limit = o.map_or(60, |o| o.rate);
        let sample = d.and_then(|d| d.stats.sample);
        let scale = d.and_then(|d| d.scale_label(o?, w));
        let resolution = d.map(|d| format!("{} × {}", d.size.0, d.size.1));
        let label = if ready {
            d.and_then(|d| d.surface.as_ref())
                .and_then(Surface::latency_ms)
                .map_or_else(|| "— ms".to_string(), |ms| format!("{ms}ms"))
        } else {
            title.to_string()
        };
        let color = if ready {
            p.success
        } else if self.sessions.snapshot["sessions"][id]["connected"] == true
            || self
                .sessions
                .tabs
                .iter()
                .any(|t| t["id"] == id && t["status"] == "connecting")
        {
            p.warning
        } else {
            p.faint
        };
        let tab = id.to_owned();
        let owner = cx.weak_entity();
        let protocol = if rdp { "RDP" } else { "VNC" };
        let security = if !rdp {
            "VNC"
        } else if standard {
            "RC4"
        } else {
            "TLS"
        };
        gpui_kit::base::Popover::new("desktop-stats-popover")
            .anchor(Anchor::TopRight)
            .offset(unit(6.))
            .trigger_with(move |open, _, cx| {
                let button = p
                    .action_button("desktop-stats")
                    .ghost()
                    .h(unit(24.))
                    .px(unit(8.))
                    .gap(unit(5.))
                    .rounded(unit(6.))
                    .when(open, |b| {
                        b.bg(if ready {
                            p.success_surface
                        } else {
                            p.accent_muted
                        })
                    })
                    .text_color(if open {
                        p.highlight
                    } else if ready {
                        p.text
                    } else {
                        p.muted
                    })
                    .child(bars(color))
                    .child(
                        div()
                            .font(crate::ui::mono(cx))
                            .text_size(text(11.))
                            .child(label),
                    )
                    .map(crate::ui::button_tip(title));
                PopoverTrigger {
                    key: "desktop-stats-focus",
                    button,
                    open,
                    disabled: false,
                }
                .into_any_element()
            })
            .on_open_change(move |open, _, cx| {
                let _ = owner.update(cx, |ws, _| {
                    if let Some(d) = ws.sessions.desktop.as_mut().filter(|d| d.id == tab) {
                        d.stats.opened = *open;
                    }
                });
            })
            .content(move |_, _, cx| {
                let ms = |duration: Duration| format!("{:.1} ms", duration.as_secs_f64() * 1000.);
                let item = |label: &'static str, value: Option<String>, accent| {
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(unit(2.))
                        .text_size(text(11.))
                        .line_height(unit(16.5))
                        .text_color(p.faint)
                        .child(label)
                        .child(
                            div()
                                .font(crate::ui::mono(cx))
                                .text_size(text(12.))
                                .line_height(unit(18.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(if value.is_some() { accent } else { p.text })
                                .child(value.unwrap_or_else(|| "—".into())),
                        )
                };
                let row = || div().flex().gap(unit(16.));
                div()
                    .id("desktop-stats-card")
                    .test_support()
                    .w(unit(266.))
                    .flex()
                    .flex_col()
                    .gap(unit(10.))
                    .p(unit(8.))
                    .text_size(text(12.))
                    .text_color(p.text)
                    .bg(p.context_menu)
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.menu_border)
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(unit(6.))
                            .pb(unit(8.))
                            .border_b_1()
                            .border_color(p.border)
                            .child(bars(if ready { p.success } else { p.faint }))
                            .child(
                                div()
                                    .flex_1()
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(title),
                            )
                            .child(
                                div()
                                    .font(crate::ui::mono(cx))
                                    .text_size(text(11.))
                                    .line_height(unit(16.5))
                                    .px(unit(6.))
                                    .py(unit(2.))
                                    .rounded(unit(4.))
                                    .bg(if ready { p.success_surface } else { p.chip })
                                    .text_color(if ready { p.success } else { p.faint })
                                    .child(if ready {
                                        format!("{limit} FPS")
                                    } else {
                                        tr(zh, "未连接", "Offline").into()
                                    }),
                            ),
                    )
                    .child(
                        row()
                            .child(item(
                                tr(zh, "画面更新帧率", "Display update rate"),
                                sample.map(|s| format!("{:.1} FPS", s.fps)),
                                p.success,
                            ))
                            .child(item(
                                tr(zh, "远端分辨率", "Remote resolution"),
                                resolution,
                                p.text,
                            )),
                    )
                    .child(
                        row()
                            .child(item(
                                tr(zh, "本地画面数据量", "Local frame data"),
                                sample.map(|s| rate(s.kib)),
                                p.info,
                            ))
                            .child(item(tr(zh, "本地缩放", "Local scaling"), scale, p.text)),
                    )
                    .child(
                        row()
                            .child(item(
                                tr(zh, "本地取帧耗时", "Local frame read time"),
                                sample.map(|s| ms(s.read)),
                                p.text,
                            ))
                            .child(item(
                                tr(zh, "本地绘制耗时", "Local frame draw time"),
                                sample.and_then(|s| s.draw.map(ms)),
                                p.text,
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .border_t_1()
                            .border_color(p.border)
                            .pt(unit(8.))
                            .text_size(text(11.))
                            .line_height(unit(16.5))
                            .text_color(p.faint)
                            .child(format!("{protocol} · {limit} FPS"))
                            .child(
                                div()
                                    .id("desktop-stats-security")
                                    .when(rdp && !standard, |d| {
                                        d.flex()
                                            .items_center()
                                            .gap(unit(4.))
                                            .text_color(p.success)
                                            .font_weight(FontWeight::SEMIBOLD)
                                            .child(icon("app-lock", 12., p.success))
                                    })
                                    .when(rdp && standard, |d| {
                                        d.tooltip(move |w, cx| {
                                            crate::ui::compact_tip(
                                                crate::editor::rdp_standard_hint(zh),
                                                w,
                                                cx,
                                            )
                                        })
                                    })
                                    .child(security),
                            ),
                    )
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Duration, Stats, rate};
    #[gpui_kit::test]
    fn stats_menu_samples_idle_desktop(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        super::super::toolbar::tests::ready_desktop(&view, cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                let stats = &mut ws.sessions.desktop.as_mut().unwrap().stats;
                stats.record(4096, Duration::from_millis(9), cx);
                stats.record(1024, Duration::from_millis(4), cx);
            });
            w.render_frame(cx);
            w.click("desktop-stats", cx);
            w.render_frame(cx);
            assert!(w.try_find("desktop-stats-card").is_some());
        });
        cx.run_until_parked();
        for fps in [1., 0.] {
            cx.executor().advance_clock(Duration::from_secs(1));
            cx.run_until_parked();
            cx.update(|_, cx| {
                let stats = &view.read(cx).sessions.desktop.as_ref().unwrap().stats;
                assert!(stats.opened);
                let sample = stats.sample.unwrap();
                assert_eq!(sample.fps, fps);
                assert_eq!(sample.kib, fps);
                assert_eq!(sample.read, Duration::from_millis(4));
            });
        }
        cx.update(|w, cx| {
            w.press("escape", cx);
            w.render_frame(cx);
            assert!(w.try_find("desktop-stats-card").is_none());
            assert_eq!(w.find("desktop-stats").focused(), Some(true));
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn sampling_uses_elapsed_time_and_resets_idle_frame_counts() {
        let mut stats = Stats {
            frames: 45,
            bytes: 3 * 1024 * 1024,
            ..Default::default()
        };
        stats.sample(Duration::from_millis(1500));
        let sample = stats.sample.unwrap();
        assert_eq!(sample.fps, 30.);
        assert_eq!(rate(sample.kib), "2.0 MiB/s");
        stats.sample(Duration::from_secs(1));
        assert_eq!(stats.sample.unwrap().fps, 0.);
        assert_eq!(rate(stats.sample.unwrap().kib), "0.0 KiB/s");
    }
}
