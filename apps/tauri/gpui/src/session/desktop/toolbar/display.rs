use super::*;
use crate::ui::select::select;
use serde_json::json;

fn reconnect(action: Action, legacy: bool) -> bool {
    match action {
        Action::Graphics(_) => true,
        Action::Resolution(value) => legacy && value != "keep",
        Action::Scale(_) => legacy,
        _ => false,
    }
}

impl Workspace {
    pub(super) fn save_display(
        &mut self,
        id: &str,
        action: Action,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(profile) = self
            .sessions
            .tabs
            .iter()
            .find(|t| t["id"] == id)
            .and_then(|t| t["profileId"].as_str())
        else {
            return;
        };
        let Some(o) = self.sessions.desktop_settings.get_mut(id) else {
            return;
        };
        let Some(d) = self.sessions.desktop.as_mut().filter(|d| d.id == id) else {
            return;
        };
        if o.display_busy {
            return;
        }
        let mut change = native_desktop::DisplaySettings::default();
        let retina = !o.retina;
        let map = !o.map_cmd;
        match action {
            Action::Map => {
                d.release();
                change.map_cmd_to_ctrl = Some(map);
            }
            Action::Mode(mode) => change.view_mode = Some(mode.into()),
            Action::Rate(rate) => change.frame_rate = Some(rate),
            Action::Resolution(value) => change.resolution = Some(value.into()),
            Action::Retina => change.retina_scale = Some(retina),
            Action::Scale(value) if !o.read_only => change.rdp_scale = Some(value),
            Action::Graphics(value) => change.graphics_mode = Some(value.into()),
            _ => return,
        }
        let legacy = self.sessions.snapshot["sessions"][id]["rdpResizeOnReconnect"] == true;
        let generation = d.surface.as_ref().map(Surface::generation);
        o.display_busy = true;
        cx.notify();
        let job = self.store.runtime.spawn(native_desktop::set_display(
            self.store.app.clone(),
            profile.to_owned(),
            change,
        ));
        let id = id.to_owned();
        cx.spawn_in(w, async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update_in(cx, |ws, w, cx| {
                let Some(o) = ws.sessions.desktop_settings.get_mut(&id) else {
                    return;
                };
                o.display_busy = false;
                cx.notify();
                if ws.store.locked {
                    return;
                }
                let snapshot = match result {
                    Ok(s) => s,
                    Err(e) => return ws.show_error(e, cx),
                };
                match action {
                    Action::Map => o.map_cmd = map,
                    Action::Mode(mode) => o.view_mode = mode.into(),
                    Action::Rate(rate) => o.rate = rate.into(),
                    Action::Resolution(value) => o.resolution = value.into(),
                    Action::Retina => o.retina = retina,
                    Action::Scale(value) => {
                        o.rdp_scale = (value != 0).then_some(value);
                        o.scale_pending = generation;
                    }
                    _ => {}
                }
                ws.sessions.apply(snapshot, cx);
                if let Err(e) = ws.store.reload() {
                    ws.show_error(e, cx);
                }
                let Some(d) = ws.sessions.desktop.as_mut().filter(|d| d.id == id) else {
                    return;
                };
                let Some(surface) = d
                    .surface
                    .clone()
                    .filter(|s| Some(s.generation()) == generation && !s.closed())
                else {
                    return;
                };
                if ws.sessions.active.as_ref() != Some(&id) {
                    return;
                }
                if reconnect(action, legacy) {
                    d.release();
                    ws.snapshot_task(
                        commands::app_reconnect_tab(ws.store.app.clone(), id.clone()),
                        false,
                        w,
                        cx,
                    );
                } else if let Action::Scale(scale) = action {
                    let Some(o) = ws.sessions.desktop_settings.get_mut(&id) else {
                        return;
                    };
                    if o.read_only {
                        o.scale_pending = generation;
                        return;
                    }
                    o.display_busy = true;
                    let job = ws
                        .store
                        .runtime
                        .spawn(async move { surface.apply_rdp_scale(scale).await });
                    cx.spawn(async move |view, cx| {
                        let applied = job.await.unwrap_or(false);
                        let _ = view.update(cx, |ws, cx| {
                            if let Some(o) = ws.sessions.desktop_settings.get_mut(&id) {
                                o.display_busy = false;
                                o.scale_pending = generation.filter(|_| !applied);
                                cx.notify();
                            }
                        });
                    })
                    .detach();
                }
            });
        })
        .detach();
    }

    pub(super) fn display_selects(
        &self,
        id: &str,
        rdp: bool,
        profile: Option<&Value>,
        ready: bool,
        cx: &Context<Self>,
    ) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let settings = self.sessions.desktop_settings.get(id);
        let busy = self.sessions.desktop.is_none()
            || profile.is_none()
            || settings.is_none_or(|s| s.display_busy);
        let row = |key: &'static str,
                   label: &'static str,
                   current: Value,
                   items: Vec<(Value, String)>,
                   disabled,
                   action: fn(Value) -> Option<Action>| {
            let tab = id.to_owned();
            let field = select(key, current, items, p, cx, move |ws, v, w, cx| {
                if let Some(a) = action(v) {
                    ws.desktop_action(&tab, a, w, cx)
                }
            })
            .compact(disabled);
            div()
                .flex()
                .flex_col()
                .gap(unit(4.))
                .text_size(crate::ui::text(12.))
                .text_color(p.text)
                .child(label)
                .child(div().flex().w_full().child(field))
        };
        let mut panel = div().flex().flex_col().gap(unit(8.)).w(unit(232.));
        if rdp {
            let scale = settings.and_then(|s| s.rdp_scale).unwrap_or_default();
            panel = panel.child(row(
                "desktop-scale",
                tr(zh, "远端界面缩放", "Remote UI scaling"),
                json!(scale),
                [0, 100, 125, 150, 175, 200, 250, 300, 400, 500]
                    .into_iter()
                    .map(|n| {
                        (
                            json!(n),
                            if n == 0 {
                                tr(zh, "自动", "Automatic").into()
                            } else {
                                format!("{n}%")
                            },
                        )
                    })
                    .collect(),
                busy || !ready || settings.is_some_and(|s| s.read_only),
                |v| Some(Action::Scale(v.as_u64()?.try_into().ok()?)),
            ));
            if let Some(pending) =
                settings.and_then(|s| s.scale_pending.filter(|_| !s.display_busy))
                && self
                    .sessions
                    .desktop
                    .as_ref()
                    .and_then(|d| d.surface.as_ref())
                    .is_some_and(|s| s.generation() == pending)
            {
                panel = panel.child(
                    div()
                        .text_size(crate::ui::text(11.))
                        .text_color(p.warning)
                        .whitespace_normal()
                        .child(tr(
                            zh,
                            "远端界面缩放已保存。当前会话未确认更改，请重连。",
                            "Scaling saved. Reconnect to apply it to this session.",
                        )),
                );
            }
            let graphics = profile
                .and_then(|v| v["rdpGraphicsMode"].as_str())
                .unwrap_or("quality");
            panel = panel.child(row(
                "desktop-graphics",
                tr(zh, "画质与帧率", "Graphics mode"),
                json!(graphics),
                vec![
                    (
                        json!("quality"),
                        tr(zh, "高清画质（清晰文字）", "Sharp quality (Clear text)").into(),
                    ),
                    (
                        json!("smooth"),
                        tr(zh, "流畅优先（H.264 高帧率）", "Smooth H.264 (High FPS)").into(),
                    ),
                ],
                busy,
                |v| match v.as_str()? {
                    "quality" => Some(Action::Graphics("quality")),
                    "smooth" => Some(Action::Graphics("smooth")),
                    _ => None,
                },
            ));
        }
        panel.child(row(
            "desktop-refresh",
            tr(zh, "画面刷新上限", "Display refresh limit"),
            json!(settings.map_or(30, |s| s.rate)),
            [10, 15, 25, 30, 60]
                .into_iter()
                .map(|n| {
                    (
                        json!(n),
                        if zh {
                            format!("最多 {n} FPS")
                        } else {
                            format!("Up to {n} FPS")
                        },
                    )
                })
                .collect(),
            busy,
            |v| Some(Action::Rate(v.as_u64()?.try_into().ok()?)),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Action, reconnect};
    #[test]
    fn reconnect_only_for_mode_and_legacy_resolution_changes() {
        assert!(reconnect(Action::Graphics("quality"), false));
        for legacy in [false, true] {
            assert_eq!(reconnect(Action::Scale(125), legacy), legacy);
            assert_eq!(reconnect(Action::Resolution("follow"), legacy), legacy);
            assert!(!reconnect(Action::Resolution("keep"), legacy));
            assert!(!reconnect(Action::Rate(25), legacy));
        }
    }
}
