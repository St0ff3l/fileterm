use super::{controls::*, *};
use crate::ui::unit;
use fileterm_lib::services::fonts::{self, ImportedFont};
use gpui_kit::component::{Disableable, WindowExt, button::ButtonVariant};
use std::borrow::Cow;

#[derive(Default)]
pub(super) struct Fonts {
    revision: u64,
    entries: Vec<ImportedFont>,
    busy: bool,
    error: Option<String>,
    sf_mono: bool,
}
fn reset_family(config: &mut Value, family: &str) -> bool {
    let mut changed = false;
    for key in ["ui", "code"] {
        if config["theme"]["fonts"][key] == family {
            config["theme"]["fonts"][key] = Value::Null;
            changed = true;
        }
    }
    changed
}
fn removed_family(prefs: &Value, family: &str, remaining: &[ImportedFont]) -> Option<Value> {
    if remaining.iter().any(|f| f.family == family) {
        return None;
    }
    let mut config = prefs["themeConfig"].clone();
    let mut changed = reset_family(&mut config, family);
    let mut saved = prefs["customThemes"].clone();
    for theme in saved.as_array_mut().into_iter().flatten() {
        changed |= reset_family(&mut theme["config"], family);
        for mode in ["dark", "light"] {
            if theme["variants"][mode].is_object() {
                changed |= reset_family(&mut theme["variants"][mode], family);
            }
        }
    }
    changed.then(|| json!({"theme":prefs["theme"],"themeConfig":config,"customThemes":saved}))
}

