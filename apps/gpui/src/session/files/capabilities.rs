use crate::ui::unit;
use crate::{Palette, icon, motion, tr};
use gpui_kit::{
    Anchor, App, Div, RenderOnce, Role, TestSupportExt, Transformation, Window,
    base::{Popover, transition},
    div, percentage,
    prelude::*,
};
use serde_json::Value;

fn bytes(value: &Value, zh: bool) -> String {
    let Some(mut n) = value.as_f64().filter(|n| *n >= 0.) else {
        return tr(zh, "不可用", "Unavailable").into();
    };
    if n < 1000. {
        return format!("{n:.0} B");
    }
    for unit in ["KB", "MB", "GB", "TB"] {
        n /= 1000.;
        if n < 1000. || unit == "TB" {
            return format!("{n:.1} {unit}");
        }
    }
    unreachable!()
}

fn protocol(value: &Value) -> String {
    let mut label = value["protocol"]
        .as_str()
        .unwrap_or_default()
        .to_ascii_uppercase();
    let version = &value["protocolVersion"];
    if let Some(s) = version.as_str().filter(|s| !s.is_empty()) {
        label.push_str(&format!(" {s}"));
    } else if let Some(n) = version.as_u64().filter(|n| *n > 0) {
        label.push_str(&format!(" {n}"));
    }
    label
}

#[derive(IntoElement)]
struct Trigger {
    open: bool,
    label: String,
    zh: bool,
    p: Palette,
}

impl RenderOnce for Trigger {
    fn render(self, w: &mut Window, cx: &mut App) -> impl IntoElement {
        let p = self.p;
        let angle = transition(
            "capability-angle",
            if self.open { 0.5f32 } else { 0. },
            motion::hover(),
            w,
            cx,
        );
        let text = if self.open { p.highlight } else { p.faint };
        div()
            .id("remote-capabilities")
            .role(Role::Button)
            .tab_index(0)
            .aria_label(tr(self.zh, "远程能力", "Remote capabilities"))
            .aria_expanded(self.open)
            .flex()
            .items_center()
            .h(unit(20.))
            .gap(unit(4.))
            .px(unit(8.))
            .ml(unit(-3.))
            .rounded(unit(4.))
            .cursor_pointer()
            .border_1()
            .border_color(if self.open { p.outline } else { p.border })
            .text_size(crate::ui::text(11.))
            .text_color(text)
            .hover(move |s| s.text_color(p.highlight).border_color(p.outline))
            .child(icon("app-server", 13., text))
            .child(div().max_w(unit(90.)).truncate().child(self.label))
            .child(
                icon("app-chevron-down", 11., text)
                    .with_transformation(Transformation::rotate(percentage(angle))),
            )
            .test_support()
    }
}

pub(super) fn popover(
    value: Value,
    height: gpui_kit::Pixels,
    p: Palette,
    zh: bool,
) -> impl IntoElement {
    let label = protocol(&value);
    Popover::new("remote-capability-popover")
        // The file toolbar and path row precede the five grid rows.
        .anchor(if height < unit(24. + 24. + 4. + 206.) {
            Anchor::BottomRight
        } else {
            Anchor::TopRight
        })
        .offset(unit(4.))
        .trigger_with(move |open, _, _| Trigger { open, label, p, zh }.into_any_element())
        .content(move |_, w, _| {
            let unavailable = tr(zh, "不可用", "Unavailable");
            let disk = &value["diskSpace"];
            let space = if disk.is_object() {
                format!(
                    "{} / {}",
                    bytes(&disk["availableBytes"], zh),
                    bytes(&disk["totalBytes"], zh)
                )
            } else {
                unavailable.into()
            };
            let list = |key: &str| {
                let text = value[key]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ");
                if text.is_empty() {
                    tr(zh, "无", "None").to_owned()
                } else {
                    text
                }
            };
            let flag = |key: &str| {
                if value[key] == true {
                    tr(zh, "可用", "Available").to_owned()
                } else {
                    unavailable.to_owned()
                }
            };
            let cell = |title: &'static str, content: String| {
                div()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .gap(unit(2.))
                    .child(
                        div()
                            .text_size(crate::ui::text(10.))
                            .line_height(crate::ui::text(14.))
                            .text_color(p.faint)
                            .child(title),
                    )
                    .child(
                        div()
                            .text_size(crate::ui::text(11.))
                            .line_height(crate::ui::text(14.3))
                            .text_color(p.menu_text)
                            .whitespace_normal()
                            .child(content),
                    )
            };
            let row = |a: Div, b: Div| div().flex().w_full().gap(unit(16.)).child(a).child(b);
            let checksums = list("checksumAlgorithms");
            let extensions = list("extensions");
            // Two equal grid tracks. Extensions span both tracks.
            let measure = |s: &str| crate::session::caption_width(s, false, w);
            let column = measure(&checksums)
                .max(measure(&space))
                .max(measure(&protocol(&value)));
            let width = (measure(&extensions).max(column * 2. + unit(16.)) + unit(22.))
                .clamp(unit(300.), unit(420.));
            div()
                .id("capability-body")
                .occlude()
                .flex()
                .flex_col()
                .w(width.min(w.viewport_size().width - unit(24.)))
                .p(unit(10.))
                .gap(unit(8.))
                .bg(p.context_menu)
                .border_1()
                .border_color(p.menu_border)
                .rounded(unit(6.))
                .shadow_lg()
                .line_height(crate::ui::text(15.))
                .child(row(
                    cell(tr(zh, "协议", "Protocol"), protocol(&value)),
                    cell(tr(zh, "磁盘空间", "Disk space"), space),
                ))
                .child(row(
                    cell(tr(zh, "校验和", "Checksums"), checksums),
                    div().flex_1(),
                ))
                .child(
                    cell(tr(zh, "扩展", "Extensions"), extensions)
                        .flex_none()
                        .w_full(),
                )
                .child(row(
                    cell(tr(zh, "服务端复制", "Server-side copy"), flag("serverCopy")),
                    cell(tr(zh, "符号链接", "Symlink"), flag("symlink")),
                ))
                .child(row(
                    cell(tr(zh, "硬链接", "Hardlink"), flag("hardlink")),
                    div().flex_1(),
                ))
                .test_support()
        })
}

#[cfg(test)]
mod tests {
    use super::{bytes, protocol};
    use serde_json::json;
    #[test]
    fn decimal_disk_units_and_combined_protocol_label() {
        assert_eq!(bytes(&json!(60129542144u64), true), "60.1 GB");
        assert_eq!(bytes(&json!(-1), true), "不可用");
        assert_eq!(
            protocol(&json!({"protocol":"sftp","protocolVersion":"3"})),
            "SFTP 3"
        );
    }
}
