pub(super) mod rs485;

use super::fields::{Form, field, group};
use super::options::toggle_group;
use crate::tr;
use crate::ui::unit;
use gpui_kit::{Div, FontWeight, TestSupportExt, div, prelude::*};

const KEY_LABEL_WIDTH: f32 = 132.;
const KEY_GAP: f32 = 6.;

// Legacy SSH profiles can store ASCII. Only an explicit Ctrl-H changes the wire byte.
pub(super) fn ssh_backspace(value: Option<&str>) -> &'static str {
    if value == Some("Ctrl-H") {
        "Ctrl-H"
    } else {
        "DEL"
    }
}

// Only the controls inside .terminal-key-box use the wider grid column.
pub(super) fn select_field(key: &str, label: &'static str) -> Div {
    if label.is_empty() {
        return field(label);
    }
    let title = match key {
        "backspaceKey" | "deleteKey" => label.to_owned(),
        "terminalType" | "newlineMode" => format!("{label}:"),
        _ => return field(label),
    };
    div()
        .flex()
        .min_w_0()
        .items_center()
        .gap(unit(KEY_GAP))
        .child(
            div()
                .flex_none()
                .w(unit(KEY_LABEL_WIDTH))
                .font_weight(FontWeight::NORMAL)
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(15.6))
                .pt(unit(1.))
                .child(title),
        )
}

impl Form<'_, '_> {
    pub(super) fn terminal(&mut self, kind: &str) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let ssh = kind == "ssh";
        let mut encodings = vec![("UTF-8", "UTF-8"), ("GBK", "GBK")];
        if ssh {
            encodings.push(("GB18030", "GB18030"));
        }
        let body = group(p, tr(zh, "终端", "Terminal")).child(self.select(
            "encoding",
            tr(zh, "字符编码", "Character Encoding"),
            &encodings,
        ));
        if kind == "serial" {
            return self.serial_terminal(body);
        }

