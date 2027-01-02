use crate::editor::fields::{Form, row};
use crate::{
    editor::draft::{number, serial},
    tr,
    ui::{select::select, selection::SelectionControl, text, unit},
};
use gpui_kit::{Div, FontWeight, Role, TestSupportExt, div, prelude::*, px};
use serde_json::Value;

#[cfg(test)]
mod tests;

fn available(form: &Value, key: &str, value: &Value) -> bool {
    match (key, value.as_str()) {
        ("parity", Some("mark" | "space")) => serial::supports_extended_parity(form),
        ("rs485Mode", Some("half-duplex")) => serial::supports_rs485(form),
        _ => true,
    }
}

// Chinese RS-485 labels wrap across two or three lines in the 72px column.
// Match the platform's normal line box rather than the input's 1.2 line height.
pub(in crate::editor) fn serial_field(label: &'static str) -> Div {
    let cjk = cfg!(target_os = "macos") && !label.is_ascii();
    div().flex().min_w_0().items_center().gap(unit(6.)).child(
        div()
            .flex_none()
            .w(unit(72.))
            .text_size(text(13.))
            .font_weight(FontWeight::NORMAL)
            .line_height(text(if cjk { 18. } else { 15.6 }))
            .whitespace_normal()
            .child(format!("{label}:")),
    )
}

impl Form<'_, '_> {
    fn serial_select(
        &self,
        id: &'static str,
        key: &'static str,
        label: &'static str,
        options: &[(Value, &str)],
    ) -> Div {
        let form = &self.editor.form;
        let current = match key {
            "dataBits" => number(&form[key]).unwrap_or(8).into(),
            "stopBits" => number(&form[key]).unwrap_or(1).into(),
            _ => form[key].as_str().unwrap_or("none").into(),
        };
        let unavailable = options
            .iter()
            .filter(|(v, _)| !available(form, key, v))
            .map(|(v, _)| v.clone())
            .collect();
        let revision = self.editor.revision.clone();
        let control = select(
            id,
            current,
            options
                .iter()
                .map(|(v, s)| (v.clone(), (*s).to_owned()))
                .collect(),
            self.palette,
            self.cx,
            move |ws, value, _, cx| {
                if let Some(editor) = &mut ws.editor
                    && !ws.store.locked
                    && !editor.busy()
                    && editor.revision == revision
                    && editor.form["type"] == "serial"
                    && available(&editor.form, key, &value)
                {
                    editor.change(key, value);
                    cx.notify();
                }
            },
        )
        .aria_label(label)
        .unavailable(unavailable)
        .disabled(self.editor.busy());
        serial_field(label)
            .flex_1()
            .child(div().min_w_0().flex_1().child(control))
    }

    fn rts_on_send(&mut self) -> Div {
        let label = tr(self.zh, "发送时 RTS 有效", "RTS active while sending");
        let revision = self.editor.revision.clone();
        let changed = self
            .cx
            .listener(move |ws: &mut crate::Workspace, checked: &bool, _, cx| {
                if let Some(editor) = &mut ws.editor
                    && !ws.store.locked
                    && !editor.busy()
                    && editor.revision == revision
                    && editor.form["type"] == "serial"
                    && editor.form["rs485Mode"] == "half-duplex"
                {
                    editor.change("rs485RtsOnSend", (*checked).into());
                    cx.notify();
                }
            });
        let checkbox = SelectionControl::new("rs485RtsOnSend")
            .label(label)
            .checked(self.editor.form["rs485RtsOnSend"] != false)
            .disabled(self.editor.busy())
            .into_checkbox(self.window, self.cx, changed)
            .gap(unit(6.))
            .w_full()
            .items_center()
            .child(
                div()
                    .text_size(text(13.))
                    .line_height(text(18.2))
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            );
        div().flex().flex_1().min_w_0().child(checkbox)
    }

    fn serial_hint(&self, id: &'static str, label: &'static str) -> Div {
        // At 125% the 10px grid gap and the 6px paragraph margin each end
        // on half a pixel. Round them together, including the stacked hints.
        let scale = self.window.scale_factor();
        let margin = px(((f32::from(unit(16.)) * scale).round()
            - (f32::from(unit(10.)) * scale).floor())
            / scale);
        div()
            .flex_shrink_0()
            .min_w_0()
            .pl(unit(82.))
            .pt(margin)
            .pb(text(12.))
            .child(
                self.hint(label)
                    .id(id)
                    .role(Role::Status)
                    .test_support()
                    .aria_label(label)
                    .min_w_0()
                    .whitespace_normal()
                    .line_height(text(19.2)),
            )
    }

