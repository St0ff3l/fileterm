use crate::ui::PanelButton as _;
use crate::ui::unit;
use gpui_kit::{
    AnyElement, Context, Div, Hsla, TestSupportExt,
    component::{Disableable, Sizable, button::ButtonVariants, menu::ContextMenuExt},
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

pub(super) fn transfer_actions(task: &Value) -> Vec<Action> {
    use Action::*;
    let resumable = task["resumable"] == true;
    let discard = if task["cleanupPending"] == true {
        ForceDiscard
    } else {
        Discard
    };
    match field(task, "status") {
        "queued" | "running" if resumable => vec![Pause],
        "queued" | "running" => vec![discard],
        "paused" | "interrupted" | "failed" if resumable => vec![Resume, discard],
        _ if task["cleanupPending"] == true => vec![ForceDiscard],
        "failed" if !field(task, "partialPath").is_empty() => vec![Discard],
        "paused" | "interrupted" => vec![Discard],
        "done" | "canceled" | "failed" if !resumable => vec![Clear],
        _ => vec![],
    }
}

pub(super) fn transfer_status(task: &Value, zh: bool) -> &'static str {
    let direction = field(task, "direction");
    match field(task, "status") {
        "queued" => match direction {
            "copy" => tr(zh, "等待复制", "Waiting to copy"),
            "upload" => tr(zh, "等待上传", "Waiting to Upload"),
            _ => tr(zh, "等待下载", "Waiting to Download"),
        },
        "done" => match direction {
            "copy" => tr(zh, "复制完成", "Copy completed"),
            "upload" => tr(zh, "上传完成", "Upload Done"),
            _ => tr(zh, "下载完成", "Download Done"),
        },
        "canceled" => match direction {
            "copy" => tr(zh, "复制已取消", "Copy canceled"),
            "upload" => tr(zh, "上传已终止", "Upload Canceled"),
            _ => tr(zh, "下载已终止", "Download Canceled"),
        },
        "failed" => match direction {
            "copy" => tr(zh, "复制失败", "Copy failed"),
            "upload" => tr(zh, "上传失败", "Upload Failed"),
            _ => tr(zh, "下载失败", "Download Failed"),
        },
        "paused" => tr(zh, "已暂停，可继续", "Paused, ready to resume"),
        "interrupted" => tr(zh, "传输中断，可继续", "Interrupted, ready to resume"),
        "verifying" => tr(zh, "正在校验", "Verifying"),
        "finalizing" => tr(zh, "正在替换目标文件", "Replacing target file"),
        _ => match direction {
            "copy" => tr(zh, "复制中", "Copying"),
            "upload" => tr(zh, "上传中", "Uploading"),
            _ => tr(zh, "下载中", "Downloading"),
        },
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
            Page::Background => return self.background_header(short, cx),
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
            Page::Background => return self.background_rows(filter),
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
                if self.page == Page::Proxies {
                    return super::route_menu::matches_filter(
                        row.data,
                        filter,
                        self.store.preferences["maskConnectionAddresses"] == true,
                    );
                }
                if self.page == Page::Keys {
                    return filter.is_empty()
                        || ["name", "note", "algorithm", "fingerprint"]
                            .iter()
                            .any(|key| field(row.data, key).to_lowercase().contains(filter));
                }
                filter.is_empty()
                    || row
                        .cells
                        .iter()
                        .any(|text| text.to_lowercase().contains(filter))
            })
            .collect::<Vec<_>>();
        let sort = self.library.sort;
        if self.page == Page::Keys && sort.manual() {
            rows.sort_by_key(|r| {
                self.library
                    .key_tree
                    .order(&r.id, r.data["importedAt"].as_i64().unwrap_or_default())
            });
        } else if sort.column == "custom" {
            super::proxy_order::arrange(&mut rows, &self.library.proxy_order, |r| r.data);
        } else if !sort.manual() {
            rows.sort_by(|a, b| {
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
                actions.push(EditNote);
                if usage == 0 {
                    actions.push(DeleteKey);
                }
                let icon = "app-key";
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
                actions.extend([TestProxy, EditRoute]);
                let kind = if data["type"] == "socks5" {
                    tr(zh, "SOCKS5 代理", "SOCKS5 Proxy")
                } else {
                    tr(zh, "HTTP 代理", "HTTP Proxy")
                };
                actions.push(DeleteProxy);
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
                            "starting" => {
                                actions.push(StopTunnel);
                                tr(zh, "启动中", "Starting")
                            }
                            "stopping" => {
                                actions.push(StopTunnel);
                                tr(zh, "停止中", "Stopping")
                            }
                            "error" => {
                                actions.push(StartTunnel);
                                color = p.danger;
                                tr(zh, "失败", "Failed")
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
                actions.push(EditRoute);
                actions.push(DeleteTunnel);
                let kind = if ssh {
                    tr(zh, "SSH 隧道", "SSH Tunnel")
                } else {
                    tr(zh, "HTTP 隧道", "HTTP Tunnel")
                };
                (
                    [
                        name.into(),
                        kind.into(),
                        summary,
                        if usage == 0 {
                            "--".into()
                        } else {
                            usage.to_string()
                        },
                    ],
                    "material-settings_ethernet",
                    color,
                )
            }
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
                        transfer_status(data, zh).into(),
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
        if self.page == Page::Records {
            return self.record_row(index, row.data, short, cx);
        }
        if !compact && matches!(self.page, Page::Keys | Page::Proxies) {
            if self.page == Page::Keys {
                let menu = self.key_menu(&row.id, false, cx);
                return div()
                    .flex_none()
                    .w_full()
                    .child(
                        div()
                            .id(format!("key-row-{index}"))
                            .w_full()
                            .child(self.managed_row(index, row, cx))
                            .test_support(),
                    )
                    .context_menu(menu)
                    .into_any_element();
            }
            let menu = self.route_menu(row.data, cx);
            return div()
                .flex_none()
                .w_full()
                .child(self.managed_row(index, row, cx))
                .context_menu(menu)
                .into_any_element();
        }
        let p = self.palette;
        let mut actions = cell(4)
            .flex()
            .justify_end()
            .items_center()
            .gap(unit(if self.page == Page::Proxies { 6. } else { 3. }));
        for action in row.actions {
            if action == Action::TestProxy {
                actions = actions.child(self.proxy_test_button(index, &row.id, cx));
                continue;
            }
            let id = row.id.clone();
            let (label, symbol) = action.info(self.zh);
            let spinning = matches!(action, Action::StartTunnel | Action::StopTunnel)
                && (self.library.tunnel_pending.contains_key(&id)
                    || row.data["standaloneStatus"]["status"] == "stopping");
            let tint = if action.destructive() {
                p.danger
            } else {
                p.muted
            };
            let button = {
                let id = format!("library-{index}-{action:?}");
                if symbol.is_empty() {
                    p.action_button(id)
                } else {
                    p.icon_button(id)
                }
            }
            .ghost()
            .small()
            .when(self.page == Page::Proxies, |b| b.size(unit(28.)).p_0())
            .accessibility_label(label)
            .disabled(
                matches!(action, Action::EditRoute | Action::DeleteTunnel)
                    && super::route_menu::active(row.data)
                    || self.library.tunnel_pending.contains_key(&id)
                    || (action == Action::StopTunnel
                        && row.data["standaloneStatus"]["status"] == "stopping"),
            )
            .map(crate::ui::button_tip(label))
            .when(symbol.is_empty(), |b| b.toolbar_label(label))
            .when(spinning, |b| {
                b.child(gpui_kit::component::spinner::Spinner::new().with_size(unit(12.)))
            })
            .when(!spinning && !symbol.is_empty(), |b| {
                b.child(icon(symbol, 15., tint))
            })
            .on_click(cx.listener(move |ws, _, window, cx| {
                cx.stop_propagation();
                ws.library_action(action, &id, window, cx)
            }));
            actions = actions.child(button);
        }
        let detail = compact.then(|| row.cells[1..=2].join(" · "));
        let rendered = line()
            .group("library-row")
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
                            if idx == 3
                                && self.page == Page::Proxies
                                && row.data["host"].is_string()
                            {
                                cell(idx).child(self.assignment_link(
                                    index,
                                    &row.id,
                                    super::field(row.data, "name"),
                                    label,
                                    cx,
                                ))
                            } else {
                                cell(idx).child(label)
                            }
                        };
                        block
                            .id(format!("library-{index}-cell-{idx}"))
                            .tooltip(move |w, cx| crate::ui::compact_tip(tooltip.clone(), w, cx))
                            .test_support()
                    }),
            )
            .child(actions);
        if self.page == Page::Keys {
            self.key_drag(
                rendered.id(format!("library-row-{index}")),
                &row.id,
                field(row.data, "name"),
                false,
                cx,
            )
            .context_menu(self.key_menu(&row.id, false, cx))
            .into_any_element()
        } else if self.page == Page::Proxies {
            let failure = row.data["standaloneStatus"]["error"]
                .as_str()
                .filter(|e| !e.is_empty() && row.data["standalone"].is_object());
            let rendered =
                self.tunnel_feedback(rendered.id(format!("library-row-{index}")), index, failure);
            self.interactive_route(rendered, row.data, cx)
                .context_menu(self.route_menu(row.data, cx))
                .into_any_element()
        } else {
            rendered.into_any_element()
        }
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
            [Pause]
        );
        assert_eq!(
            transfer_actions(&json!({"status":"failed","resumable":true})),
            [Resume, Discard]
        );
        assert_eq!(
            transfer_actions(&json!({"status":"canceled","cleanupPending":true})),
            [ForceDiscard]
        );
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