        let (backspace, delete) = if ssh {
            (
                [("DEL", "DEL (0x7F)"), ("Ctrl-H", "Ctrl+H (0x08)")],
                [
                    ("VT220", "VT220 (ESC [ 3 ~)"),
                    ("ASCII", "ASCII DEL (0x7F)"),
                ],
            )
        } else {
            (
                [("ASCII", "ASCII - Backspace"), ("DEL", "DEL - Backspace")],
                [("VT220", "VT220 - Delete"), ("ASCII", "ASCII - Delete")],
            )
        };
        let keys = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_w_0()
            .border_1()
            .border_color(if p.dark {
                p.text.opacity(0.1)
            } else {
                p.border
            })
            .bg(if p.dark { p.panel } else { p.hover })
            .gap(unit(10.))
            .p(unit(10.))
            .child(
                div()
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(15.))
                    .child(tr(
                        zh,
                        "按键序列(解决退格/删除键失效,乱码问题):",
                        "Key sequence:",
                    )),
            )
            .child(self.select(
                "backspaceKey",
                tr(zh, "Backspace退格键", "Backspace"),
                &backspace,
            ))
            .child(self.select("deleteKey", tr(zh, "Delete删除键", "Delete"), &delete));
        let keys = if ssh {
            self.ssh_keys(keys)
        } else {
            self.telnet_keys(keys)
        };
        body.child(keys.id("editor-terminal-keys").test_support())
    }

    fn terminal_hint(&self, label: &'static str) -> Div {
        self.hint(label).line_height(crate::ui::text(19.2))
    }

    fn ssh_keys(&mut self, keys: Div) -> Div {
        let zh = self.zh;
        keys.child(self.select(
            "terminalType",
            tr(zh, "SSH 终端类型", "SSH terminal type"),
            &[
                ("auto", tr(zh, "按设备模式选择", "Use device mode default")),
                ("xterm-256color", "xterm-256color"),
                ("xterm", "xterm"),
                ("vt100", "vt100"),
                ("vt220", "vt220"),
                ("ansi", "ansi"),
                ("linux", "linux"),
            ],
        ))
        .child(
            self.terminal_hint(tr(
                zh,
                "请求 SSH PTY 时发送给远端的 terminal type；网络设备默认使用 vt100。",
                "Sent to the remote side when requesting the SSH PTY; network devices default to vt100.",
            ))
            .mt(unit(2.))
            .ml(unit(KEY_LABEL_WIDTH + KEY_GAP))
            .id("editor-terminal-type-hint")
            .test_support(),
        )
        .child(self.check(
            "sshInputCompatibility",
            tr(zh, "逐字符发送", "Send characters separately"),
            false,
        ))
        .child(
            self.terminal_hint(tr(
                zh,
                "中文输入或短文本粘贴丢字时尝试开启。重连后生效。",
                "Try this if IME input or short pastes lose characters. Takes effect after reconnecting.",
            ))
            .ml(unit(22.)),
        )
    }

    fn newline(&mut self, serial: bool) -> Div {
        let zh = self.zh;
        let none = if serial {
            tr(zh, "不转换", "No conversion")
        } else {
            tr(zh, "原样发送", "Send as entered")
        };
        let label = tr(zh, "发送换行", "Send newline");
        let select = self.select(
            "newlineMode",
            if serial { "" } else { label },
            &[
                ("none", none),
                ("lf", tr(zh, r"LF（\n）", r"LF (\n)")),
                ("cr", tr(zh, r"CR（\r）", r"CR (\r)")),
                ("crlf", tr(zh, r"CRLF（\r\n）", r"CRLF (\r\n)")),
            ],
        );
        if serial {
            field(label).child(select)
        } else {
            select
        }
    }

    fn telnet_keys(&mut self, keys: Div) -> Div {
        let zh = self.zh;
        keys.child(self.select(
            "terminalType",
            tr(zh, "终端类型", "Terminal type"),
            &[
                ("xterm-256color", "xterm-256color"),
                ("vt100", "vt100"),
                ("vt220", "vt220"),
                ("ansi", "ansi"),
            ],
        ))
        .child(self.newline(false))
        .child(self.check("crNul", tr(zh, "CR 后追加 NUL", "Append NUL after CR"), true))
        .child(self.terminal_hint(tr(
            zh,
            "NVT 文本模式下将 CR 编码为 CR NUL，适用于要求严格 Telnet 换行的旧设备。",
            "In NVT text mode, encode CR as CR NUL for older devices that require strict Telnet newline handling.",
        )).ml(unit(22.)))
        .child(self.multiline("loginScript", tr(zh, "连接后发送脚本", "Post-connect script"), ""))
        .child(self.terminal_hint(tr(
            zh,
            "每行作为一条命令发送，最多 64 行。不要在这里保存密码；脚本会随连接配置一起处理。",
            "Each line is sent as one command, up to 64 lines. Do not store passwords here; the script is handled with the connection profile.",
        )))
        .child(self.terminal_hint(tr(
            zh,
            "Telnet 不加密传输，用户名、命令和输出都可能被网络中的其他人看到。能用 SSH 时请优先 SSH。",
            "Telnet is unencrypted: usernames, commands, and output may be visible to others on the network. Prefer SSH whenever possible.",
        )))
        .child(self.terminal_hint(tr(
            zh,
            "如需加密传输，请先通过 SSH 隧道或代理把远端端口转发到本机，再将 Telnet 连接到本地端口。Telnet 本身不会提供加密。",
            "For encryption, first forward the remote port to a local port through an SSH tunnel or proxy, then connect Telnet to that local port. Telnet itself does not encrypt traffic.",
        )))
    }

    fn serial_terminal(&mut self, body: Div) -> Div {
        let zh = self.zh;
        let modes = [
            ("text", tr(zh, "Text（文本）", "Text")),
            ("hex", tr(zh, "Hex（十六进制）", "Hex")),
        ];
        let half_legend = crate::ui::text(if zh && cfg!(target_os = "macos") {
            10.
        } else {
            8.
        })
        .to_pixels(self.window.rem_size());
        let mut body = body.mt_0().pt(unit(10.) + half_legend).child(self.newline(true))
            .child(self.select("inputMode", tr(zh, "输入模式", "Input mode"), &modes))
            .child(self.advanced_row("lineMode", tr(zh, "行模式", "Line mode"), false, tr(
                zh, "缓存键盘输入，按 Enter 后整行发送；适合命令行设备。",
                "Buffer keyboard input and send the whole line on Enter; useful for command-line devices.",
            )))
            .child(self.select("outputMode", tr(zh, "输出模式", "Output mode"), &modes))
            .child(self.advanced_row("localEcho", tr(zh, "本地回显", "Local echo"), false, tr(
                zh, "立即显示已发送内容；如果设备也会回显，可能会看到重复内容。",
                "Show transmitted bytes immediately; device echo can make the content appear twice.",
            )))
            .child(
                div().flex().flex_col().flex_none()
                    .child(self.reliability_label(tr(zh, "刷新线路状态", "Refresh line status").to_uppercase().into()).pb_0().min_h(unit(14.)).pl(unit(2.)).text_color(self.palette.faint))
                    .child(toggle_group(self.palette).mx_0().mb(unit(12.)).items_start()
                        .child(self.checkbox("dtrOnOpen", tr(zh, "打开时 DTR", "DTR on open"), true, true))
                        .child(self.checkbox("rtsOnOpen", tr(zh, "打开时 RTS", "RTS on open"), false, true))
                        .child(self.checkbox("dtrOnClose", tr(zh, "关闭时 DTR", "DTR on close"), false, true))
                        .child(self.checkbox("rtsOnClose", tr(zh, "关闭时 RTS", "RTS on close"), false, true)))
                    .child(self.terminal_hint(tr(
                        zh, "DTR/RTS 用于复位、供电或硬件握手；Unix 会尽量读回实际输出线，Windows 显示最近请求状态；设备不支持时可关闭。",
                        "DTR/RTS can reset, power, or handshake a device; Unix reads back output lines when supported, while Windows shows the last requested state; disable them when unsupported.",
                    )).ml(unit(22.))),
            );
        for (field, label, hint) in [
            (
                "serialCharDelayMs",
                tr(zh, "逐字符延迟（毫秒）", "Per-character delay (ms)"),
                "0",
            ),
            (
                "serialLineDelayMs",
                tr(zh, "逐行延迟（毫秒）", "Per-line delay (ms)"),
                "0",
            ),
            (
                "serialReceiveIdleTimeoutMs",
                tr(
                    zh,
                    "Raw 接收空闲超时（毫秒）",
                    "Raw receive idle timeout (ms)",
                ),
                "5000",
            ),
            (
                "serialWriteTimeoutMs",
                tr(
                    zh,
                    "写入/CTS 等待超时（毫秒）",
                    "Write/CTS wait timeout (ms)",
                ),
                "30000",
            ),
            (
                "serialTransferMaxFileBytes",
                tr(
                    zh,
                    "单文件接收上限（字节）",
                    "Max received file size (bytes)",
                ),
                "4294967296",
            ),
            (
                "serialTransferMaxBatchBytes",
                tr(
                    zh,
                    "批量接收总上限（字节）",
                    "Max received batch size (bytes)",
                ),
                "17179869184",
            ),
            (
                "serialTransferMaxFiles",
                tr(zh, "批量接收文件数上限", "Max files per received batch"),
                "128",
            ),
        ] {
            body = body.child(self.input(field, label, hint));
            let description = match field {
                "serialLineDelayMs" => tr(
                    zh,
                    "慢速设备可设置发送节流；0 表示不延迟。",
                    "Use pacing for slow devices; 0 means no delay.",
                ),
                "serialWriteTimeoutMs" => tr(
                    zh,
                    "低波特率或硬件流控设备可适当增大；范围 250–600000 毫秒。",
                    "Increase these for low baud rates or hardware-flow-control devices; range 250–600000 ms.",
                ),
                "serialTransferMaxFiles" => tr(
                    zh,
                    "接收先写入临时文件，完成并校验后才会提交；达到任一上限会中止传输。",
                    "Received data is staged and committed only after completion; hitting any limit aborts the transfer.",
                ),
                _ => continue,
            };
            body = body.child(
                self.terminal_hint(description)
                    .ml(unit(82.))
                    .mt(unit(6.))
                    .mb(unit(12.)),
            );
        }
        // Include the half-legend in the scroll extent, including the final border.
        div()
            .pt(half_legend)
            .child(body.child(self.reconnect_choices()))
    }
}

