use super::*;
use crate::ui::{text, unit};
use regex::Regex;
use std::sync::LazyLock;

fn detail(session: &Value, failed: bool, masked: bool, zh: bool) -> String {
    let summary = session["summary"].as_str().unwrap_or_default().trim();
    let endpoint = session["accessHost"].as_str().unwrap_or_default();
    let host = endpoint
        .rsplit_once(':')
        .filter(|(_, port)| port.parse::<u16>().is_ok())
        .map_or(endpoint, |(host, _)| host);
    let address = |value: &str| {
        !value.is_empty()
            && (summary == value || summary.rsplit_once('@').is_some_and(|(_, h)| h == value))
    };
    let lower = summary.to_ascii_lowercase();
    if summary.is_empty()
        || address(host)
        || address(endpoint)
        || matches!(
            lower.strip_prefix("remote desktop ").unwrap_or(&lower),
            "disconnected" | "连接已断开"
        )
    {
        return if failed {tr(zh,"请确认远端电脑已开机、已接入网络，并检查远程桌面服务、地址和端口。","Check that the remote computer is powered on and connected to the network, and verify the Remote Desktop service, address, and port.")}else{tr(zh,"远端已断开连接。点击右上角“重连”可再次尝试。","The remote host closed the connection. Select “Reconnect” in the toolbar to try again.")}.into();
    }
    static UNREACHABLE: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"host is down|ehostdown|network is unreachable|no route to host|host is unreachable|os error (?:64|10051|10065|65|101|113)\b|网络不可达|无法到达目标网络").unwrap()
    });
    static REFUSED: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"connection refused|actively refused|refused to connect|econnrefused|os error 10061\b|积极拒绝|拒绝连接").unwrap()
    });
    static TIMEOUT: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(r"timed out|timeout|etimedout|os error (?:10060|110)\b|超时").unwrap()
    });
    static ADDRESS: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r#"(?i)\bhost="([^"]+)"\s+port=(\d+)\b"#).unwrap());
    static PREFIX: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^(?:Telnet|Remote desktop) connect failed:\s*").unwrap());
    let address = ADDRESS
        .captures(summary)
        .map(|c| format!("{}:{}", &c[1], &c[2]));
    let endpoint = address.as_deref().unwrap_or(endpoint);
    let target = if masked || endpoint.is_empty() {
        tr(zh, "远端电脑", "the remote computer").to_string()
    } else if zh {
        format!("远端电脑 {endpoint}")
    } else {
        format!("remote computer {endpoint}")
    };
    let gap = if masked || endpoint.is_empty() {
        ""
    } else {
        " "
    };
    let hint = if UNREACHABLE.is_match(&lower) {
        if zh {
            format!(
                "无法连接{target}。电脑可能已关机或当前网络无法到达它。请确认电脑已开机并接入网络，再检查 VPN 和路由。"
            )
        } else {
            format!(
                "Could not reach {target}. It may be powered off or unavailable on the current network. Check that it is on and connected, then check the VPN and routing."
            )
        }
    } else if REFUSED.is_match(&lower) {
        if zh {
            format!("{target}{gap}拒绝了连接。请确认远程桌面服务已启用，并检查端口和防火墙。")
        } else {
            format!(
                "{} refused the connection. Check that its Remote Desktop service is enabled, and verify the port and firewall.",
                if masked || endpoint.is_empty() {
                    "The remote computer".into()
                } else {
                    format!("Remote computer {endpoint}")
                }
            )
        }
    } else if TIMEOUT.is_match(&lower) {
        if zh {
            format!(
                "连接{target}{gap}超时。请确认电脑已开机并接入网络，再检查 VPN、路由、防火墙和远程桌面端口。"
            )
        } else {
            format!(
                "Connection to {target} timed out. Check that it is powered on and connected, then verify the VPN, routing, firewall, and Remote Desktop port."
            )
        }
    } else if masked {
        return tr(
            zh,
            "已隐藏可能包含连接地址的错误详情。",
            "Error details hidden because they may contain connection addresses.",
        )
        .into();
    } else {
        return crate::editor::localize_connection_error(summary, zh);
    };
    if masked {
        return hint;
    }
    let raw = PREFIX.replace(summary, "");
    if zh {
        format!("{hint}系统信息：{raw}")
    } else {
        format!("{hint} System detail: {raw}")
    }
}

