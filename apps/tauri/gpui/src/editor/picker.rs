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
        if cfg!(test)
            || self.store.locked
            || !matches!(protocol(&editor.form), "serial" | "ssh-config")
        {
            return;
        }
        let serial = editor.form["type"] == "serial";
        let watch = storage::new_id("endpoints");
        editor.watch = Some(watch.clone());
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

    fn list_endpoints(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = &mut self.editor else {
            return;
        };
        if self.store.locked
            || editor.scan.is_some()
            || editor.testing
            || !matches!(protocol(&editor.form), "serial" | "ssh-config")
        {
            return;
        }
        let request = storage::new_id("scan");
        editor.scan = Some(request.clone());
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
                if !ws.store.locked && editor.finish_scan(&request, result) {
                    cx.notify();
                }
            });
        })
        .detach();
        cx.notify();
    }
}

impl Editor {
    pub(super) fn finish_scan(
        &mut self,
        request: &str,
        result: Result<Vec<Value>, String>,
    ) -> bool {
        if self.scan.as_deref() != Some(request) {
            return false;
        }
        self.scan = None;
        if self.testing {
            return true;
        }
        match result {
            Err(error) => self.endpoint_error = Some(error),
            Ok(mut items) => {
                self.endpoint_error = None;
                let field = if self.form["type"] == "serial" {
                    "portName"
                } else {
                    "alias"
                };
                items.retain(|item| item[field].as_str().is_some_and(|s| !s.is_empty()));
                items.sort_by(|a, b| {
                    crate::manager::natural_order(
                        a[field].as_str().unwrap(),
                        b[field].as_str().unwrap(),
                    )
                });
                if self.endpoints != items || self.endpoint_version.is_empty() {
                    self.endpoint_version = storage::new_id("endpoints");
                    self.endpoints = items;
                }
            }
        }
        true
    }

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

fn alias_matches(item: &Value, query: &str) -> bool {
    let query = query.trim().to_lowercase();
    query.is_empty()
        || ["alias", "hostname"].iter().any(|field| {
            item[*field]
                .as_str()
                .is_some_and(|s| s.to_lowercase().contains(&query))
        })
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
                        Button::new("scan-devices")
                            .small()
                            .label(tr(self.zh, "刷新", "Refresh"))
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
mod tests {
    use super::alias_matches;
    #[test]
    fn aliases_match_name_or_resolved_host_without_losing_original_index() {
        let host = serde_json::json!({"alias":"Beta","hostname":"node.example.test"});
        assert!(alias_matches(&host, "  BE "));
        assert!(alias_matches(&host, "example"));
        assert!(!alias_matches(&host, "other"));
    }
}
