use std::time::Duration;

use fileterm_lib::{commands, storage};
use gpui_kit::{
    Context, Div, PathPromptOptions, TestSupportExt, component::Disableable, prelude::*,
};
use serde_json::Value;

use super::{
    Choice, Editor,
    fields::{Form, row},
    protocol,
};
use crate::{
    Workspace, tr,
    ui::{button::Size, icon, text, unit},
};

const SERIAL_BUSY: Duration = Duration::from_millis(360);

pub(super) struct Scan {
    id: String,
    superseded: bool,
}

fn serial_snapshot(data: &Value) -> Option<Vec<Value>> {
    let ports = data.as_array()?;
    let mut names = std::collections::HashSet::new();
    for port in ports {
        let name = port["portName"].as_str()?;
        if name.trim().is_empty()
            || name.chars().any(char::is_control)
            || !names.insert(name)
            || ["product", "manufacturer", "portType", "serialNumber"]
                .iter()
                .any(|k| !port[*k].is_null() && !port[*k].is_string())
            || ["vendorId", "productId"].iter().any(|k| {
                !port[*k].is_null() && port[*k].as_u64().is_none_or(|id| id > u16::MAX.into())
            })
        {
            return None;
        }
    }
    Some(ports.clone())
}

impl Workspace {
    // An editor can stay mounted behind the workspace lock. Drop this observer
    // with that editor so another window cannot inherit its requests.
    pub(super) fn observe_picker_lock(cx: &mut Context<Self>) -> gpui_kit::Subscription {
        let mut locked = false;
        cx.observe_self(move |ws, cx| {
            if ws.store.locked == locked {
                return;
            }
            locked = ws.store.locked;
            let Some(editor) = ws.editor.as_mut() else {
                return;
            };
            if locked {
                editor.watch = None;
                editor.scan = None;
                editor.picker = None;
                editor.key_import = None;
                editor.endpoints.clear();
                editor.endpoint_version = storage::new_id("endpoints");
                editor.endpoint_error = None;
                editor.interfaces.cancel();
                editor.routing.suspend();
            } else {
                let network = editor.network_revision().is_some();
                ws.watch_endpoints(cx);
                if network {
                    ws.refresh_interfaces(cx);
                    ws.run_route(super::routing::Action::Read, cx);
                }
            }
        })
    }

