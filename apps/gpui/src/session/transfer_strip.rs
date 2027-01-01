use crate::{
    Workspace, tr,
    ui::{compact_tip, inherited_icon, text, unit},
};
use gpui_kit::{
    base::{Button, SelectableText},
    prelude::*,
    *,
};
use serde_json::Value;

struct JumpRoute {
    names: String,
    endpoints: Option<String>,
}

// Mirror resolveSshJumpRoute using saved profiles only. When masking is enabled,
// addresses must never be handed to a tooltip or an accessibility client.
fn jump_route(profiles: &[Value], target_id: &str, masked: bool) -> Option<JumpRoute> {
    let profile = |id: &str| {
        profiles
            .iter()
            .find(|p| p["id"] == id)
            .filter(|p| p["type"] == "ssh")
    };
    let proxy = |p: &Value| {
        p["proxyProfileId"].as_str().is_some_and(|s| !s.is_empty())
            || p["proxy"]["type"]
                .as_str()
                .is_some_and(|s| !s.is_empty() && s != "none")
    };
    let target = profile(target_id)?;
    let mut hops = Vec::new();
    if let Some(ids) = target.get("jumpProfileIds") {
        let ids = ids.as_array()?;
        if ids.len() > 8 {
            return None;
        }
        for id in ids {
            hops.push(profile(id.as_str().filter(|id| !id.trim().is_empty())?)?);
        }
    } else {
        let mut current = target;
        while let Some(id) = current["jumpProfileId"].as_str().filter(|s| !s.is_empty()) {
            if hops.len() >= 8 {
                return None;
            }
            current = profile(id)?;
            hops.push(current);
        }
        hops.reverse();
    }
    if hops.is_empty() || proxy(target) {
        return None;
    }
    for (i, hop) in hops.iter().enumerate() {
        if hop["id"] == target_id
            || hops[..i].iter().any(|h| h["id"] == hop["id"])
            || (i > 0 && proxy(hop))
            || !hop["sshNetworkInterface"].is_null()
        {
            return None;
        }
    }
    hops.push(target);
    let names = hops
        .iter()
        .map(|p| p["name"].as_str())
        .collect::<Option<Vec<_>>>()?
        .join(" → ");
    let endpoints = if masked {
        None
    } else {
        hops.iter()
            .map(|p| Some(format!("{}:{}", p["host"].as_str()?, p["port"].as_u64()?)))
            .collect::<Option<Vec<_>>>()
            .map(|list| list.join(" → "))
    };
    Some(JumpRoute { names, endpoints })
}

fn summary_text(zh: bool, active: usize, pending: bool) -> String {
    if active == 0 && pending {
        tr(zh, "更新中...", "Updating...").to_owned()
    } else {
        format!("{active} {}", tr(zh, "个任务运行中", "tasks running"))
    }
}

impl Workspace {
    fn hide_session_button(&self, id: String, cx: &Context<Self>) -> impl IntoElement + use<> {
        let p = self.palette;
        let label = tr(self.zh, "隐藏到后台会话", "Hide in background sessions");
        let hide = Button::new("hide-session")
            .size(unit(18.))
            .cursor_pointer()
            .rounded_full()
            .border_1()
            .accessibility_label(format!("{label}: {id}"))
            .tooltip(move |w, cx| compact_tip(label, w, cx))
            .focus_visible(|s| {
                s.shadow(vec![
                    BoxShadow::new(px(0.), px(0.), p.focus_ring).spread_radius(unit(2.)),
                ])
            })
            .child(inherited_icon("app-eye-off", 11.))
            .on_click(cx.listener(move |ws, _, w, cx| {
                cx.stop_propagation();
                if ws.sessions.active.as_deref() == Some(id.as_str()) {
                    ws.hide_external_session(id.clone(), w, cx);
                }
            }));
        crate::chrome::HoverButton::new(
            div().id("transfer-hide-hover").size(unit(18.)).flex_none(),
            move |d, t| {
                d.child(
                    hide.border_color(p.border.opacity(t))
                        .bg(p.hover.opacity(t))
                        .text_color(p.hover_color(p.faint, p.text, t)),
                )
            },
        )
    }

