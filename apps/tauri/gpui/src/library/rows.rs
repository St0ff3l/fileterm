use crate::ui::unit;
use gpui_kit::{
    AnyElement, Context, Div, Hsla, TestSupportExt,
    component::{
        Sizable,
        button::{Button, ButtonVariants},
        tooltip::Tooltip,
    },
    div,
    prelude::*,
};
use serde_json::Value;

use super::{actions::Action, field};
use crate::{Page, Workspace, icon, tr};

pub(super) struct Row<'a> {
    pub(super) data: &'a Value,
    pub(super) id: String,
    pub(super) cells: [String; 4],
    pub(super) symbol: &'static str,
    pub(super) color: Hsla,
    pub(super) actions: Vec<Action>,
}

fn transfer_actions(task: &Value) -> Vec<Action> {
    use Action::*;
    let resumable = task["resumable"] == true;
    match field(task, "status") {
        "queued" | "running" if resumable => vec![Pause, Discard],
        "queued" | "running" => vec![Discard],
        "paused" | "interrupted" | "failed" if resumable => vec![Resume, Discard],
        "paused" | "interrupted" => vec![Discard],
        "done" | "canceled" | "failed" if task["cleanupPending"] != true => vec![Clear],
        _ => vec![],
    }
}

fn transfer_status(status: &str, zh: bool) -> &'static str {
    match status {
        "queued" => tr(zh, "等待中", "Queued"),
        "running" => tr(zh, "传输中", "Running"),
        "verifying" => tr(zh, "校验中", "Verifying"),
        "finalizing" => tr(zh, "正在完成", "Finalizing"),
        "paused" => tr(zh, "已暂停", "Paused"),
        "interrupted" => tr(zh, "已中断", "Interrupted"),
        "failed" => tr(zh, "失败", "Failed"),
        "done" => tr(zh, "已完成", "Completed"),
        "canceled" => tr(zh, "已取消", "Canceled"),
        _ => "—",
    }
}

pub(super) fn endpoint(target: &Value, masked: bool) -> String {
    if masked {
        return "••••".into();
    }
    let host = field(target, "host");
    if host.is_empty() {
        return String::new();
    }
    match target["port"].as_u64() {
        Some(port) => format!("{host}:{port}"),
        None => host.into(),
    }
}

fn cell(index: usize) -> Div {
    let cell = div().min_w_0().truncate();
    match index {
        0 | 2 => cell.flex_1(),
        1 => cell.w(unit(122.)),
        3 => cell.w(unit(98.)),
        _ => cell.w(unit(102.)).flex_shrink_0(),
    }
}

fn line() -> Div {
    div()
        .flex()
        .items_center()
        .flex_shrink_0()
        .w_full()
        .px(unit(16.))
        .gap(unit(12.))
        .border_b_1()
}

impl Workspace {
    pub(super) fn library_header(&self, compact: bool, short: bool, cx: &Context<Self>) -> Div {
        if self.page == Page::Records {
            return self.records_header(short);
        }
        if !compact && matches!(self.page, Page::Keys | Page::Proxies) {
            return self.managed_header(cx);
        }
        let zh = self.zh;
        let p = self.palette;
        let headers = match self.page {
            Page::Proxies => [
                tr(zh, "名称", "Name"),
                tr(zh, "类型", "Type"),
                tr(zh, "地址 / 规则", "Address / rules"),
                tr(zh, "绑定连接", "Connections"),
            ],
            Page::Keys => [
                tr(zh, "密钥 / 备注", "Key / note"),
                tr(zh, "算法", "Algorithm"),
                tr(zh, "指纹", "Fingerprint"),
                tr(zh, "绑定连接", "Connections"),
            ],
            Page::Background => return self.background_header(cx),
            _ => [
                tr(zh, "文件", "File"),
                tr(zh, "状态", "Status"),
                tr(zh, "目标路径", "Destination"),
                tr(zh, "进度", "Progress"),
            ],
        };
        line()
            .h(unit(36.))
            .bg(p.sidebar)
            .text_color(p.muted)
            .text_size(crate::ui::text(12.))
            .border_color(p.border)
            .children(
                headers
                    .into_iter()
                    .enumerate()
                    .filter(|(idx, _)| !compact || matches!(*idx, 0 | 3))
                    .map(|(idx, text)| cell(idx).child(text)),
            )
            .child(cell(4).text_right().child(tr(zh, "操作", "Actions")))
    }

