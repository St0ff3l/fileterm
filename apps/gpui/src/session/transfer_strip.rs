use crate::{
    Workspace, tr,
    ui::{icon, text, unit},
};
use gpui_kit::{
    component::button::{Button, ButtonCustomVariant, ButtonVariants},
    prelude::*,
    *,
};
use serde_json::Value;

// Resolve only the saved names for the status strip. No network access.
fn jump_names(profiles: &[Value], target_id: &str) -> Option<String> {
    let profile = |id: &str| {
        profiles
            .iter()
            .find(|p| p["id"] == id && p["type"] == "ssh")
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
            hops.push(profile(id.as_str()?)?);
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
    let mut names = vec![];
    for (i, hop) in hops.iter().enumerate() {
        if hop["id"] == target_id
            || hops[..i].iter().any(|h| h["id"] == hop["id"])
            || (i > 0 && proxy(hop))
            || !hop["sshNetworkInterface"].is_null()
        {
            return None;
        }
        names.push(hop["name"].as_str()?);
    }
    names.push(target["name"].as_str()?);
    Some(names.join(" → "))
}

impl Workspace {
    pub(crate) fn transfer_strip(
        &self,
        session: Option<&str>,
        w: &Window,
        cx: &Context<Self>,
    ) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let pending = self.transfer_count();
        let desktop = session.is_some() && self.sessions.is_desktop();
        let tab = session.and_then(|id| self.sessions.tabs.iter().find(|t| t["id"] == id));
        let source = tab
            .and_then(|t| t["source"].as_str())
            .filter(|s| matches!(*s, "cli" | "mcp"));
        let route = tab.and_then(|t| jump_names(&self.store.profiles, t["profileId"].as_str()?));
        let width = crate::ui::design(w.viewport_size().width);
        let mono = crate::ui::mono(cx);
        let status = tab.and_then(|t| t["status"].as_str()).unwrap_or("idle");
        div()
            .flex()
            .items_center()
            .gap(unit(10.))
            .w_full()
            .flex_none()
            .h(unit(24.))
            .bg(p.bg)
            .border_t_1()
            .border_color(p.border_default)
            .pl(unit(if session.is_none() || desktop {
                12.
            } else if self.server_mode() {
                self.host_width() + 20.
            } else {
                self.session_sidebar_width() + 20.
            }))
            .pr(unit(if desktop || session.is_none() {
                12.
            } else {
                20.
            }))
            .text_size(crate::ui::text(11.))
            .child(
                div()
                    .id("transfer-queue")
                    .font_weight(FontWeight::SEMIBOLD)
                    .when(
                        session.is_none()
                            && self.page == crate::Page::Transfers
                            && !self.sessions.transfer_queue,
                        |d| {
                            d.role(Role::Button)
                                .aria_label(tr(zh, "传输任务", "Transfers"))
                                .tab_index(0)
                                .cursor_pointer()
                                .hover(|s| s.text_color(p.highlight))
                                .focus_visible(|s| s.text_color(p.highlight))
                                .on_click(cx.listener(|ws, _, _, cx| {
                                    ws.sessions.transfer_queue = true;
                                    cx.notify();
                                }))
                        },
                    )
                    .child(tr(zh, "传输任务", "Transfers"))
                    .test_support(),
            )
            .when_some(session, |d, id| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .gap(unit(6.))
                        .min_w_0()
                        .overflow_hidden()
                        .rounded_full()
                        .border_1()
                        .border_color(p.border)
                        .bg(p.panel)
                        .h(unit(18.))
                        .pl(unit(7.))
                        .pr(unit(8.))
                        .max_w(unit((width * 0.52).min(560.)))
                        .child(p.status_indicator(status, 1.))
                        .child(
                            div()
                                .text_color(p.muted)
                                .text_size(crate::ui::text(10.))
                                .child(tr(zh, "会话 ID", "Session ID")),
                        )
                        .child(
                            div()
                                .font(mono.clone())
                                .min_w_0()
                                .font_weight(FontWeight::MEDIUM)
                                .text_size(crate::ui::text(10.))
                                .truncate()
                                .child(id.to_owned()),
                        )
                        .when_some(source, |d, source| {
                            let color = if source == "mcp" {
                                p.success
                            } else {
                                p.highlight
                            };
                            let id = id.to_owned();
                            d.child(
                                div()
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
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(source.to_ascii_uppercase()),
                            )
                            .when(
                                tab.is_some_and(Self::can_hide_external_session),
                                |d| {
                                    d.child(
                                        p.icon_button("hide-session")
                                            .ghost()
                                            .size(unit(18.))
                                            .p_0()
                                            .map(crate::ui::button_tip(tr(
                                                zh,
                                                "隐藏到后台会话",
                                                "Hide in background sessions",
                                            )))
                                            .child(icon("app-eye-off", 11., p.muted))
                                            .on_click(cx.listener(move |ws, _, w, cx| {
                                                ws.hide_external_session(id.clone(), w, cx)
                                            })),
                                    )
                                },
                            )
                        }),
                )
            })
            .when_some(route, |d, names| {
                d.child(
                    div()
                        .flex()
                        .items_center()
                        .min_w_0()
                        .max_w(unit((width * 0.42).min(420.)))
                        .h(unit(15.))
                        .gap(unit(4.))
                        .text_color(p.highlight)
                        .text_size(text(9.))
                        .font_weight(FontWeight::SEMIBOLD)
                        .child(div().flex_none().opacity(0.86).child(tr(
                            zh,
                            "经跳板机",
                            "Via jump host",
                        )))
                        .child(div().min_w_0().truncate().child(names)),
                )
            })
            .child(div().flex_1())
            .child(
                Button::new("session-transfers")
                    .custom(
                        ButtonCustomVariant::new(cx)
                            .foreground(p.faint)
                            .hover(p.hover)
                            .hover_foreground(p.text),
                    )
                    .h(unit(22.))
                    .px(unit(8.))
                    .child(div().text_size(crate::ui::text(12.)).child(
                        if pending == 0 && self.sessions.pending_opens > 0 {
                            tr(zh, "更新中...", "Updating...").to_owned()
                        } else if zh {
                            format!("{pending} 个任务运行中")
                        } else {
                            format!("{pending} tasks running")
                        },
                    ))
                    .on_click(cx.listener(|ws, _, _, cx| {
                        ws.toggle_transfer_center(cx);
                    })),
            )
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;
    #[test]
    fn ordered_and_legacy_routes_reject_cycles_and_proxy_conflicts() {
        let mut profiles = [
            json!({"type":"ssh","id":"1","name":"one"}),
            json!({"type":"ssh","id":"2","name":"two","jumpProfileId":"1"}),
            json!({"type":"ssh","id":"3","name":"three","jumpProfileId":"2"}),
        ];
        assert_eq!(
            super::jump_names(&profiles, "3").as_deref(),
            Some("one → two → three")
        );
        profiles[2]["jumpProfileIds"] = json!(["2", "1"]);
        assert_eq!(
            super::jump_names(&profiles, "3").as_deref(),
            Some("two → one → three")
        );
        profiles[0]["sshNetworkInterface"] = json!({"name":"demo"});
        assert!(super::jump_names(&profiles, "3").is_none());
        profiles[0]["sshNetworkInterface"] = json!(null);
        profiles[0]["proxyProfileId"] = json!("proxy");
        assert!(super::jump_names(&profiles, "3").is_none());
        profiles[2]["jumpProfileIds"] = json!(["2", "2"]);
        assert!(super::jump_names(&profiles, "3").is_none());
    }
}