    fn transfer_session_id(
        &self,
        id: &str,
        tab: Option<&Value>,
        width: f32,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let mono = crate::ui::mono(cx);
        let status = tab.and_then(|t| t["status"].as_str()).unwrap_or("idle");
        let source = tab
            .and_then(|t| t["source"].as_str())
            .filter(|s| matches!(*s, "cli" | "mcp"));
        let title = id.to_owned();
        div()
            .id("transfer-session-id")
            .test_support()
            .aria_label(id.to_owned())
            .flex()
            .items_center()
            .gap(unit(6.))
            .min_w_0()
            .overflow_hidden()
            .rounded_full()
            .border_1()
            .border_color(p.border)
            .bg(p.inset)
            .h(unit(18.))
            .pl(unit(7.))
            .pr(unit(8.))
            .max_w(unit((width * 0.52).min(560.)))
            .text_size(text(10.))
            .font_weight(FontWeight::MEDIUM)
            .child(p.status_indicator(status, 1.))
            .child(div().flex_none().text_color(p.faint).child(tr(
                self.zh,
                "会话 ID",
                "Session ID",
            )))
            .child(
                div()
                    .id("transfer-session-code")
                    .font(mono.clone())
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.text)
                    .min_w_0()
                    .cursor_text()
                    .tooltip(move |w, cx| compact_tip(title.clone(), w, cx))
                    .truncate()
                    .child(SelectableText::new(
                        format!("transfer-id-{id}"),
                        id.to_owned(),
                    )),
            )
            .when_some(source, |d, source| {
                let color = if source == "mcp" {
                    p.success
                } else {
                    p.highlight
                };
                let label = source.to_ascii_uppercase();
                let title = format!("{}: {label}", tr(self.zh, "来源", "Source"));
                d.child(
                    div()
                        .id("transfer-session-source")
                        .test_support()
                        .aria_label(title.clone())
                        .tooltip(move |w, cx| compact_tip(title.clone(), w, cx))
                        .flex()
                        .items_center()
                        .justify_center()
                        .flex_none()
                        .min_w(unit(30.))
                        .h(unit(15.))
                        .px(unit(5.))
                        .border_1()
                        .border_color(p.border.blend(color.opacity(0.42)))
                        .rounded_full()
                        .text_color(color)
                        .font(mono)
                        .text_size(text(9.))
                        .line_height(text(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(label),
                )
            })
            .when(tab.is_some_and(Self::can_hide_external_session), |d| {
                d.child(self.hide_session_button(id.to_owned(), cx))
            })
    }

    fn transfer_jump(&self, route: JumpRoute, width: f32) -> impl IntoElement + use<> {
        let label = tr(self.zh, "经跳板机", "Via jump host");
        let name = format!("{label}: {}", route.names);
        let title = match route.endpoints {
            Some(endpoints) => format!("{name} ({endpoints})"),
            None => name.clone(),
        };
        div()
            .id("transfer-session-jump")
            .test_support()
            .focusable()
            .tab_index(0)
            .tab_stop(true)
            .aria_label(name)
            .tooltip(move |w, cx| compact_tip(title.clone(), w, cx))
            .flex()
            .items_center()
            .min_w_0()
            .overflow_hidden()
            .max_w(unit((width * 0.42).min(420.)))
            .h(unit(15.))
            .gap(unit(4.))
            .text_color(self.palette.highlight)
            .text_size(text(9.))
            .line_height(text(15.))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().flex_none().opacity(0.86).child(label))
            .child(div().min_w_0().truncate().child(route.names))
    }

