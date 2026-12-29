use fileterm_lib::{commands, storage};
use gpui_kit::{
    Context, Div, PathPromptOptions,
    component::{Disableable, Sizable, button::Button},
    prelude::*,
};
use serde_json::Value;

use super::{
    Choice, Editor,
    fields::{Form, row},
    protocol,
};
use crate::{Workspace, tr};

impl Workspace {
    pub(super) fn choose_directory(&mut self, key: &'static str, cx: &mut Context<Self>) {
        let Some(editor) = &self.editor else { return };
        let generation = editor.revision.clone();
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

    fn list_endpoints(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if self.store.locked || editor.scanning || editor.testing {
            return;
        }
        editor.scanning = true;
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
                editor.scanning = false;
                if !ws.store.locked && !editor.testing {
                    match result {
                        Ok(endpoints) => {
                            editor.feedback = endpoints.is_empty().then(|| {
                                Err(tr(
                                    ws.zh,
                                    "没有可用设备或配置",
                                    "No devices or host aliases found",
                                )
                                .into())
                            });
                            editor.endpoints = endpoints;
                            editor.revision = storage::new_id("draft");
                        }
                        Err(message) => editor.feedback = Some(Err(message)),
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

impl Editor {
    pub(super) fn pick_endpoint(&mut self, index: &Value) {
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

impl Form<'_, '_> {
    pub(super) fn endpoint_picker(&mut self) -> Div {
        let serial = self.editor.form["type"] == "serial";
        let description = if serial {
            tr(self.zh, "串口设备", "Serial ports")
        } else {
            "SSH Config"
        };
        let mut items = vec![Choice(
            String::new(),
            tr(self.zh, "请选择", "Select").into(),
        )];
        items.extend(
            self.editor
                .endpoints
                .iter()
                .enumerate()
                .filter_map(|(index, item)| {
                    let name = item[if serial { "portName" } else { "alias" }].as_str()?;
                    let label = if self.mask_addresses {
                        format!("{description} {}", index + 1)
                    } else {
                        name.to_owned()
                    };
                    Some(Choice(index.to_string(), label))
                }),
        );
        row()
            .child(self.choices("endpoint", description, items))
            .child(
                Button::new("scan-devices")
                    .small()
                    .label(tr(self.zh, "刷新", "Refresh"))
                    .loading(self.editor.scanning)
                    .disabled(self.editor.scanning || self.editor.testing)
                    .on_click(self.cx.listener(|view, _, _, cx| view.list_endpoints(cx))),
            )
    }
}
