use crate::ui::unit;
use gpui_kit::{
    Div, FontWeight, Role,
    component::{
        Disableable,
        button::{Button, ButtonCustomVariant, ButtonVariants},
    },
    div,
    prelude::*,
};

use super::{
    fields::{Form, group},
    options::toggle_group,
};
use crate::tr;

fn stack(gap: f32) -> Div {
    div()
        .flex()
        .flex_col()
        .min_w_0()
        .flex_shrink_0()
        .gap(unit(gap))
}

impl Form<'_, '_> {
    fn preference_hint(&self, text: &'static str) -> Div {
        self.hint(text).line_height(crate::ui::text(19.2)).min_w_0()
    }

    pub(super) fn files(&mut self) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let pane = group(p, tr(zh, "文件区域默认显示", "Default file panel view"))
            .pb(unit(33.))
            .gap(unit(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(unit(22.))
                    .text_size(crate::ui::text(13.))
                    .line_height(crate::ui::text(15.6))
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(p.muted)
                    .child(tr(zh, "文件区域左侧显示", "File panel left side")),
            )
            .child(self.select(
                "filePaneMode",
                "",
                &[
                    ("local", tr(zh, "本地文件", "Local files")),
                    ("remote-tree", tr(zh, "远程目录树", "Remote directory tree")),
                ],
            ))
            .child(self.preference_hint(tr(
                zh,
                "为此连接设置文件区域左侧默认显示本地文件还是远程目录树；也可在文件工具栏切换。",
                "Choose whether this connection opens with local files or the remote directory tree on the left. You can also switch modes from the file toolbar.",
            )).mt(unit(2.)));
        let encoding = group(p, tr(zh, "字符编码", "Character Encoding"))
            .gap(unit(8.))
            .child(self.select("encoding", "", &[("UTF-8", "UTF-8"), ("GBK", "GBK")]))
            .when(matches!(self.editor.form["type"].as_str(), Some("ssh" | "sftp")), |d| {
                d.pb(unit(33.)).child(self.preference_hint(tr(
                    zh,
                    "SFTP 优先使用 UTF-8，无法无损解码时自动回退 GBK；手动选择 GBK 时固定使用。自动识别仅影响当前会话，不改写此设置。",
                    "SFTP prefers UTF-8 and falls back to GBK when names cannot be decoded losslessly. Selecting GBK uses it exclusively. Detection only affects the current session and does not change this setting.",
                )))
            });
        stack(10.).child(pane).child(encoding)
    }

    pub(super) fn reliability_label(&self, title: gpui_kit::SharedString) -> Div {
        // Keep the 14px label and its 6px gap in one box at fractional DPI.
        div()
            .min_h(unit(20.))
            .pb(unit(6.))
            .font_weight(FontWeight::MEDIUM)
            .text_size(crate::ui::text(12.))
            .line_height(crate::ui::text(14.))
            .text_color(self.palette.muted)
            .child(title)
    }

    fn preference_group(&self, title: &'static str) -> Div {
        stack(0.).child(
            self.reliability_label(title.to_uppercase().into())
                .text_color(self.palette.faint),
        )
    }