    pub(crate) fn transfer_strip(
        &self,
        session: Option<&str>,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let tab = session.and_then(|id| self.sessions.tabs.iter().find(|t| t["id"] == id));
        let full_width = session.is_none()
            || tab
                .is_some_and(|t| matches!(t["sessionType"].as_str(), Some("rdp" | "vnc" | "svn")));
        let left = if full_width {
            0.
        } else if self.server_mode() {
            self.host_width()
        } else {
            self.session_sidebar_width()
        };
        let prefs = &self.store.preferences;
        let route = tab.and_then(|t| {
            jump_route(
                &self.store.profiles,
                t["profileId"].as_str()?,
                prefs["maskConnectionAddresses"] == true,
            )
        });
        let width = crate::ui::design(w.viewport_size().width);
        let theme = crate::ui::presets::selected(prefs);
        let surface = if theme == "codex"
            || theme.starts_with("iterm2-")
            || prefs["themeConfig"]["baseThemeId"] == "codex"
        {
            p.elevated
        } else if p.dark {
            p.bg
        } else {
            p.hover
        };
        // Server management can open a connection in the background without a foreground tab.
        let pending = self.sessions.pending_opens > 0
            || self.sessions.pending_updates > 0
            || !self.sessions.connecting_profiles.is_empty();
        let summary = summary_text(zh, self.transfer_count(), pending);
        let title = tr(zh, "传输任务", "Transfers");
        let queue = session.is_none()
            && self.page == crate::Page::Transfers
            && !self.sessions.transfer_queue;
        let context = div()
            .flex()
            .items_center()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .gap(unit(10.))
            .child(
                div()
                    .id("transfer-queue")
                    .flex_none()
                    .text_color(p.text)
                    .text_size(text(11.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(queue, |d| {
                        d.role(Role::Button)
                            .aria_label(title)
                            .tab_index(0)
                            .cursor_pointer()
                            .hover(|s| s.text_color(p.highlight))
                            .focus_visible(|s| s.text_color(p.highlight))
                            .on_click(cx.listener(|ws, _, _, cx| {
                                ws.sessions.transfer_queue = true;
                                cx.notify();
                            }))
                    })
                    .child(title)
                    .test_support(),
            )
            .when_some(session, |d, id| {
                d.child(self.transfer_session_id(id, tab, width, cx))
            })
            .when_some(route, |d, route| d.child(self.transfer_jump(route, width)));
        div()
            .flex_none()
            .w_full()
            .h(unit(24.))
            .pl(unit(left))
            .child(
                div()
                    .id("transfer-strip")
                    .test_support()
                    .flex()
                    .items_center()
                    .w_full()
                    .h_full()
                    .px(unit(12.))
                    .bg(surface)
                    .border_t_1()
                    .border_color(if p.dark { p.border_default } else { p.border })
                    .child(context)
                    .child(
                        Button::new("session-transfers")
                            .accessibility_label(summary.clone())
                            .flex_none()
                            .h(unit(22.))
                            .px(unit(8.))
                            .border_1()
                            .border_color(transparent_black())
                            .rounded(unit(4.))
                            .cursor_pointer()
                            .text_color(p.faint)
                            .text_size(text(12.))
                            .font_weight(FontWeight::MEDIUM)
                            .hover(|s| s.text_color(p.text).bg(p.hover).border_color(p.border))
                            .focus_visible(|s| s.border_color(p.focus_ring))
                            .child(summary)
                            .on_click(cx.listener(|ws, _, _, cx| {
                                ws.toggle_transfer_center(cx);
                            })),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{jump_route, summary_text};
    use gpui_kit::{TestAppContext, px, size, test::TestWindowExt};
    use serde_json::json;

    #[test]
    fn ordered_and_legacy_routes_reject_cycles_and_proxy_conflicts() {
        let mut profiles = [
            json!({"type":"ssh","id":"1","name":"one","host":"edge.test","port":2222}),
            json!({"type":"ssh","id":"2","name":"two","jumpProfileId":"1","host":"gateway.test","port":22}),
            json!({"type":"ssh","id":"3","name":"three","jumpProfileId":"2","host":"target.test","port":22}),
        ];
        let route = jump_route(&profiles, "3", false).unwrap();
        assert_eq!(route.names, "one → two → three");
        assert_eq!(
            route.endpoints.as_deref(),
            Some("edge.test:2222 → gateway.test:22 → target.test:22")
        );
        profiles[0]["proxyProfileId"] = json!("proxy");
        let route = jump_route(&profiles, "3", true).unwrap();
        assert_eq!(route.names, "one → two → three");
        assert!(route.endpoints.is_none());
        profiles[0]["jumpProfileId"] = json!("3");
        profiles[0]["proxyProfileId"] = json!(null);
        assert!(jump_route(&profiles, "3", false).is_none());
        profiles[2]["jumpProfileIds"] = json!(["2", "1"]);
        assert_eq!(
            jump_route(&profiles, "3", false).unwrap().names,
            "two → one → three"
        );
        profiles[0]["sshNetworkInterface"] = json!({"name":"demo"});
        assert!(jump_route(&profiles, "3", false).is_none());
        profiles[0]["sshNetworkInterface"] = json!(null);
        for index in [0, 2] {
            profiles[index]["proxyProfileId"] = json!("proxy");
            assert!(jump_route(&profiles, "3", false).is_none());
            profiles[index]["proxyProfileId"] = json!(null);
        }
        profiles[0]["type"] = json!("ftp");
        assert!(jump_route(&profiles, "3", false).is_none());
        for invalid in [
            json!([]),
            json!(null),
            json!([" "]),
            json!(["2", "2"]),
            json!(["3"]),
            json!(["missing"]),
        ] {
            profiles[2]["jumpProfileIds"] = invalid;
            assert!(jump_route(&profiles, "3", false).is_none());
        }
    }

    #[test]
    fn eight_hops_are_valid_but_more_hide_the_route() {
        let mut profiles = (0..=9)
            .map(|n| json!({"type":"ssh","id":n.to_string(),"name":format!("hop-{n}")}))
            .collect::<Vec<_>>();
        for (i, profile) in profiles.iter_mut().enumerate().skip(1) {
            profile["jumpProfileId"] = json!((i - 1).to_string());
        }
        assert!(jump_route(&profiles, "8", false).is_some());
        assert!(jump_route(&profiles, "9", false).is_none());
        for count in [8, 9] {
            profiles[9]["jumpProfileIds"] =
                json!((0..count).map(|n| n.to_string()).collect::<Vec<_>>());
            assert_eq!(jump_route(&profiles, "9", false).is_some(), count == 8);
        }
    }

    #[test]
    fn running_count_precedes_busy_and_zero() {
        assert_eq!(summary_text(true, 3, true), "3 个任务运行中");
        assert_eq!(summary_text(false, 3, false), "3 tasks running");
        assert_eq!(summary_text(true, 0, true), "更新中...");
        assert_eq!(summary_text(false, 0, true), "Updating...");
        assert_eq!(summary_text(false, 0, false), "0 tasks running");
    }

    #[gpui_kit::test]
    fn external_source_and_route_leave_summary_visible(cx: &mut TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            assert!(w.try_find("transfer-session-source").is_none());
            assert!(w.try_find("transfer-session-jump").is_none());
            assert!(w.try_find("hide-session").is_none());
            assert_eq!(w.find("session-transfers").label(), Some("0 个任务运行中"));
            view.update(cx, |ws, cx| {
                ws.sessions.connecting_profiles.insert("other".into());
                ws.sessions.tabs[0]["source"] = json!("mcp");
                ws.store.profiles[0]["jumpProfileIds"] = json!(["jump"]);
                ws.store.profiles.push(
                    json!({"id":"jump","type":"ssh","name":"Edge","host":"edge.test","port":22}),
                );
                cx.notify();
            });
        });
        for (width, scale) in [(1280., 1.), (760., 2.)] {
            cx.simulate_resize(size(px(width), px(820.)));
            cx.simulate_scale_factor_change(scale);
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert_eq!(w.find("session-transfers").label(), Some("更新中..."));
                assert_eq!(w.find("transfer-session-source").label(), Some("来源: MCP"));
                assert_eq!(
                    w.find("transfer-session-jump").label(),
                    Some("经跳板机: Edge → 开发主机")
                );
                assert_eq!(
                    w.find("hide-session").label(),
                    Some("隐藏到后台会话: terminal-demo")
                );
                let strip = w.find("transfer-strip").bounds();
                let summary = w.find("session-transfers").bounds();
                assert_eq!(strip.size.height, px(24.));
                assert_eq!(
                    w.find("transfer-queue").bounds().left() - strip.left(),
                    px(12.)
                );
                assert_eq!(strip.right() - summary.right(), px(12.));
                assert!(w.find("transfer-session-jump").bounds().right() <= summary.left());
                assert_eq!(w.find("transfer-session-id").bounds().size.height, px(18.));
            });
        }
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn svn_session_keeps_full_width_strip_and_no_hide_action(cx: &mut TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(1280.), px(820.)));
        cx.update(|w, cx| {
            crate::visual::connected_workspace(&view, w, cx);
            view.update(cx, |ws, cx| {
                ws.sessions.tabs[0]["sessionType"] = json!("svn");
                ws.store.profiles[0]["type"] = json!("svn");
                ws.sessions.tabs[0]["status"] = json!("closed");
                ws.sessions.tabs[0]["source"] = json!("cli");
                cx.notify();
            });
            w.render_frame(cx);
            let strip = w.find("transfer-strip").bounds();
            assert_eq!(strip.size, size(px(1280.), px(24.)));
            assert!(w.find("svn-reconnect").bounds().bottom() < strip.top());
            assert_eq!(w.find("transfer-session-source").label(), Some("来源: CLI"));
            assert!(w.try_find("hide-session").is_none());
            w.click("session-transfers", cx);
            assert!(w.try_find("transfer-center").is_some());
            assert_eq!(
                view.read(cx).sessions.active.as_deref(),
                Some("terminal-demo")
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