    pub(in crate::editor) fn rs485(&mut self) -> Div {
        let zh = self.zh;
        let none = tr(zh, "无", "None");
        let form = &self.editor.form;
        let half = form["rs485Mode"] == "half-duplex";
        let software = form["flowControl"] == "software";
        let parity_error = serial::parity_error(form, zh);
        let rs485_error = serial::rs485_error(form, zh);
        let scale = self.window.scale_factor();
        let remainder = px((2. * (f32::from(unit(10.)) * scale).fract()).round() / scale);
        let mut grid = div()
            .flex()
            .flex_col()
            .min_w_0()
            .flex_shrink_0()
            .px(unit(2.))
            .gap(unit(10.))
            .child(
                row()
                    .child(
                        self.input("baudRate", tr(zh, "波特率", "Baud rate"), "")
                            .flex_1(),
                    )
                    .child(self.serial_select(
                        "editor-select-dataBits",
                        "dataBits",
                        tr(zh, "数据位", "Data bits"),
                        &[
                            (5.into(), "5"),
                            (6.into(), "6"),
                            (7.into(), "7"),
                            (8.into(), "8"),
                        ],
                    )),
            )
            .child(
                row()
                    .child(self.serial_select(
                        "editor-select-stopBits",
                        "stopBits",
                        tr(zh, "停止位", "Stop bits"),
                        &[(1.into(), "1"), (2.into(), "2")],
                    ))
                    .child(self.serial_select(
                        "editor-select-parity",
                        "parity",
                        tr(zh, "校验位", "Parity"),
                        &[
                            ("none".into(), none),
                            ("odd".into(), tr(zh, "奇校验", "Odd")),
                            ("even".into(), tr(zh, "偶校验", "Even")),
                            ("mark".into(), tr(zh, "标记校验", "Mark")),
                            ("space".into(), tr(zh, "空格校验", "Space")),
                        ],
                    )),
            )
            .child(
                row()
                    .mt(remainder)
                    .child(self.serial_select(
                        "editor-select-flowControl",
                        "flowControl",
                        tr(zh, "流控", "Flow control"),
                        &[
                            ("none".into(), none),
                            ("hardware".into(), tr(zh, "硬件流控", "Hardware")),
                            ("software".into(), tr(zh, "软件流控", "Software")),
                        ],
                    ))
                    .child(self.serial_select(
                        "editor-select-rs485Mode",
                        "rs485Mode",
                        tr(zh, "RS-485 模式", "RS-485 mode"),
                        &[
                            ("none".into(), tr(zh, "关闭", "Off")),
                            (
                                "half-duplex".into(),
                                tr(zh, "半双工（RTS）", "Half duplex (RTS)"),
                            ),
                        ],
                    )),
            );
        if software {
            let hint = tr(
                zh,
                "软件流控不能用于串口文件传输的二进制字节，请改用无流控或硬件流控。",
                "Software flow control cannot safely carry binary serial file transfers; use no flow control or hardware flow control.",
            );
            grid = grid.child(self.serial_hint("serial-software-hint", hint));
        }
        if half {
            // Tauri's <p class="ssh-field-hint full"> is not a label.full.
            // It occupies one grid cell to the left of the after-send delay.
            let hint = tr(
                zh,
                "仅在服务器请求 Telnet TERMINAL-TYPE 时发送；不代表本地终端外观。",
                "Sent only when the server requests Telnet TERMINAL-TYPE; it does not change the local terminal appearance.",
            );
            grid = grid
                .child(
                    row()
                        .mt(remainder)
                        .when(zh && cfg!(target_os = "macos"), |r| r.min_h(text(3. * 18.)))
                        .child(self.rts_on_send())
                        .child(
                            self.input(
                                "rs485DelayRtsBeforeSendMs",
                                tr(zh, "发送前 RTS 延迟（毫秒）", "RTS delay before send (ms)"),
                                "",
                            )
                            .flex_1(),
                        ),
                )
                .child(
                    row()
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(self.serial_hint("serial-terminal-hint", hint)),
                        )
                        .child(
                            self.input(
                                "rs485DelayRtsAfterSendMs",
                                tr(zh, "发送后 RTS 延迟（毫秒）", "RTS delay after send (ms)"),
                                "",
                            )
                            .flex_1(),
                        ),
                );
        }
        let parity = tr(
            zh,
            "标记/空格校验：Windows 通常由系统原生支持，Linux 需要驱动支持 CMSPAR，macOS 使用 7 数据位的软件模拟。",
            "Mark/space parity: usually native on Windows, requires CMSPAR driver support on Linux, and uses 7-bit software emulation on macOS.",
        );
        let control = if cfg!(target_os = "macos") && half {
            tr(
                zh,
                "macOS 使用软件 RTS 控制外部 RS-485 收发器；请确认适配器的 DE/RE 接到 RTS，并按需设置发送前/后延迟。",
                "macOS uses software RTS to control an external RS-485 transceiver; connect DE/RE to RTS and tune the before/after delays if needed.",
            )
        } else {
            tr(
                zh,
                "Linux 使用串口驱动控制 RS-485 的 DE/RE；macOS 使用 RTS 软件控制外部收发器，Windows 暂不启用内置控制。",
                "Linux uses the serial driver for RS-485 DE/RE control; macOS uses software RTS control, while Windows has no built-in control.",
            )
        };
        grid.child(self.serial_hint("serial-parity-hint", parity))
            .when_some(parity_error, |d, message| {
                d.child(self.serial_hint("serial-parity-error", message))
            })
            .child(self.serial_hint("serial-rs485-hint", control))
            .when_some(rs485_error, |d, message| {
                d.child(self.serial_hint("serial-rs485-error", message))
            })
    }
}
