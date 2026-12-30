use crate::ui::PanelButton as _;
use fileterm_lib::{commands, storage};
use gpui_kit::{
    Context, Div, PathPromptOptions, TestSupportExt,
    component::{Disableable, Sizable, button::ButtonVariants},
    prelude::*,
};
use serde_json::Value;

use super::{
    Choice, Editor,
    fields::{Form, row},
    protocol,
};
use crate::{
    Workspace, tr,
    ui::{icon, text, unit},
};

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
        if self.store.locked || editor.testing || protocol(&editor.form) != "serial" {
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
        if cfg!(test) {
            editor.finish_scan(&request, Ok(editor.endpoints.clone()));
            cx.notify();
            return;
        }
        let current = protocol(&editor.form).to_owned();
        let serial = current == "serial";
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
                } else if editor.finish_scan(&request, result) {
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
}

impl Editor {
    pub(super) fn begin_scan(&mut self) -> Option<String> {
        if self.scan.is_some()
            || self.testing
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
        items.sort_by(|a, b| {
            crate::manager::natural_order(a[field].as_str().unwrap(), b[field].as_str().unwrap())
        });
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
        let Some(scan) = self.scan.take_if(|scan| scan.id == request) else {
            return false;
        };
        if self.testing || scan.superseded {
            return true;
        }
        match result {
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
            for (target, source) in [
                ("deviceSerialNumber", "serialNumber"),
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

fn alias_matches(item: &Value, query: &str) -> bool {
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
            "已记住设备身份。端口名称变化时会尝试自动匹配。",
            "The device identity is saved. A changed port name can be matched automatically.",
        )
    } else if !form["deviceVendorId"].is_null() || !form["deviceProductId"].is_null() {
        tr(
            zh,
            "串口设备没有序列号，端口变化后请重新选择。",
            "This adapter has no serial number. Select the port again if its name changes.",
        )
    } else {
        tr(
            zh,
            "当前仅按设备路径保存。USB 串口重连可能匹配到另一设备，建议从设备列表选择。",
            "Only the device path is saved. Reconnecting a USB serial port may select another \
             device. Select a detected port to bind its identity.",
        )
    }
}

impl Form<'_, '_> {
    fn serial_picker(&mut self, items: Vec<Choice>) -> Div {
        let busy = self.editor.scan.is_some();
        let (zh, p) = (self.zh, self.palette);
        let label = if busy {
            tr(zh, "正在扫描串口设备", "Scanning serial ports")
        } else {
            tr(zh, "刷新设备列表", "Refresh device list")
        };
        let picker = self.choices("endpoint", "", items);
        let identity = serial_identity_hint(&self.editor.form, zh);
        let refresh = p
            .action_button("scan-devices")
            .ghost()
            .flex_shrink_0()
            .h(unit(36.))
            .px(unit(12.))
            .accessibility_label(label)
            .tooltip(label)
            .loading(busy)
            .disabled(busy || self.editor.testing)
            .when(!busy, |b| b.child(icon("app-refresh", 14., p.text)))
            .regular_label(label)
            .on_click(self.cx.listener(|view, _, _, cx| view.list_endpoints(cx)));
        gpui_kit::div()
            .flex()
            .flex_col()
            .min_w_0()
            .pl(unit(82.))
            .text_size(text(12.))
            .line_height(text(19.2))
            .text_color(p.muted)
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
            .when_some(self.editor.endpoint_error.as_ref(), |d, error| {
                let failed = tr(zh, "串口设备扫描失败", "Unable to scan serial ports");
                d.child(
                    gpui_kit::div()
                        .text_color(p.warning)
                        .child(format!("{failed} · {error}")),
                )
            })
            .child(
                gpui_kit::div()
                    .id("serial-port-identity")
                    .aria_label(identity)
                    .test_support()
                    .mt(unit(6.))
                    .child(identity),
            )
    }

    pub(super) fn endpoint_picker(&mut self) -> Div {
        let serial = self.editor.form["type"] == "serial";
        let description = if serial {
            tr(self.zh, "串口设备", "Serial ports")
        } else {
            "SSH Config"
        };
        let mut items = vec![];
        if !serial {
            items.push(Choice(
                String::new(),
                tr(self.zh, "请选择", "Select").into(),
            ));
        }
        items.extend(
            self.editor
                .endpoints
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    if !serial
                        && !cfg!(target_os = "macos")
                        && !alias_matches(
                            item,
                            self.editor.form["host"].as_str().unwrap_or_default(),
                        )
                    {
                        return None;
                    }
                    let name = item[if serial { "portName" } else { "alias" }].as_str()?;
                    let label = if self.mask_addresses {
                        format!("{description} {}", index + 1)
                    } else if serial {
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
                    } else if !self.mask_addresses
                        && let Some(host) = item["hostname"].as_str().filter(|s| !s.is_empty())
                    {
                        format!("{name} — {host}")
                    } else {
                        name.to_owned()
                    };
                    Some(Choice(index.to_string(), label))
                }),
        );
        if serial {
            return self.serial_picker(items);
        }
        let hint = self.editor.endpoint_error.clone().or_else(|| {
            (self.editor.scan.is_none()
                && self.editor.endpoints.is_empty()
                && !self.editor.endpoint_version.is_empty())
            .then(|| {
                tr(
                    self.zh,
                    "没有可用设备或配置",
                    "No devices or host aliases found",
                )
                .to_string()
            })
        });
        gpui_kit::div()
            .flex()
            .flex_col()
            .child(
                row()
                    .child(self.choices("endpoint", description, items))
                    .child(
                        self.palette
                            .action_button("scan-devices")
                            .small()
                            .compact_label(tr(self.zh, "刷新", "Refresh"))
                            .loading(self.editor.scan.is_some())
                            .disabled(self.editor.scan.is_some() || self.editor.testing)
                            .on_click(self.cx.listener(|view, _, _, cx| view.list_endpoints(cx))),
                    ),
            )
            .when_some(hint, |d, info| {
                d.child(
                    gpui_kit::div()
                        .text_color(self.palette.warning)
                        .text_size(crate::ui::text(12.))
                        .child(info),
                )
            })
    }
}

#[cfg(test)]
mod tests;
