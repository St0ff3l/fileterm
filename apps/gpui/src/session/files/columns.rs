//! Renderer-compatible per-profile column state for file and monitor tables.
//! UI state commands are synchronous. Keep the original bytes to avoid replacing
//! malformed layouts or a newer resize committed by a second window.
use crate::Workspace;
use fileterm_lib::commands::{app_get_ui_state_item, app_set_ui_state_item};

fn encode(value: &str) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for b in value.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b) {
            out.push(char::from(b));
        } else {
            let _ = write!(out, "%{b:02X}");
        }
    }
    out
}

fn valid(values: &[f32], count: usize) -> bool {
    values.len() == count && values.iter().all(|v| (50.0..=10000.).contains(v))
}

pub(in crate::session) struct Columns {
    profile: String,
    key: String,
    count: usize,
    baseline: Option<Option<String>>,
    pub(in crate::session) handles: Vec<gpui_kit::FocusHandle>,
    pub(in crate::session) values: Option<Vec<f32>>,
}

impl Columns {
    pub(in crate::session) fn load(
        ws: &Workspace,
        profile: &str,
        table: &str,
        count: usize,
        cx: &gpui_kit::App,
    ) -> Self {
        let key = format!(
            "fileterm.column-widths.v1:{}:{}",
            encode(profile),
            encode(table)
        );
        let mut state = Self {
            profile: profile.into(),
            key,
            count,
            baseline: None,
            handles: (1..count)
                .map(|_| cx.focus_handle().tab_stop(true))
                .collect(),
            values: None,
        };
        if !state.enabled(&ws.store) {
            return state;
        }
        if let Ok(raw) = app_get_ui_state_item(ws.store.app.clone(), state.key.clone()) {
            if let Some(bytes) = raw.as_deref().filter(|s| !s.is_empty() && *s != "null") {
                let Ok(values) = serde_json::from_str::<Vec<f32>>(bytes) else {
                    return state;
                };
                if !valid(&values, count) {
                    return state;
                }
                state.values = Some(values);
            }
            state.baseline = Some(raw);
        }
        state
    }
    fn enabled(&self, store: &crate::Store) -> bool {
        !store.locked
            && !self.profile.is_empty()
            && store.preferences["filePanelRememberRatio"] != false
    }
    pub(in crate::session) fn resize(&mut self, widths: &[f32], column: usize, delta: f32) {
        if widths.len() != self.count || column >= self.count || !delta.is_finite() {
            return;
        }
        let mut values = widths.to_vec();
        values[column] += delta;
        self.values = Some(values.into_iter().map(|v| v.clamp(50., 10000.)).collect());
    }
    pub(in crate::session) fn commit(&mut self, store: &crate::Store, profile: &str) {
        if self.profile != profile
            || !self.enabled(store)
            || self
                .values
                .as_deref()
                .is_some_and(|v| !valid(v, self.count))
        {
            return;
        }
        let Some(old) = self.baseline.as_ref() else {
            return;
        };
        let app = store.app.clone();
        if app_get_ui_state_item(app.clone(), self.key.clone())
            .ok()
            .as_ref()
            != Some(old)
        {
            return;
        }
        let Ok(next) = serde_json::to_string(&self.values) else {
            return;
        };
        if app_set_ui_state_item(app, self.key.clone(), next.clone()).is_ok() {
            self.baseline = Some(Some(next));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[gpui_kit::test]
    fn per_profile_layout_ignores_malformed_stale_and_disabled_writes(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                let app = ws.store.app.clone();
                let id = "a/中文:% !'()~";
                let load = |ws: &Workspace| Columns::load(ws, id, "processes", 2, cx);
                let mut a = load(ws);
                let key = a.key.clone();
                assert_eq!(
                    key,
                    "fileterm.column-widths.v1:a%2F%E4%B8%AD%E6%96%87%3A%25%20!'()~:processes"
                );
                let mut stale = load(ws);
                a.values = Some(vec![50., 10000.]);
                a.commit(&ws.store, id);
                stale.values = Some(vec![80., 90.]);
                stale.commit(&ws.store, id);
                assert_eq!(load(ws).values, a.values);
                assert!(
                    Columns::load(ws, "other", "processes", 2, cx)
                        .values
                        .is_none()
                );
                ws.store.preferences["filePanelRememberRatio"] = false.into();
                assert!(load(ws).values.is_none());
                a.values = None;
                a.commit(&ws.store, id);
                ws.store.preferences["filePanelRememberRatio"] = true.into();
                assert_eq!(load(ws).values, Some(vec![50., 10000.]));
                for raw in ["[49,80]", "[10001,80]", "[55]", "[null,80]", "{future}"] {
                    app_set_ui_state_item(app.clone(), key.clone(), raw.into()).unwrap();
                    let mut invalid = load(ws);
                    assert!(invalid.values.is_none());
                    invalid.values = Some(vec![50., 90.]);
                    invalid.commit(&ws.store, id);
                    assert_eq!(
                        app_get_ui_state_item(app.clone(), key.clone())
                            .unwrap()
                            .as_deref(),
                        Some(raw)
                    );
                }
            })
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