    pub(super) fn reconnect_choices(&mut self) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let current = self.editor.form["reconnectMode"].as_str().unwrap_or("none");
        let serial = self.editor.form["type"] == "serial";
        let mut choices = toggle_group(p).mb(unit(12.)).when(serial, |d| d.mx_0());
        for (mode, label, hint) in [
            (
                "none",
                tr(zh, "不自动重连", "No auto-reconnect"),
                tr(
                    zh,
                    "断线后不做任何操作，需手动点击重连按钮。",
                    "Does nothing on disconnect. Use the reconnect button to reconnect manually.",
                ),
            ),
            (
                "enter",
                tr(zh, "回车重连", "Press Enter to reconnect"),
                tr(
                    zh,
                    "断线后在终端按回车手动触发重新连接。",
                    "After a disconnect, press Enter in the terminal to manually trigger a reconnect.",
                ),
            ),
            (
                "auto",
                tr(zh, "断线后自动重连", "Auto-reconnect on disconnect"),
                tr(
                    zh,
                    "会话意外断线时后台自动重新连接，适合需要长期保持的后台会话。主动关闭标签不会触发重连。",
                    "Automatically reconnects in the background when the session drops unexpectedly. Closing the tab intentionally will not trigger a reconnect.",
                ),
            ),
        ] {
            let selected = current == mode;
            let button = Button::new(format!("editor-reconnect-{mode}"))
                .custom(ButtonCustomVariant::new(self.cx).foreground(p.text))
                .role(Role::RadioButton)
                .accessibility_label(label)
                .toggled(selected)
                .disabled(self.editor.testing)
                .h(unit(18.2))
                .p_0()
                .gap(unit(8.))
                .child(self.selection_mark(selected))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_size(crate::ui::text(13.))
                        .line_height(crate::ui::text(18.2))
                        .child(label),
                )
                .on_click(self.cx.listener(move |view, _, _, cx| {
                    if !selected && let Some(editor) = &mut view.editor {
                        editor.change("reconnectMode", mode.into());
                        cx.notify();
                    }
                }));
            // Keep the two line boxes together when fractional DPI rounds their children.
            let mut choice = stack(4.)
                .min_h(unit(10. + 18.2 + 4. + 19.2 + 10.))
                .py(unit(10.))
                .px(unit(12.))
                .when(mode != "auto", |d| {
                    d.min_h(unit(62.4))
                        .border_b_1()
                        .border_color(p.border_default)
                })
                .child(div().flex().child(button))
                .child(self.preference_hint(hint).ml(unit(22.)));
            if !serial && selected && mode == "auto" {
                choice = choice.child(self.reconnect_limit());
            }
            choices = choices.child(choice);
        }
        let group = self
            .preference_group(tr(zh, "断线行为", "Disconnect behavior"))
            .child(choices);
        if !serial {
            return group;
        }
        // Serial keeps its retry limit outside the radio group, including in manual modes.
        group
            .mt(unit(10.))
            .child(
                self.input(
                    "reconnectMaxAttempts",
                    tr(
                        zh,
                        "最大自动重连次数（0 不限）",
                        "Max auto-reconnect attempts (0 unlimited)",
                    ),
                    "0",
                )
                .mt(unit(6.)),
            )
            .child(
                self.preference_hint(tr(
                    zh,
                    "自动重连使用 2、4、8…秒退避，最多等待 30 秒。",
                    "Automatic reconnect backs off at 2, 4, 8… seconds and caps at 30 seconds.",
                ))
                .ml(unit(22.))
                .mt(unit(6.)),
            )
    }

    fn reconnect_limit(&mut self) -> Div {
        let zh = self.zh;
        let p = self.palette;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(unit(12.))
            .gap_y(unit(8.))
            .ml(unit(22.))
            .mt(unit(8.))
            .text_size(crate::ui::text(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(8.))
                    .child(div().text_color(p.muted).child(tr(
                        zh,
                        "最大重连次数:",
                        "Maximum reconnect attempts:",
                    )))
                    .child(
                        div()
                            .w(unit(90.))
                            .child(self.input("reconnectMaxAttempts", "", "0")),
                    ),
            )
            .child(
                div()
                    .text_color(p.faint)
                    .line_height(crate::ui::text(16.8))
                    .child(tr(
                        zh,
                        "填 0 表示不限次数；每次等待时间按指数退避增长。",
                        "Use 0 for unlimited attempts. The wait grows with exponential backoff.",
                    )),
            )
    }

    fn reliability_fields(
        &mut self,
        fields: [(&'static str, &'static str, &'static str); 2],
    ) -> Div {
        let narrow = self.window.viewport_size().width <= unit(560.);
        let mut row = div()
            .flex()
            .min_w_0()
            .gap(unit(12.))
            .ml(unit(22.))
            .when(narrow, |d| d.flex_col());
        for (key, label, hint) in fields {
            row = row.child(
                stack(0.)
                    .when(!narrow, |d| d.flex_1())
                    .child(self.reliability_label(label.into()))
                    .child(self.input(key, "", hint)),
            );
        }
        row
    }

    pub(super) fn reliability(&mut self) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let timeouts = stack(4.)
            .min_h(unit(77.))
            .border_b_1()
            .border_color(p.border_default)
            .py(unit(10.))
            .px(unit(12.))
            .child(self.reliability_fields([
                (
                    "connectTimeoutSeconds",
                    tr(zh, "连接超时（秒）:", "Connect timeout (seconds):"),
                    "30",
                ),
                (
                    "operationTimeoutSeconds",
                    tr(zh, "操作超时（秒）:", "Operation timeout (seconds):"),
                    "60",
                ),
            ]));
        let mut keepalive = self.advanced_row(
            "keepaliveEnabled",
            tr(zh, "启用保活", "Enable keepalive"),
            true,
            tr(zh, "定期发送协议保活包，及时发现半开连接；失败达到上限后才触发断线处理。", "Send periodic protocol keepalives to detect half-open connections. Disconnect handling starts only after the failure limit is reached."),
        ).border_b_0();
        if self.editor.form["keepaliveEnabled"] != false {
            keepalive = keepalive.child(self.reliability_fields([
                (
                    "keepaliveIntervalSeconds",
                    tr(zh, "保活间隔（秒）:", "Keepalive interval (seconds):"),
                    "30",
                ),
                (
                    "keepaliveMaxMisses",
                    tr(zh, "最大连续失败次数:", "Maximum consecutive failures:"),
                    "3",
                ),
            ]));
        }
        let settings = self
            .preference_group(tr(zh, "超时与保活", "Timeouts & Keepalive"))
            .child(
                toggle_group(p)
                    .mb(unit(12.))
                    .child(timeouts)
                    .child(keepalive),
            );
        group(p, tr(zh, "断线与保活", "Reconnect & Keepalive"))
            .child(self.reconnect_choices())
            .child(settings)
    }

    pub(super) fn logs(&mut self) -> Div {
        let zh = self.zh;
        let enabled = self.editor.form["sessionLogEnabled"] == true;
        group(self.palette, tr(zh, "终端内容日志", "Terminal content logs"))
            .child(self.checkbox(
                "sessionLogEnabled",
                tr(zh, "自动保存终端内容日志", "Auto-save terminal content logs"),
                false,
                true,
            ))
            .child(self.preference_hint(tr(
                zh,
                "保存本连接的终端输出，供回看操作内容；“设置 → 日志”记录软件运行情况，用于排查故障，两者独立。不会单独采集键盘输入，但远端回显的内容可能被保存。",
                "Saves this connection’s terminal output for later review. This is separate from Settings → Logs, which records app diagnostics for troubleshooting. Keyboard input is not collected separately, but remote-echoed text may be saved.",
            )).ml(unit(22.)).mt(unit(2.)).mb(unit(6.)))
            .when(enabled, |d| d.child(self.log_directory()))
    }

    fn log_directory(&mut self) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let key = "sessionLogDirectory";
        let has_directory = self.editor.form[key]
            .as_str()
            .is_some_and(|path| !path.is_empty());
        let input = self.input(
            key,
            "",
            tr(
                zh,
                "留空使用 FileTerm 默认目录",
                "Leave empty to use FileTerm’s default folder",
            ),
        );
        let action = |id: &'static str, label: &'static str| {
            p.action_button(id)
                .custom(
                    ButtonCustomVariant::new(self.cx)
                        .foreground(p.text)
                        .hover(p.hover),
                )
                .disabled(self.editor.testing)
                .min_w(unit(88.))
                .flex_shrink_0()
                .h(unit(36.))
                .px(unit(12.))
                .border_1()
                .border_color(p.border)
                .accessibility_label(label)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_size(crate::ui::text(13.))
                        .child(label),
                )
        };
        let controls = div()
            .flex()
            .items_center()
            .min_w_0()
            .gap(unit(8.))
            .child(input.flex_1())
            .child(
                action(
                    "browse-sessionLogDirectory",
                    tr(zh, "选择目录", "Choose folder"),
                )
                .disabled(self.editor.testing || self.editor.picker.is_some())
                .on_click(
                    self.cx
                        .listener(move |view, _, _, cx| view.choose_directory(key, cx)),
                ),
            )
            .when(has_directory, |d| {
                d.child(
                    action("clear-sessionLogDirectory", tr(zh, "清空", "Clear")).on_click(
                        self.cx.listener(move |view, _, _, cx| {
                            if let Some(editor) = &mut view.editor {
                                editor.change(key, "".into());
                                editor.revision = fileterm_lib::storage::new_id("draft");
                                cx.notify();
                            }
                        }),
                    ),
                )
            });
        stack(10.)
            .mt(unit(6.))
            .p(unit(10.))
            .border_1()
            .border_color(if p.dark { p.text.opacity(0.1) } else { p.border_default })
            .child(div().text_size(crate::ui::text(13.)).line_height(crate::ui::text(15.)).font_weight(FontWeight::SEMIBOLD)
                .child(tr(zh, "保存目录:", "Save directory:")))
            .child(controls)
            .child(self.preference_hint(tr(
                zh,
                "每次连接生成新的 .log 文件；终端输出可能包含敏感信息，请按需启用。",
                "Each connection creates a new .log file. Terminal output may contain sensitive information. Enable logging as needed.",
            )))
            .when(self.editor.form["type"] == "serial", |d| {
                let mut serial = stack(8.).mt(unit(6.)).pt(unit(10.)).border_t_1().border_color(p.border_default);
                for (key, label) in [
                    ("sessionLogIncludeInput", tr(zh, "记录发送内容（TX）", "Include transmitted data (TX)")),
                    ("sessionLogTimestamps", tr(zh, "记录时间戳", "Include timestamps")),
                    ("sessionLogRaw", tr(zh, "记录原始字节（Hex）", "Record raw bytes (Hex)")),
                ] {
                    serial = serial.child(self.checkbox(key, label, false, true));
                }
                d.child(serial.child(self.preference_hint(tr(
                    zh,
                    "串口日志可按 RX/TX、时间戳和原始字节保存；开启 TX 前请确认不会写入敏感信息。",
                    "Serial logs can include RX/TX direction, timestamps, and raw bytes. Confirm no secrets are sent before enabling TX.",
                ))))
            })
    }
}