    pub(super) fn choose_directory(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if self.store.locked || editor.testing || editor.picker.is_some() {
            return;
        }
        let generation = editor.revision.clone();
        let request = storage::new_id("directory");
        editor.picker = Some(request.clone());
        cx.notify();
        let paths = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: None,
        });
        cx.spawn(async move |view, cx| {
            let picked = paths.await;
            let _ = view.update(cx, |ws, cx| {
                let Some(editor) = &mut ws.editor else { return };
                if editor.picker.as_ref() != Some(&request) {
                    return;
                }
                editor.picker = None;
                cx.notify();
                if ws.store.locked || editor.revision != generation || editor.testing {
                    return;
                }
                match picked {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        editor.change(key, paths[0].to_string_lossy().as_ref().into());
                        editor.revision = storage::new_id("draft");
                    }
                    Ok(Err(e)) => editor.feedback = Some(Err(e.to_string())),
                    _ => return,
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn watch_endpoints(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if self.store.locked || !matches!(protocol(&editor.form), "serial" | "ssh-config") {
            return;
        }
        let serial = editor.form["type"] == "serial";
        if !serial && editor.section != "general" {
            return;
        }
        let watch = storage::new_id("endpoints");
        editor.watch = Some(watch.clone());
        if cfg!(test) {
            return;
        }
        self.list_endpoints(cx);
        if serial {
            cx.spawn(async move |view, cx| {
                loop {
                    cx.background_executor()
                        .timer(std::time::Duration::from_secs(3))
                        .await;
                    if view
                        .update(cx, |ws, cx| {
                            if ws.store.locked
                                || ws.editor.as_ref().and_then(|e| e.watch.as_ref()) != Some(&watch)
                            {
                                return false;
                            }
                            ws.list_endpoints(cx);
                            true
                        })
                        .ok()
                        != Some(true)
                    {
                        break;
                    }
                }
            })
            .detach();
        }
    }

    // Hook for the workspace's single serial:ports-changed event dispatcher.
    pub(crate) fn serial_ports_changed(&mut self, data: &Value, cx: &mut Context<Self>) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if self.store.locked || editor.busy() || protocol(&editor.form) != "serial" {
            return;
        }
        let Some(ports) = serial_snapshot(data) else {
            return;
        };
        if let Some(scan) = &mut editor.scan {
            // Do not start another enumeration while the old one is still running.
            scan.superseded = true;
        }
        if editor.replace_endpoints(ports) {
            cx.notify();
        }
    }

    fn list_endpoints(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if self.store.locked {
            return;
        }
        let Some(request) = editor.begin_scan() else {
            return;
        };
        let current = protocol(&editor.form).to_owned();
        let serial = current == "serial";
        let minimum = if serial { SERIAL_BUSY } else { Duration::ZERO };
        if cfg!(test) {
            let ports = editor.endpoints.clone();
            self.receive_endpoints(request, Ok(ports), minimum, cx);
            return;
        }
        let start = cx.background_executor().now();
        let focus = editor.focus.clone();
        let app = self.store.app.clone();
        let task = self.store.runtime.spawn(async move {
            if serial {
                commands::app_list_serial_ports().await.map(|items| {
                    items
                        .into_iter()
                        .map(|item| serde_json::json!(item))
                        .collect::<Vec<_>>()
                })
            } else {
                commands::app_list_ssh_config_hosts(app).map(|items| {
                    items
                        .into_iter()
                        .map(|item| serde_json::json!(item))
                        .collect()
                })
            }
        });
        cx.spawn(async move |view, cx| {
            let result = task
                .await
                .map_err(|error| error.to_string())
                .and_then(|v| v.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                let Some(editor) = &mut ws.editor else { return };
                if focus != editor.focus || protocol(&editor.form) != current {
                    return;
                }
                if ws.store.locked {
                    editor.scan = None;
                } else {
                    let remaining = minimum.saturating_sub(cx.background_executor().now() - start);
                    ws.receive_endpoints(request, result, remaining, cx);
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn receive_endpoints(
        &mut self,
        request: String,
        result: Result<Vec<Value>, String>,
        remaining: Duration,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.editor.as_mut() else {
            return;
        };
        if remaining.is_zero() {
            if editor.finish_scan(&request, result) {
                cx.notify();
            }
            return;
        }
        // Publish the snapshot (or error) immediately, then keep only the
        // controls busy. A hotplug event during this delay must win.
        if !editor.apply_scan(&request, result) {
            return;
        }
        cx.notify();
        let wait = cx.background_executor().timer(remaining);
        cx.spawn(async move |view, cx| {
            wait.await;
            let _ = view.update(cx, |ws, cx| {
                if let Some(editor) = &mut ws.editor
                    && editor.scan.take_if(|scan| scan.id == request).is_some()
                {
                    cx.notify();
                }
            });
        })
        .detach();
    }
}

impl Editor {
    // Tauri unmounts the field between sections. Keep the draft but release
    // resolved addresses and reject replies from its previous mount.
    pub(super) fn retire_aliases(&mut self) {
        self.scan = None;
        self.watch = None;
        self.endpoints.clear();
        self.endpoint_version = storage::new_id("endpoints");
        self.endpoint_error = None;
    }

    pub(super) fn begin_scan(&mut self) -> Option<String> {
        if self.scan.is_some()
            || self.busy()
            || !matches!(protocol(&self.form), "serial" | "ssh-config")
        {
            return None;
        }
        let id = storage::new_id("scan");
        self.scan = Some(Scan {
            id: id.clone(),
            superseded: false,
        });
        self.endpoint_error = None;
        Some(id)
    }

    fn replace_endpoints(&mut self, mut items: Vec<Value>) -> bool {
        let field = if self.form["type"] == "serial" {
            "portName"
        } else {
            "alias"
        };
        items.retain(|item| item[field].as_str().is_some_and(|s| !s.trim().is_empty()));
        // SSH suggestions follow the order in the user's configuration.
        if field == "portName" {
            items.sort_by(|a, b| {
                crate::manager::natural_order(
                    a[field].as_str().unwrap(),
                    b[field].as_str().unwrap(),
                )
            });
        }
        let cleared = self.endpoint_error.take().is_some();
        if self.endpoints == items && !self.endpoint_version.is_empty() {
            return cleared;
        }
        self.endpoint_version = storage::new_id("endpoints");
        self.endpoints = items;
        true
    }

    pub(super) fn finish_scan(
        &mut self,
        request: &str,
        result: Result<Vec<Value>, String>,
    ) -> bool {
        if !self.apply_scan(request, result) {
            return false;
        }
        self.scan = None;
        true
    }

    fn apply_scan(&mut self, request: &str, result: Result<Vec<Value>, String>) -> bool {
        let Some(scan) = self.scan.as_ref().filter(|scan| scan.id == request) else {
            return false;
        };
        if (self.busy() && self.form["type"] == "serial") || scan.superseded {
            return true;
        }
        match result {
            Err(_) if protocol(&self.form) == "ssh-config" => {
                // An unreadable configuration must not prevent a manual alias.
                self.replace_endpoints(Vec::new());
            }
            Err(error) => self.endpoint_error = Some(error),
            Ok(items) => {
                self.replace_endpoints(items);
            }
        }
        true
    }

    pub(super) fn serial_selection(&self) -> Option<String> {
        let path = self.form["devicePath"].as_str()?;
        self.endpoints
            .iter()
            .position(|item| item["portName"] == path)
            .map(|i| i.to_string())
    }

    pub(super) fn serial_picker_disabled(&self) -> bool {
        self.form["type"] == "serial" && (self.scan.is_some() || self.endpoints.is_empty())
    }

    pub(super) fn pick_endpoint(&mut self, index: &Value) {
        if self.serial_picker_disabled() {
            return;
        }
        let Some(item) = index
            .as_str()
            .and_then(|v| v.parse::<usize>().ok())
            .and_then(|index| self.endpoints.get(index))
            .cloned()
        else {
            return;
        };
        if self.form["type"] == "serial" {
            self.change("devicePath", item["portName"].clone());
            self.form["deviceSerialNumber"] =
                item["serialNumber"].as_str().unwrap_or_default().into();
            for (target, source) in [
                ("deviceProductId", "productId"),
                ("deviceVendorId", "vendorId"),
                ("devicePortType", "portType"),
            ] {
                self.form[target] = item[source].clone();
            }
        } else if protocol(&self.form) == "ssh-config" {
            self.change("host", item["alias"].clone());
            if self.form["name"] == "" {
                self.change("name", item["alias"].clone());
            }
        }
        self.revision = storage::new_id("draft");
    }
}

pub(super) fn alias_matches(item: &Value, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || ["alias", "hostname"].iter().any(|field| {
            item[*field]
                .as_str()
                .is_some_and(|s| s.to_lowercase().contains(&query))
        })
}

fn serial_identity_hint(form: &Value, zh: bool) -> &'static str {
    if form["deviceSerialNumber"]
        .as_str()
        .is_some_and(|s| !s.trim().is_empty())
    {
        tr(
            zh,
            "已记住设备身份；端口名称变化时会尝试自动匹配。",
            "The device identity is saved; a changed port name can be matched automatically.",
        )
    } else if !form["deviceVendorId"].is_null() || !form["deviceProductId"].is_null() {
        tr(
            zh,
            "串口设备没有序列号，端口变化后请重新选择",
            "This adapter has no serial number. Select the port again if its name changes.",
        )
    } else {
        tr(
            zh,
            "当前仅按设备路径保存；USB 串口重连可能匹配到另一设备，建议从设备列表选择。",
            "Only the device path is saved; reconnecting a USB serial port may select another \
             device. Select a detected port to bind its identity.",
        )
    }
}

fn serial_error(error: &str, zh: bool) -> String {
    // app_list_serial_ports reports either a timeout or an OS enumeration
    // error. Preserve the surrounding command and driver diagnostics.
    let failed = tr(zh, "串口设备扫描失败", "Unable to scan serial ports");
    let timeout = tr(
        zh,
        "串口设备扫描超时，请稍后重试或手动输入设备路径。",
        "Serial port scanning timed out. Try again later or enter the device path manually.",
    );
    let mut message = error.replace("串口设备扫描超时", timeout);
    if let Some((head, tail)) = message.split_once("串口设备扫描失败：") {
        let prefix = tr(zh, "串口设备扫描失败：", "Unable to scan serial ports: ");
        message = format!("{head}{prefix}{}", tail.trim_start());
    }
    format!("{failed}: {message}")
}

impl Form<'_, '_> {
    fn serial_picker(&mut self, items: Vec<Choice>) -> Div {
        let busy = self.editor.scan.is_some();
        let (zh, p) = (self.zh, self.palette);
        let scanning = tr(zh, "正在扫描串口设备", "Scanning serial ports");
        let idle = tr(zh, "刷新设备列表", "Refresh device list");
        let label = if busy { scanning } else { idle };
        let reserve = Size::Regular
            .label(scanning)
            .width(p, self.window)
            .max(Size::Regular.label(idle).width(p, self.window));
        let picker = self.choices("endpoint", "", items);
        let identity = serial_identity_hint(&self.editor.form, zh);
        let disabled = busy || self.editor.busy();
        let ink = if disabled {
            p.text.opacity(0.5)
        } else {
            p.text
        };
        let refresh = p
            .action_button("scan-devices")
            .border_1()
            .border_color(p.secondary_border())
            .flex_shrink_0()
            .h(unit(36.))
            .w(reserve + unit(64.))
            .px(unit(20.))
            .map(crate::ui::button_tip(label))
            .disabled(disabled)
            .child(
                gpui_kit::div()
                    .flex()
                    .items_center()
                    .gap(unit(8.))
                    .when(busy, |d| {
                        d.child(crate::motion::action_spinner(ink, self.cx))
                    })
                    .when(!busy, |d| d.child(icon("app-refresh", 14., ink)))
                    .child(
                        gpui_kit::div()
                            .flex()
                            .justify_center()
                            .w(reserve)
                            .child(Size::Regular.label(label)),
                    ),
            )
            .on_click(self.cx.listener(|view, _, _, cx| view.list_endpoints(cx)));
        let hint = || {
            // .ssh-field-hint follows .serial-port-picker__error at the same
            // specificity, so both rows retain the 6px margin in the grid.
            gpui_kit::div()
                .mt(unit(6.))
                .text_size(text(12.))
                .line_height(text(19.2))
                .text_color(p.muted)
                .whitespace_normal()
        };
        gpui_kit::div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_w_0()
            .gap(unit(10.))
            .pl(unit(82.))
            .child(
                row()
                    .gap(unit(8.))
                    .child(
                        gpui_kit::div()
                            .id("serial-port-picker")
                            .test_support()
                            .min_w_0()
                            .flex_1()
                            .child(picker),
                    )
                    .child(refresh),
            )
            .when_some(
                self.editor
                    .endpoint_error
                    .as_ref()
                    .filter(|e| !e.is_empty()),
                |d, error| {
                    let message = serial_error(error, zh);
                    d.child(
                        hint()
                            .id("serial-port-error")
                            .aria_label(message.clone())
                            .test_support()
                            .child(message),
                    )
                },
            )
            .child(
                hint()
                    .id("serial-port-identity")
                    .aria_label(identity)
                    .test_support()
                    .child(identity),
            )
    }

    pub(super) fn endpoint_picker(&mut self) -> Div {
        let items = self
            .editor
            .endpoints
            .iter()
            .enumerate()
            .filter_map(|(index, item)| {
                let name = item["portName"].as_str()?;
                let label = if self.mask_addresses {
                    let description = tr(self.zh, "串口设备", "Serial ports");
                    format!("{description} {}", index + 1)
                } else {
                    let identity = ["product", "manufacturer"]
                        .iter()
                        .filter_map(|k| item[*k].as_str().filter(|s| !s.is_empty()))
                        .collect::<Vec<_>>()
                        .join(" · ");
                    if identity.is_empty() {
                        name.to_owned()
                    } else {
                        format!("{name} — {identity}")
                    }
                };
                Some(Choice(index.to_string(), label))
            })
            .collect();
        self.serial_picker(items)
    }
}

#[cfg(test)]
mod tests;
