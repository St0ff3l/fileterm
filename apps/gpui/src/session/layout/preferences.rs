use super::{Divider, PanelSize, Workspace};
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};
use gpui_kit::Context;
use serde_json::{Value, json};

const KEY: &str = "ui.file-panel-preferences.v1";
const TARGETS: [&str; 4] = [
    "disk-header",
    "system-title",
    "process-tabs",
    "network-panel",
];

impl PanelSize {
    fn decode(entry: &Value) -> Self {
        let Some(percent) = entry["ratio"].as_f64() else {
            return Self::default();
        };
        let anchor = match &entry["anchor"] {
            Value::Bool(true) => Some(0),
            value => TARGETS.iter().position(|name| value == *name),
        };
        Self {
            ratio: Some(if percent <= 0. {
                0.3
            } else {
                (percent.min(70.) / 100.) as f32
            }),
            anchor,
            collapsed: percent <= 0.,
        }
    }

    pub(super) fn encode(self) -> Value {
        let percent = if self.collapsed {
            0.
        } else {
            (self.ratio.unwrap_or(0.3) as f64 * 10000.).round() / 100.
        };
        let mut entry = json!({"ratio":percent});
        if let Some(i) = self.anchor.or(self.ratio.is_none().then_some(0)) {
            entry["anchor"] = TARGETS[i].into();
        }
        entry
    }
}

impl Workspace {
    fn remember_panels(&self) -> bool {
        self.store.preferences["filePanelRememberRatio"] != false
    }

    pub(crate) fn restore_panel_preferences(&mut self, cx: &mut Context<Self>) {
        match app_get_ui_state_item(self.store.app.clone(), KEY.into()) {
            Ok(raw) => {
                self.sessions.panel_preferences = Some(
                    raw.and_then(|s| serde_json::from_str(&s).ok())
                        .unwrap_or_default(),
                )
            }
            Err(e) => self.show_error(e.to_string(), cx),
        }
        let mut enabled = self.remember_panels();
        let mut active = self.sessions.active.clone();
        cx.observe_self(move |ws, _| {
            if active != ws.sessions.active {
                ws.sessions.dragging = None;
                active.clone_from(&ws.sessions.active);
            }
            if enabled != ws.remember_panels() {
                enabled = !enabled;
                ws.sessions.panels.clear();
                if matches!(ws.sessions.dragging, Some(Divider::Files { .. })) {
                    ws.sessions.dragging = None;
                }
            }
        })
        .detach();
    }

    fn panel_profile(&self, id: &str) -> Option<&str> {
        if !self.remember_panels() {
            return None;
        }
        self.sessions.tabs.iter().find(|t| t["id"] == id)?["profileId"]
            .as_str()
            .filter(|p| !p.is_empty())
    }

    pub(super) fn panel_size(&mut self, id: &str) -> PanelSize {
        if let Some(size) = self.sessions.panels.get(id) {
            return *size;
        }
        let size = self
            .panel_profile(id)
            .and_then(|p| self.sessions.panel_preferences.as_ref()?.get(p))
            .map(PanelSize::decode)
            .unwrap_or_default();
        self.sessions.panels.insert(id.to_owned(), size);
        size
    }

    pub(super) fn finish_divider(&mut self, cx: &mut Context<Self>) {
        if matches!(
            self.sessions.dragging.take(),
            Some(Divider::Files { moved: true })
        ) && let Some(id) = self.sessions.active.clone()
        {
            self.commit_panel(&id, cx);
        }
    }

    pub(super) fn commit_panel(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(profile) = self.panel_profile(id).map(str::to_owned) else {
            return;
        };
        let Some(size) = self.sessions.panels.get(id).copied() else {
            return;
        };
        let Some(saved) = &mut self.sessions.panel_preferences else {
            return;
        };
        saved.insert(profile.clone(), size.encode());
        for tab in &self.sessions.tabs {
            if tab["profileId"] == profile
                && let Some(other) = tab["id"].as_str()
                && other != id
            {
                self.sessions.panels.remove(other);
            }
        }
        if let Err(e) = app_set_ui_state_item(
            self.store.app.clone(),
            KEY.into(),
            serde_json::to_string(saved).expect("JSON panel preferences"),
        ) {
            self.show_error(e.to_string(), cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn legacy_and_named_anchors() {
        for (i, name) in TARGETS.iter().enumerate() {
            let size = PanelSize::decode(&json!({"ratio":90,"anchor":name}));
            assert_eq!(size.anchor, Some(i));
            assert_eq!(size.encode(), json!({"ratio":70.0,"anchor":name}));
        }
        assert_eq!(
            PanelSize::decode(&json!({"ratio":0,"anchor":true})).encode(),
            json!({"ratio":0.0,"anchor":"disk-header"})
        );
        assert_eq!(
            PanelSize::decode(&json!({"ratio":42.15,"anchor":false})).encode(),
            json!({"ratio":42.15})
        );
    }

    #[gpui_kit::test]
    fn file_panel_remembers_profile_only_when_enabled(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.tabs = vec![
                    json!({"id":"a","profileId":"p"}),
                    json!({"id":"b","profileId":"p"}),
                ];
                ws.sessions.active = Some("a".into());
                ws.panel_size("b");
                ws.sessions
                    .panels
                    .entry("a".into())
                    .or_default()
                    .resize(800., 320., false);
                ws.sessions.dragging = Some(Divider::Files { moved: false });
                ws.finish_divider(cx);
                assert!(
                    !ws.sessions
                        .panel_preferences
                        .as_ref()
                        .unwrap()
                        .contains_key("p")
                );
                ws.sessions.dragging = Some(Divider::Files { moved: true });
                ws.finish_divider(cx);
                assert_eq!(ws.panel_size("b").height(600., false), 240.);
                ws.store.preferences["filePanelRememberRatio"] = false.into();
                cx.notify();
            })
        });
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                assert_eq!(ws.panel_size("a").height(600., false), 180.);
                ws.toggle_files(cx);
                assert!(ws.panel_size("a").collapsed);
                let raw = app_get_ui_state_item(ws.store.app.clone(), KEY.into())
                    .unwrap()
                    .unwrap();
                assert_eq!(
                    serde_json::from_str::<Value>(&raw).unwrap(),
                    json!({"p":{"ratio":40.0}})
                );
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