#[cfg(test)]
mod tests {
    use gpui_kit::{px, size, test::TestWindowExt};

    #[test]
    fn ssh_backspace_matches_session_input() {
        for value in [None, Some("ASCII"), Some("DEL")] {
            assert_eq!(super::ssh_backspace(value), "DEL");
        }
        assert_eq!(super::ssh_backspace(Some("Ctrl-H")), "Ctrl-H");
    }

    #[gpui_kit::test]
    fn serial_retry_limit_stays_in_place_for_all_modes(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::{ScrollDelta, point};
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(860.), px(680.)));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.edit_profile(None, false, w, cx);
                let e = ws.editor.as_mut().unwrap();
                e.change("protocol", "serial".into());
                e.form["reconnectMaxAttempts"] = 5.into();
            });
            w.render_frame(cx);
            w.click("editor-section-terminal", cx);
            w.scroll(
                "editor-select-encoding",
                ScrollDelta::Pixels(point(px(0.), px(-2500.))),
                cx,
            );
            w.render_frame(cx);
            let field = "editor-input-reconnectMaxAttempts";
            let bounds = w.find(field).bounds();
            assert!(
                bounds.size.width > px(280.)
                    && bounds.bottom() < w.find("editor-cancel").bounds().top()
            );
            for mode in ["enter", "auto", "none"] {
                w.click(format!("editor-reconnect-{mode}"), cx);
                let form = &view.read(cx).editor.as_ref().unwrap().form;
                assert_eq!(form["reconnectMode"], mode);
                assert_eq!(form["reconnectMaxAttempts"], 5);
                assert_eq!(w.find(field).bounds(), bounds);
            }
        });
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[gpui_kit::test]
    fn terminal_key_group_aligns_and_edits_ssh_input(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, dir) = crate::visual::open_workspace(cx);
        cx.simulate_resize(size(px(860.), px(680.)));
        cx.update(|window, cx| {
            view.update(cx, |w, cx| w.edit_profile(None, false, window, cx));
            window.render_frame(cx);
            window.click("editor-section-terminal", cx);
            let keys = window.find("editor-terminal-keys").bounds();
            let hint = window.find("editor-terminal-type-hint").bounds();
            assert!((keys.left() - px(229.)).abs() <= px(1.));
            assert!((keys.size.width - px(592.)).abs() <= px(1.));
            assert_eq!(hint.left() - keys.left(), px(149.));
            assert_eq!(keys.right() - hint.right(), px(11.));
            window.click("sshInputCompatibility", cx);
            assert_eq!(
                view.read(cx).editor.as_ref().unwrap().form["sshInputCompatibility"],
                true
            );
            window.click("editor-cancel", cx);
        });
        std::fs::remove_dir_all(dir).unwrap();
    }
}