impl Workspace {
    pub(crate) fn load_fonts(&mut self, cx: &mut Context<Self>) {
        if self.store.locked || self.settings.fonts.busy {
            return;
        }
        let app = self.store.app.clone();
        self.settings.fonts.revision += 1;
        let revision = self.settings.fonts.revision;
        self.settings.fonts.busy = true;
        self.settings.fonts.error = None;
        let old = self
            .settings
            .fonts
            .entries
            .iter()
            .map(|f| f.id.clone())
            .collect::<Vec<_>>();
        let executor = cx.background_executor().clone();
        cx.spawn(async move |view, cx| {
            let handle = app.clone();
            let result = executor
                .spawn(async move { fonts::list(&handle) })
                .await
                .map_err(|e| e.to_string());
            let mut error = None;
            if let Ok(entries) = &result {
                // Load one face at a time, without materializing a base64 data URL.
                for font in entries.iter().filter(|f| !old.contains(&f.id)) {
                    let handle = app.clone();
                    let id = font.id.clone();
                    let data = executor
                        .spawn(async move { fonts::read_font(&handle, &id) })
                        .await
                        .map_err(|e| e.to_string());
                    match data {
                        Ok(Some(data)) => {
                            if view
                                .update(cx, |ws, cx| {
                                    if ws.store.locked || ws.settings.fonts.revision != revision {
                                        return;
                                    }
                                    if let Err(e) =
                                        cx.text_system().add_fonts(vec![Cow::Owned(data.bytes)])
                                    {
                                        error = Some(e.to_string());
                                    }
                                })
                                .is_err()
                            {
                                return;
                            }
                        }
                        Ok(None) => {}
                        Err(e) => error = Some(e),
                    }
                }
            }
            let _ = view.update(cx, |ws, cx| {
                if ws.settings.fonts.revision != revision {
                    return;
                }
                let state = &mut ws.settings.fonts;
                state.busy = false;
                if ws.store.locked {
                    return;
                }
                match result {
                    Ok(entries) => {
                        state.entries = entries;
                        state.error = error;
                    }
                    Err(e) => state.error = Some(e),
                }
                state.sf_mono = cfg!(target_os = "macos")
                    || cx
                        .text_system()
                        .all_font_names()
                        .iter()
                        .any(|name| name == "SF Mono" || name == "SFMono-Regular");
                cx.notify();
            });
        })
        .detach();
    }
    fn import_font(&mut self, cx: &mut Context<Self>) {
        if self.store.locked
            || self.settings.tab != "interface"
            || self.settings.fonts.busy
            || cfg!(test)
        {
            return;
        }
        let generation = self.settings.generation;
        let picker = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(tr(self.zh, "导入字体", "Import font").into()),
        });
        self.settings.fonts.busy = true;
        cx.notify();
        cx.spawn(async move |view, cx| {
            let result = picker.await;
            let job = view.update(cx, |ws, cx| {
                ws.settings.fonts.busy = false;
                cx.notify();
                if !ws.settings_current(generation) {
                    return None;
                }
                let path = match result {
                    Ok(Ok(Some(paths))) => paths.into_iter().next()?,
                    Ok(Err(e)) => {
                        ws.settings.fonts.error = Some(e.to_string());
                        return None;
                    }
                    _ => return None,
                };
                let app = ws.store.app.clone();
                ws.settings.fonts.busy = true;
                Some(
                    ws.store
                        .runtime
                        .spawn_blocking(move || fonts::import_from_path(&app, path)),
                )
            });
            let Ok(Some(job)) = job else { return };
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                ws.settings.fonts.busy = false;
                if ws.store.locked {
                    return;
                }
                match result {
                    Ok(_) => ws.load_fonts(cx),
                    Err(e) if ws.settings_current(generation) => ws.settings.fonts.error = Some(e),
                    Err(_) => {}
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn delete_font(&self, font: ImportedFont, w: &mut Window, cx: &mut Context<Self>) {
        let zh = self.zh;
        let owner = cx.weak_entity();
        let generation = self.settings.generation;
        let revision = self.settings.fonts.revision;
        w.open_alert_dialog(cx, move |dialog, _, cx| {
            let owner = owner.clone();
            let font = font.clone();
            let message = if zh {
                format!(
                    "确定要删除字体“{}”吗？删除该字体族的最后一个字重后，相关主题会恢复默认字体。",
                    font.family
                )
            } else {
                format!(
                    "Delete {}? Themes return to the default font when the last weight is removed.",
                    font.family
                )
            };
            crate::ui::confirm::action(dialog, cx, tr(zh, "删除字体", "Delete font"), Some(message))
                .ok_text(tr(zh, "删除", "Delete"))
                .cancel_text(tr(zh, "取消", "Cancel"))
                .ok_variant(ButtonVariant::Danger)
                .on_ok(move |_, w, cx| {
                    let _ = owner.update(cx, |ws, cx| {
                        ws.remove_font(&font, generation, revision, w, cx)
                    });
                    true
                })
        });
    }
    fn remove_font(
        &mut self,
        font: &ImportedFont,
        generation: u64,
        revision: u64,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if !self.settings_current(generation)
            || self.settings.tab != "interface"
            || self.settings.fonts.busy
            || self.settings.fonts.revision != revision
            || !self
                .settings
                .fonts
                .entries
                .iter()
                .any(|f| f.id == font.id && f.content_hash == font.content_hash)
        {
            return;
        }
        let app = self.store.app.clone();
        let result = fonts::list(&app).and_then(|items| {
            if !items
                .iter()
                .any(|f| f.id == font.id && f.content_hash == font.content_hash)
            {
                return Ok(None);
            }
            if !commands::app_delete_imported_font(app.clone(), font.id.clone())? {
                return Ok(None);
            }
            fonts::list(&app).map(Some)
        });
        let state = &mut self.settings.fonts;
        match result {
            Ok(Some(entries)) => {
                state.entries = entries;
                state.revision += 1;
                state.error = None;
                if let Some(next) =
                    removed_family(&self.store.preferences, &font.family, &state.entries)
                {
                    self.set_preference(next, w, cx);
                }
            }
            Ok(None) => {
                state.error = Some(
                    tr(
                        self.zh,
                        "字体已变更，请重新加载。",
                        "The font has changed. Reload the list.",
                    )
                    .into(),
                )
            }
            Err(e) => state.error = Some(e.to_string()),
        }
        cx.notify();
    }
    pub(super) fn font_controls(&self, cx: &Context<Self>) -> Div {
        let (p, zh) = (self.palette, self.zh);
        let state = &self.settings.fonts;
        let system = tr(zh, "系统默认", "System default");
        let field = |key: &'static str, title: &'static str| {
            let mut current = self.store.preferences["themeConfig"]["theme"]["fonts"][key].clone();
            let mut options = vec![(Value::Null, system.to_string())];
            let mut unavailable = vec![];
            if key == "ui" {
                if cfg!(target_os = "macos") {
                    options.push((json!("HarmonyOS Sans"), "HarmonyOS Sans".into()));
                } else {
                    options[0].1 = "HarmonyOS Sans".into();
                    if current == "HarmonyOS Sans" {
                        current = Value::Null;
                    }
                }
                if !cfg!(target_os = "macos") || current == "FileTerm.SystemUI." {
                    options.push((
                        json!("FileTerm.SystemUI."),
                        tr(zh, "系统字体", "System font").into(),
                    ));
                }
                options.push((json!("Inter"), "Inter".into()));
                if current == "SF Pro Text" {
                    options.push((current.clone(), "SF Pro Text".into()));
                    unavailable.push(current.clone());
                }
                options.push((json!("Noto Sans SC"), "Noto Sans SC".into()));
            } else {
                options.push((json!("JetBrains Mono"), "JetBrains Mono".into()));
                if state.sf_mono {
                    options.push((json!("SF Mono"), "SF Mono".into()));
                }
                options.push((json!("Cascadia Code"), "Cascadia Code".into()));
            }
            for f in &state.entries {
                if (key != "ui" || f.family != "HarmonyOS Sans")
                    && !options.iter().any(|(v, _)| v == &f.family)
                {
                    options.push((json!(f.family), f.family.clone()));
                }
            }
            if !current.is_null() && !options.iter().any(|(v, _)| v == &current) {
                let missing = tr(zh, "不可用", "Unavailable");
                options.push((
                    current.clone(),
                    format!("{} · {missing}", current.as_str().unwrap_or("-")),
                ));
                unavailable.push(current.clone());
            }
            let epoch = self.settings.theme_epoch;
            field_label(p, title).child(
                select(key, current, options, p, cx, move |ws, value, w, cx| {
                    if ws.settings.theme_epoch != epoch
                        || ws.store.locked
                        || ws.settings.tab != "interface"
                    {
                        return;
                    }
                    let mut config = ws.store.preferences["themeConfig"].clone();
                    config["theme"]["fonts"][key] = value;
                    ws.set_preference(
                        json!({"theme":ws.store.preferences["theme"],"themeConfig":config}),
                        w,
                        cx,
                    );
                })
                .unavailable(unavailable),
            )
        };
        let mut body = div()
            .flex()
            .flex_col()
            .gap(unit(12.))
            .child(
                line()
                    .child(field("ui", tr(zh, "界面字体", "UI font")))
                    .child(field("code", tr(zh, "代码字体", "Code font"))),
            )
            .child(
                line()
                    .child(
                        p.action_button("import-font")
                            .h(unit(36.))
                            .loading(state.busy)
                            .disabled(state.busy)
                            .label(tr(zh, "导入字体", "Import font"))
                            .on_click(cx.listener(|ws, _, _, cx| ws.import_font(cx))),
                    )
                    .child(hint(
                        p,
                        tr(
                            zh,
                            "导入后，在上方下拉框中选择界面或代码字体。",
                            "After import, select the UI or code font above.",
                        ),
                    )),
            )
            .children(
                state
                    .error
                    .clone()
                    .map(|e| div().text_color(p.danger).child(e)),
            );
        if !state.entries.is_empty() {
            body = body.child(format!(
                "{}  {}",
                tr(zh, "已导入字体", "Imported fonts"),
                state.entries.len()
            ));
        }
        for font in &state.entries {
            let font = font.clone();
            body =
                body.child(
                    line()
                        .child(div().flex_1().truncate().child(font.family.clone()))
                        .child(format!(
                            "{} · {}",
                            font.font_weight,
                            font.format.to_uppercase()
                        ))
                        .child(
                            p.icon_button(format!("delete-font-{}", font.id))
                                .ghost()
                                .disabled(state.busy)
                                .tooltip(tr(zh, "删除字体", "Delete font"))
                                .child(icon("material-delete", 14., p.danger))
                                .on_click(cx.listener(move |ws, _, w, cx| {
                                    ws.delete_font(font.clone(), w, cx)
                                })),
                        ),
                );
        }
        body
    }
}

#[cfg(test)]
mod tests {
    use fileterm_lib::services::fonts;
    use serde_json::json;
    #[test]
    fn imported_font_bytes_match_the_bundled_face() {
        let (store, root) = crate::visual::fixture();
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../src/renderer/assets/fonts/text/jetbrains-mono/JetBrainsMono-400.ttf");
        let font = fonts::import_from_path(&store.app, path.clone()).unwrap();
        assert_eq!(fonts::list(&store.app).unwrap().len(), 1);
        let data = fonts::read_font(&store.app, &font.id).unwrap().unwrap();
        assert_eq!(data.bytes, std::fs::read(path).unwrap());
        assert!(
            fonts::data_url(&store.app, &font.id)
                .unwrap()
                .unwrap()
                .starts_with("data:font/ttf;base64,")
        );
        let mut config = json!({"theme":{"fonts":{"ui":"Inter","code":font.family}}});
        assert!(super::reset_family(&mut config, &font.family));
        assert!(config["theme"]["fonts"]["code"].is_null());
        assert_eq!(config["theme"]["fonts"]["ui"], "Inter");
        assert!(fonts::delete(&store.app, &font.id).unwrap());
        assert!(fonts::read_font(&store.app, &font.id).unwrap().is_none());
        drop(store);
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn deleting_last_import_requires_current_consent_and_repairs_all_variants(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use gpui_kit::{component::WindowExt, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.run_until_parked();
        cx.update(|w,cx|{
            let font=view.update(cx,|ws,cx|{
                ws.navigate(crate::Page::Settings,cx);
                let path=std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../src/renderer/assets/fonts/text/jetbrains-mono/JetBrainsMono-400.ttf");
                let font=fonts::import_from_path(&ws.store.app,path).unwrap();
                ws.settings.fonts.entries=vec![font.clone()];
                ws.settings.fonts.busy=false;
                let mut config=ws.store.preferences["themeConfig"].clone();
                config["theme"]["fonts"]["code"]=json!(font.family);
                let mut light=config.clone();light["variant"]="light".into();
                let saved=json!([{"id":"custom-test","name":"Fixture","config":config,
                    "variants":{"dark":config,"light":light}}]);
                ws.set_preference(json!({"theme":ws.store.preferences["theme"],"themeConfig":config,"customThemes":saved}),w,cx);
                assert!(super::removed_family(&ws.store.preferences,&font.family,std::slice::from_ref(&font)).is_none());
                ws.delete_font(font.clone(),w,cx);
                font
            });
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel",cx);
            view.update(cx,|ws,cx|{
                let rev=ws.settings.fonts.revision;
                let generation=ws.settings.generation;
                ws.remove_font(&font,generation+1,rev,w,cx);
                ws.remove_font(&font,generation,rev+1,w,cx);
                ws.settings.fonts.busy=true;
                ws.remove_font(&font,generation,rev,w,cx);
                assert_eq!(fonts::list(&ws.store.app).unwrap().len(),1);
                ws.settings.fonts.busy=false;
                ws.remove_font(&font,generation,rev,w,cx);
                assert!(fonts::list(&ws.store.app).unwrap().is_empty());
                let prefs=json!(fileterm_lib::commands::app_get_ui_preferences(ws.store.app.clone()).unwrap());
                let saved=&prefs["customThemes"][0];
                assert_eq!(saved["name"],"Fixture");
                for config in [&prefs["themeConfig"],&saved["config"],&saved["variants"]["light"],&saved["variants"]["dark"]]{
                    assert!(config["theme"]["fonts"]["code"].is_null());
                }
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