    pub(super) fn library_rows(&self, filter: &str) -> Vec<Row<'_>> {
        let snapshot = &self.sessions.snapshot;
        let entries = match self.page {
            Page::Transfers => snapshot["transfers"].as_array(),
            Page::Background => snapshot["tabs"].as_array(),
            _ => Some(&self.library.items),
        };
        let mut rows = entries
            .into_iter()
            .flatten()
            .filter(|entry| {
                self.library.active.is_empty()
                    || super::managed::group(entry, self.page) == self.library.active
            })
            .filter_map(|entry| self.library_entry(entry))
            .filter(|row| {
                filter.is_empty()
                    || (self.page == Page::Background && self.background_matches(row, filter))
                    || row
                        .cells
                        .iter()
                        .any(|text| text.to_lowercase().contains(filter))
            })
            .collect::<Vec<_>>();
        let sort = self.library.sort;
        if sort.column == "custom" {
            super::proxy_order::arrange(&mut rows, &self.library.proxy_order, |r| r.data);
        } else if !sort.manual() {
            rows.sort_by(|a, b| {
                if self.page == Page::Background {
                    return super::background::compare(a, b, sort, &snapshot["sessions"]);
                }
                use super::proxy_order::{protocol, references, timestamp};
                let ord = match sort.column {
                    "updated" => match (timestamp(a.data), timestamp(b.data)) {
                        (Some(a), Some(b)) => a.cmp(&b),
                        (a, b) => return a.is_none().cmp(&b.is_none()),
                    },
                    "references" => references(a.data).cmp(&references(b.data)),
                    "type" if self.page == Page::Proxies => protocol(a.data).cmp(&protocol(b.data)),
                    "imported" => a.data["importedAt"]
                        .as_i64()
                        .cmp(&b.data["importedAt"].as_i64()),
                    "type" => a.cells[1].cmp(&b.cells[1]),
                    _ => field(a.data, "name")
                        .to_lowercase()
                        .cmp(&field(b.data, "name").to_lowercase()),
                };
                if sort.descending { ord.reverse() } else { ord }
            });
        }
        rows
    }

    fn library_entry<'a>(&self, data: &'a Value) -> Option<Row<'a>> {
        use Action::*;
        let p = self.palette;
        let zh = self.zh;
        let masked = self.store.preferences["maskConnectionAddresses"] == true;
        let id = field(data, "id").to_owned();
        let name = field(data, "name");
        let usage = super::proxy_order::references(data);
        let mut actions = vec![];
        let (cells, symbol, color) = match self.page {
            Page::Keys => {
                let note = field(data, "note");
                let full_name = [field(data, "folderName"), name, note]
                    .into_iter()
                    .filter(|text| !text.is_empty())
                    .collect::<Vec<_>>()
                    .join(" · ");
                actions.extend([CopyFingerprint, EditNote]);
                if usage == 0 {
                    actions.push(DeleteKey);
                }
                let icon = if data["encrypted"] == true {
                    "app-shield-check"
                } else {
                    "app-key"
                };
                (
                    [
                        full_name,
                        field(data, "algorithm").into(),
                        field(data, "fingerprint").into(),
                        usage.to_string(),
                    ],
                    icon,
                    p.accent,
                )
            }
            Page::Proxies if data["host"].is_string() => {
                actions.push(EditRoute);
                let kind = if data["type"] == "socks5" {
                    "SOCKS5"
                } else {
                    "HTTP CONNECT"
                };
                if usage == 0 {
                    actions.push(DeleteProxy);
                }
                (
                    [
                        name.into(),
                        kind.into(),
                        endpoint(data, masked),
                        usage.to_string(),
                    ],
                    "app-shield",
                    p.accent,
                )
            }
            Page::Proxies => {
                let ssh = data["type"] == "ssh";
                let status = field(&data["standaloneStatus"], "status");
                let mut color = p.purple;
                let summary = if ssh {
                    let count = data["forwards"].as_array().map_or(0, Vec::len);
                    let rules = tr(zh, "条规则", "rules");
                    let state = if data["standalone"]["connectionId"].is_string() {
                        match status {
                            "running" => {
                                actions.push(StopTunnel);
                                color = p.success;
                                tr(zh, "运行中", "Running")
                            }
                            "starting" => tr(zh, "启动中", "Starting"),
                            "stopping" => tr(zh, "停止中", "Stopping"),
                            "error" => {
                                actions.push(StartTunnel);
                                color = p.danger;
                                tr(zh, "异常", "Error")
                            }
                            _ => {
                                actions.push(StartTunnel);
                                tr(zh, "已停止", "Stopped")
                            }
                        }
                    } else {
                        tr(zh, "跟随连接", "On connection")
                    };
                    format!("{count} {rules} · {state}")
                } else if masked {
                    "••••".into()
                } else {
                    field(data, "scriptUrl").into()
                };
                if !matches!(status, "running" | "starting" | "stopping") {
                    actions.push(EditRoute);
                    if usage == 0 {
                        actions.push(DeleteTunnel);
                    }
                }
                let kind = if ssh {
                    tr(zh, "SSH 隧道", "SSH Tunnel")
                } else {
                    tr(zh, "HTTP 隧道", "HTTP Tunnel")
                };
                (
                    [name.into(), kind.into(), summary, usage.to_string()],
                    "material-settings_ethernet",
                    color,
                )
            }
            Page::Background => return self.background_entry(data, masked),
            Page::Records => (Default::default(), "material-description", p.text),
            Page::Transfers => {
                let status = field(data, "status");
                let color = match status {
                    "failed" => p.danger,
                    "done" => p.success,
                    "running" => p.accent,
                    _ => p.muted,
                };
                let symbol = match field(data, "direction") {
                    "upload" => "app-upload",
                    "download" => "app-download",
                    _ => "app-copy",
                };
                let progress = data["progress"]
                    .as_f64()
                    .unwrap_or_default()
                    .clamp(0., 100.);
                actions = transfer_actions(data);
                let speed = field(data, "speed");
                let path = if masked {
                    "••••"
                } else {
                    field(data, "destinationPath")
                };
                (
                    [
                        name.into(),
                        transfer_status(status, zh).into(),
                        path.into(),
                        format!("{progress:.0}%  {speed}"),
                    ],
                    symbol,
                    color,
                )
            }
            _ => return None,
        };
        Some(Row {
            data,
            id,
            cells,
            symbol,
            color,
            actions,
        })
    }

    pub(super) fn library_row(
        &self,
        index: usize,
        row: Row<'_>,
        compact: bool,
        short: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.page == Page::Background {
            return self.background_row(row, cx);
        }
        if self.page == Page::Records {
            return self.record_row(index, row.data, short, cx);
        }
        if !compact && matches!(self.page, Page::Keys | Page::Proxies) {
            return self.managed_row(index, row, cx);
        }
        let p = self.palette;
        let mut actions = cell(4).flex().justify_end().items_center().gap(unit(3.));
        for action in row.actions {
            let id = row.id.clone();
            let (label, symbol) = action.info(self.zh);
            let tint = if action.destructive() {
                p.danger
            } else {
                p.muted
            };
            let button =
                Button::new(format!("library-{index}-{action:?}"))
                    .ghost()
                    .small()
                    .accessibility_label(label)
                    .tooltip(label)
                    .when(symbol.is_empty(), |b| b.label(label))
                    .when(!symbol.is_empty(), |b| b.child(icon(symbol, 15., tint)))
                    .on_click(cx.listener(move |ws, _, window, cx| {
                        ws.library_action(action, &id, window, cx)
                    }));
            actions = actions.child(button);
        }
        let detail = compact.then(|| row.cells[1..=2].join(" · "));
        line()
            .h(unit(if compact { 62. } else { 46. }))
            .text_color(p.muted)
            .border_color(p.border)
            .hover(|s| s.bg(p.hover))
            .children(
                row.cells
                    .into_iter()
                    .enumerate()
                    .filter(|(idx, _)| !compact || matches!(*idx, 0 | 3))
                    .map(|(idx, value)| {
                        let label = if value.is_empty() {
                            "—".into()
                        } else {
                            value
                        };
                        let tooltip = if idx == 0
                            && let Some(text) = &detail
                        {
                            format!("{label}\n{text}")
                        } else {
                            label.clone()
                        };
                        let block = if idx == 0 {
                            cell(0)
                                .flex()
                                .items_center()
                                .gap(unit(8.))
                                .text_color(p.text)
                                .child(icon(row.symbol, 17., row.color))
                                .child(
                                    div()
                                        .min_w_0()
                                        .flex_1()
                                        .flex()
                                        .flex_col()
                                        .child(div().truncate().child(label))
                                        .when_some(detail.clone(), |d, text| {
                                            d.child(
                                                div()
                                                    .truncate()
                                                    .text_size(crate::ui::text(12.))
                                                    .text_color(p.muted)
                                                    .child(text),
                                            )
                                        }),
                                )
                        } else {
                            cell(idx).child(label)
                        };
                        block
                            .id(format!("library-{index}-cell-{idx}"))
                            .tooltip(move |w, cx| Tooltip::new(tooltip.clone()).build(w, cx))
                            .test_support()
                    }),
            )
            .child(actions)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn resumable_tasks_must_be_discarded_before_removal() {
        use Action::*;
        assert_eq!(
            transfer_actions(&json!({"status":"running","resumable":true})),
            [Pause, Discard]
        );
        assert_eq!(
            transfer_actions(&json!({"status":"failed","resumable":true})),
            [Resume, Discard]
        );
        assert!(transfer_actions(&json!({"status":"canceled","cleanupPending":true})).is_empty());
        assert!(transfer_actions(&json!({"status":"finalizing"})).is_empty());
        assert_eq!(transfer_actions(&json!({"status":"done"})), [Clear]);
    }

    #[test]
    fn masking_applies_before_search() {
        let target = json!({"host":"example.test","port":22});
        assert_eq!(endpoint(&target, true), "••••");
        assert_eq!(endpoint(&target, false), "example.test:22");
    }
}