impl Workspace {
    pub(super) fn desktop_status(&self, session: &Value, tab: &Value) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let area = div()
            .flex_1()
            .flex()
            .items_center()
            .justify_center()
            .px(unit(16.))
            .text_color(p.faint);
        if session["connected"] == true || tab["status"] == "connecting" {
            let label = if session["connected"] == true {
                tr(zh, "正在等待远端画面…", "Waiting for the remote display…")
            } else {
                tr(zh, "正在连接远程桌面…", "Connecting to the remote desktop…")
            };
            return area.child(
                div()
                    .id("desktop-status")
                    .test_support()
                    .role(Role::Status)
                    .py(unit(10.))
                    .child(label),
            );
        }
        let failed = tab["status"] == "error";
        let title = if failed {
            tr(zh, "远程桌面连接失败", "Remote desktop connection failed")
        } else {
            tr(zh, "远程桌面已断开", "Remote desktop disconnected")
        };
        let message = detail(
            session,
            failed,
            self.store.preferences["maskConnectionAddresses"] == true,
            zh,
        );
        area.child(
            crate::ui::inline_notice(div())
                .id("desktop-disconnected")
                .role(Role::Alert)
                .test_support()
                .flex()
                .items_start()
                .w_full()
                .max_w(unit(620.))
                .px(unit(16.))
                .py(unit(14.))
                .gap(unit(10.))
                .border_color(p.danger.opacity(0.25))
                .bg(p.panel.blend(p.danger.opacity(0.08)))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(unit(20.))
                        .child(icon("material-error", 18., p.danger)),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .gap(unit(3.))
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .line_height(unit(20.))
                                .text_size(text(12.))
                                .text_color(p.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(text(11.))
                                .line_height(text(16.5))
                                .text_color(p.muted)
                                .child(message),
                        ),
                ),
        )
    }
}
#[cfg(test)]
mod tests {
    use super::detail;
    use serde_json::json;
    #[test]
    fn hints_use_reported_endpoint_and_keep_private_diagnostics_hidden() {
        let session = json!({"accessHost":"fallback:3389","summary":r#"REMOTE DESKTOP connect failed: host="office.example" port=3390 connection refused"#});
        let message = detail(&session, true, false, true);
        assert!(message.starts_with("远端电脑 office.example:3390 拒绝了连接。"));
        assert!(message.contains("系统信息：host="));
        let hidden = detail(&session, true, true, true);
        assert!(!hidden.contains("office") && !hidden.contains("fallback"));
        let cert = json!({"summary":"RDP certificate was not trusted"});
        assert!(detail(&cert, true, false, true).contains("证书"));
        assert!(detail(&cert, true, true, true).contains("已隐藏"));
    }
    #[test]
    fn disconnect_filters_address_and_localizes_masked_errors() {
        let mut session = json!({"accessHost":"demo.example:3389","summary":"user@demo.example"});
        assert!(detail(&session, false, false, true).contains("重连"));
        for (message, expected) in [
            ("OS error 10060", "超时"),
            ("Connection refused", "拒绝"),
            ("No route to host", "无法连接"),
            ("unknown", "已隐藏"),
        ] {
            session["summary"] = format!("{message} demo.example:3389").into();
            let hidden = detail(&session, true, true, true);
            assert!(hidden.contains(expected));
            assert!(!hidden.contains("demo.example"));
            assert!(detail(&session, true, false, false).contains("demo.example"));
        }
    }

    #[gpui_kit::test]
    fn offline_first_open_keeps_controls_without_reading_frames(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let id = "terminal-demo";
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                ws.store.profiles[0]["rdpMonitorLayout"] = "dual".into();
                ws.sessions.active = None;
                ws.sync_desktop(w, cx);
                ws.sessions.desktop_settings.clear();
                ws.sessions.active = Some(id.to_owned());
                ws.sessions.snapshot["sessions"][id]["connected"] = false.into();
                ws.sessions.tabs[0]["status"] = "error".into();
                ws.sync_desktop(w, cx);
                let d = ws.sessions.desktop.as_ref().unwrap();
                assert!(d.frames.is_none() && d.surface.is_none() && d.images.is_empty());
                assert!(ws.sessions.desktop_settings.contains_key(id));
                cx.notify();
            });
            w.render_frame(cx);
            w.find("desktop-disconnected");
            let viewport = view
                .read(cx)
                .sessions
                .desktop
                .as_ref()
                .unwrap()
                .resize
                .viewport
                .get();
            assert!(viewport.width > gpui_kit::px(0.) && viewport.height > gpui_kit::px(0.));
            w.click("desktop-monitor-2", cx);
            w.render_frame(cx);
            assert_eq!(w.find("desktop-monitor-2").selected(), Some(true));
            w.find("desktop-type-text");
            w.find("desktop-audio");
            for (trigger, panel) in [
                ("desktop-screenshot", "desktop-screenshot-panel"),
                ("desktop-clipboard", "desktop-clipboard-panel"),
            ] {
                w.click(trigger, cx);
                w.render_frame(cx);
                assert!(w.try_find(panel).is_none());
            }
            w.click("desktop-display", cx);
            w.render_frame(cx);
            w.find("desktop-resolution-panel");
            w.find("desktop-custom-apply");
            view.update(cx, |ws, cx| {
                ws.desktop_connection_task(
                    id,
                    async { Err(fileterm_lib::AppError::Command("test reconnect".into())) },
                    w,
                    cx,
                );
                assert!(ws.sessions.desktop_settings[id].connection_busy);
            });
        });
        crate::visual::run_until(&view, cx, std::time::Duration::from_secs(4), |_, cx| {
            !view.read(cx).sessions.desktop_settings[id].connection_busy
        });
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.snapshot["sessions"][id]["connected"] = true.into();
                ws.sync_desktop(w, cx);
                let d = ws.sessions.desktop.as_ref().unwrap();
                assert!(d.frames.is_some());
                assert_eq!(d.monitor.region((1600, 600)), (800, (800, 600)));
                ws.store.locked = true;
                ws.sync_desktop(w, cx);
                assert!(ws.sessions.desktop.is_none());
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
