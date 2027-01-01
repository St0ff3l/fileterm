use super::*;

#[test]
#[ignore = "renders version control regions with Metal"]
fn mac_region_previews_versions() {
    render_regions(Some(versions));
}

struct VersionRegion {
    view: Entity<Workspace>,
    data: Value,
}

impl Render for VersionRegion {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.view.update(cx, |ws, cx| {
            div()
                .flex()
                .flex_col()
                .size_full()
                .font(crate::ui::ui_font(&ws.store.preferences))
                .text_size(crate::ui::text(13.))
                .line_height(crate::ui::text(20.))
                .text_color(ws.palette.text)
                .bg(ws.palette.bg)
                .child(ws.preview_version(&self.data, w, cx))
        })
    }
}

pub(super) fn versions(app: &mut HeadlessAppContext, view: &Entity<Workspace>, dir: &Path) {
    let scenes: Value = serde_json::from_str(include_str!("../version_regions.json")).unwrap();
    for (name, data) in scenes.as_object().unwrap() {
        let cli = data["cli"].as_str();
        if let Some(state) = cli {
            app.update(|cx| cx.set_global(crate::editor::svn_cli::Preview(state.into())));
        }
        let region = app
            .open_window(size(px(1280.), px(720.)), |w, cx| {
                let scene = cx.new(|_| VersionRegion {
                    view: view.clone(),
                    data: data.clone(),
                });
                cx.new(|cx| gpui_kit::base::Root::new(scene, w, cx))
            })
            .unwrap();
        app.simulate_window_scale_factor_change(region.into(), 1.25);
        app.run_until_parked();
        app.update_window(region.into(), |_, w, cx| {
            w.render_frame(cx);
            w.render_frame(cx);
            if let Some(state) = cli {
                w.find("svn-reconnect");
                w.find("svn-cli-installer");
                if !matches!(state, "manual" | "offer") {
                    w.click("svn-cli-install", cx);
                    park_mouse(w, cx);
                    w.render_frame(cx);
                    w.render_frame(cx);
                }
                assert_eq!(
                    w.try_find("svn-cli-install").is_some(),
                    !matches!(state, "ready" | "manual")
                );
                assert_eq!(w.try_find("svn-cli-error").is_some(), state == "failed");
                if state == "busy" {
                    assert_eq!(w.find("svn-cli-install").disabled(), Some(true));
                }
            } else {
                w.find("version-workspace");
                match name.as_str() {
                    "version-git-conflict" | "version-svn-conflict" => {
                        w.find("vc-conflict");
                        let git = name == "version-git-conflict";
                        w.hover("vc-file-false-src/conflict.ts", cx);
                        w.render_frame(cx);
                        assert_eq!(
                            w.try_find("vc-quick-revert-src/conflict.ts").is_some(),
                            !git
                        );
                        assert_eq!(w.try_find("vc-quick-add-src/conflict.ts").is_some(), git);
                        assert_eq!(w.find("vc-commit").disabled(), Some(true));
                    }
                    "version-git-partial" => {
                        w.click("vc-check-false-false-src/settings.ts", cx);
                        park_mouse(w, cx);
                        w.render_frame(cx);
                        w.find("selection-dash");
                    }
                    "version-git-expanded" => {
                        w.click("vc-log-7261afb", cx);
                        park_mouse(w, cx);
                        w.render_frame(cx);
                        w.find("vc-copy-7261afb");
                    }
                    _ => {}
                }
            }
            capture(dir, name, w, cx);
            if cli == Some("failed") {
                cx.set_global(crate::editor::svn_cli::Preview("ready".into()));
                w.click("svn-cli-install", cx);
                w.render_frame(cx);
                w.render_frame(cx);
                assert!(w.try_find("svn-cli-error").is_none());
                assert!(w.try_find("svn-cli-install").is_none());
                w.find("svn-reconnect");
            }
            w.remove_window();
        })
        .unwrap();
        if cli.is_some() {
            app.update(|cx| cx.remove_global::<crate::editor::svn_cli::Preview>());
        }
    }
}
