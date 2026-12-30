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
    let target = if masked || endpoint.is_empty() {
        tr(zh, "远端电脑", "the remote computer")
    } else {
        endpoint
    };
    let hint = if UNREACHABLE.is_match(&lower) {
        if zh {
            format!("无法连接{target}。请确认电脑已开机并接入网络，再检查 VPN 和路由。")
        } else {
            format!(
                "Could not reach {target}. Check that it is on and connected, then check the VPN and routing."
            )
        }
    } else if REFUSED.is_match(&lower) {
        if zh {
            format!("{target} 拒绝了连接。请确认远程桌面服务已启用，并检查端口和防火墙。")
        } else {
            format!(
                "Connection refused by {target}. Check that its Remote Desktop service is enabled, and verify the port and firewall."
            )
        }
    } else if TIMEOUT.is_match(&lower) {
        if zh {
            format!(
                "连接{target}超时。请确认电脑已开机并接入网络，再检查 VPN、路由、防火墙和远程桌面端口。"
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
        return summary.into();
    };
    if masked {
        return hint;
    }
    let raw = summary
        .strip_prefix("Remote desktop connect failed:")
        .unwrap_or(summary)
        .trim();
    format!("{hint} {raw}")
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
            .text_color(p.muted);
        if session["connected"] == true {
            return area.child(tr(
                zh,
                "正在等待远端画面…",
                "Waiting for the remote display…",
            ));
        }
        if tab["status"] == "connecting" {
            return area.child(tr(
                zh,
                "正在连接远程桌面…",
                "Connecting to the remote desktop…",
            ));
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
            div()
                .id("desktop-disconnected")
                .test_support()
                .flex()
                .items_start()
                .w_full()
                .max_w(unit(620.))
                .px(unit(16.))
                .py(unit(14.))
                .gap(unit(10.))
                .border_1()
                .border_color(p.danger.opacity(0.25))
                .rounded(unit(10.))
                .bg(p.panel.blend(p.danger.opacity(0.08)))
                .child(
                    div()
                        .flex_none()
                        .flex()
                        .items_center()
                        .justify_center()
                        .size(unit(18.))
                        .rounded_full()
                        .bg(p.danger)
                        .text_color(p.panel)
                        .font_weight(FontWeight::BOLD)
                        .child("!"),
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
                                .text_size(text(13.))
                                .text_color(p.text)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_size(text(12.))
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
}
