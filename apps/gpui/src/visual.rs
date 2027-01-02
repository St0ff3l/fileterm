#[cfg(windows)]
mod dialogs;
#[cfg(target_os = "macos")]
pub(crate) mod region_previews;
#[cfg(windows)]
pub(crate) struct PreviewDialogs;
#[cfg(windows)]
impl gpui_kit::Global for PreviewDialogs {}
#[cfg(target_os = "linux")]
mod linux_fonts;
#[cfg(target_os = "linux")]
mod linux_frames;
#[cfg(any(windows, target_os = "linux"))]
mod surfaces;
use crate::{Page, Store, Workspace};
use fileterm_lib::{
    runtime::{AppHandle, StandaloneRuntime},
    storage,
};
use gpui_kit::{App, AppContext, Window, px, size, test::TestWindowExt};
use serde_json::json;
use std::path::PathBuf;

pub(crate) fn repeat_escape(w: &mut Window, cx: &mut App) {
    w.dispatch_event(
        gpui_kit::PlatformInput::KeyDown(gpui_kit::KeyDownEvent {
            keystroke: gpui_kit::Keystroke::parse("escape").unwrap(),
            is_held: true,
            prefer_character_input: false,
        }),
        cx,
    );
}

pub(crate) fn fixture() -> (Store, PathBuf) {
    assert!(storage::portable_config_directory().is_none());
    let root = std::env::temp_dir().join(storage::new_id("gpui-workspace"));
    let mut store = Store::from_app(AppHandle::from_web(StandaloneRuntime::new(
        root.clone(),
        root.clone(),
        root.clone(),
    )))
    .unwrap();
    store.preferences["locale"] = "zhCN".into();
    store.save_folder(None, "开发环境").unwrap();
    for (kind, name, port, group) in [
        ("ftp", "镜像站", 21, "默认"),
        ("telnet", "测试设备", 23, "默认"),
        ("ssh", "开发主机", 22, "开发环境"),
    ] {
        store
            .save_profile(
                None,
                json!({"type":kind,"host":format!("{kind}.example.test"),"port":port,
            "name":name,"group":group,"remotePath":"/","username":"demo","authType":"password"}),
            )
            .unwrap();
    }
    store.profiles[0]["lastUsedAt"] = 123.into();
    (store, root)
}

fn assert_home(w: &mut Window, cx: &mut App) {
    w.render_frame(cx);
    let new = w.find("overview-new").bounds();
    let manager = w.find("overview-connections").bounds();
    assert_eq!(new.size.height, px(44.));
    assert_eq!(new.origin.y, manager.origin.y);
    assert!(new.right() < manager.left());
    assert!(manager.right() < w.viewport_size().width);
}

pub(crate) fn open_workspace(
    cx: &mut gpui_kit::TestAppContext,
) -> (
    gpui_kit::Entity<Workspace>,
    &mut gpui_kit::VisualTestContext,
    PathBuf,
) {
    let (store, root) = fixture();
    let (view, cx) = workspace_with_store(cx, store);
    (view, cx, root)
}

fn workspace_with_store(
    cx: &mut gpui_kit::TestAppContext,
    mut store: Store,
) -> (
    gpui_kit::Entity<Workspace>,
    &mut gpui_kit::VisualTestContext,
) {
    // Tokio must only wake GPUI's deterministic scheduler on the test thread.
    store.runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap();
    cx.update(gpui_kit::init);
    let mut workspace = None;
    let (_, cx) = cx.add_window_view(|w, cx| {
        let view = cx.new(|cx| {
            let mut workspace = Workspace::new(store, w, cx);
            workspace.embedded_editor = true;
            workspace
        });
        workspace = Some(view.clone());
        gpui_kit::base::Root::new(view, w, cx)
    });
    cx.simulate_accessibility_activation();
    (workspace.unwrap(), cx)
}

pub(crate) fn key_phase(
    w: &mut gpui_kit::Window,
    cx: &mut gpui_kit::App,
    key: &'static str,
    pressed: bool,
) {
    use gpui_kit::{KeyDownEvent, KeyUpEvent, Keystroke, PlatformInput};
    let keystroke = Keystroke::parse(key).unwrap();
    let event = if pressed {
        PlatformInput::KeyDown(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        })
    } else {
        PlatformInput::KeyUp(KeyUpEvent { keystroke })
    };
    w.dispatch_event(event, cx);
    w.render_frame(cx);
}

// Drive both queues until the command has also delivered its result to the view.
pub(crate) fn run_until(
    view: &gpui_kit::Entity<Workspace>,
    cx: &mut gpui_kit::VisualTestContext,
    timeout: std::time::Duration,
    mut done: impl FnMut(&mut Window, &mut App) -> bool,
) {
    let start = std::time::Instant::now();
    loop {
        cx.update(|_, cx| {
            view.read(cx)
                .store
                .runtime
                .block_on(tokio::task::yield_now())
        });
        cx.run_until_parked();
        if cx.update(&mut done) {
            return;
        }
        assert!(start.elapsed() < timeout, "workspace command timed out");
    }
}

pub(crate) fn connected_workspace(
    view: &gpui_kit::Entity<Workspace>,
    w: &mut Window,
    cx: &mut App,
) {
    view.update(cx, |ws, cx| {
        let snapshot: serde_json::Value =
            serde_json::from_str(include_str!("session/fixture.json")).unwrap();
        ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
        ws.sessions.apply(snapshot, cx);
        ws.sessions.active = Some("terminal-demo".into());
        ws.sessions.focus.focus(w, cx);
    });
    w.render_frame(cx);
}

#[cfg(windows)]
#[test]
fn windows_chinese_glyphs_preserve_intermediate_coverage() {
    use gpui_kit::{FontRun, FontWeight, PlatformTextSystem, RenderGlyphParams};
    use std::borrow::Cow;
    let system = gpui_platform_windows::isolated_text_system().unwrap();
    system
        .add_fonts(include!(concat!(env!("OUT_DIR"), "/fonts.rs")))
        .unwrap();
    let corrected = [[230; 3], [136; 3], [26; 3]].map(gpui_platform_windows::grayscale_alpha_table);
    for (sample, size, weight, density_range) in [
        (
            "外观与布局锁定界面缩放",
            13.,
            FontWeight::MEDIUM,
            0.32..0.40,
        ),
        ("外观与布局", 11. * 0.8, FontWeight::MEDIUM, 0.32..0.40),
        ("外观与布局", 13. * 0.8, FontWeight::MEDIUM, 0.32..0.40),
        ("外观与布局", 11., FontWeight::MEDIUM, 0.32..0.40),
        ("外观与布局", 12., FontWeight::MEDIUM, 0.32..0.40),
        // Sidebar text should sit between the original thin mask and the next heavier face.
        ("外观与布局", 13.5, FontWeight::MEDIUM, 0.342..0.373),
        ("终端字重回看行数", 13., FontWeight::NORMAL, 0.29..0.36),
        ("回看与鼠标操作", 13., FontWeight::SEMIBOLD, 0.38..0.45),
        ("锁定界面缩放", 13., FontWeight::BOLD, 0.44..0.51),
    ] {
        let mut font = crate::ui::ui_font(&json!({}));
        if weight == FontWeight::NORMAL {
            font.fallbacks = None;
        }
        font.weight = weight;
        let font_id = system.font_id(&font).unwrap();
        // Exercise the same mixed-script shaping path as a real settings row.
        let line = format!("FileTerm {sample} 100%");
        let layout = system.layout_line(
            &line,
            px(size),
            &[FontRun {
                font_id,
                len: line.len(),
            }],
        );
        let mut sc = font.clone();
        sc.family = "HarmonyOS Sans SC".into();
        sc.fallbacks = None;
        let sc_id = system.font_id(&sc).unwrap();
        assert_eq!(layout.runs[0].font_id, font_id);
        let glyphs: Vec<_> = layout
            .runs
            .iter()
            .flat_map(|run| run.glyphs.iter().map(move |g| (run.font_id, g)))
            .filter(|(_, g)| line.as_bytes()[g.index] != b' ')
            .collect();
        assert_eq!(glyphs.len(), sample.chars().count() + "FileTerm100%".len());
        for scale_factor in [1., 1.2, 1.25, 1.5, 1.75, 2.] {
            for x in 0..4 {
                let mut coverage = 0u32;
                let mut hard_edges = 0;
                let mut edges = 0;
                let mut ink = 0;
                let mut intermediate = 0;
                let mut shaded = [0usize; 3];
                let mut latin_ink = 0;
                let mut latin_midtones = 0;
                for ((actual, glyph), ch) in glyphs.iter().zip(line.chars().filter(|c| *c != ' ')) {
                    let expected = if ch.is_ascii() { font_id } else { sc_id };
                    assert_eq!(glyph.id, system.glyph_for_char(expected, ch).unwrap());
                    assert_eq!(*actual == font_id, ch.is_ascii());
                    let params = RenderGlyphParams {
                        font_id: *actual,
                        glyph_id: glyph.id,
                        font_size: px(size),
                        subpixel_variant: gpui_kit::point(x, 0),
                        scale_factor,
                        is_emoji: false,
                        subpixel_rendering: false,
                        dilation: 0,
                    };
                    let bounds = system.glyph_raster_bounds(&params).unwrap();
                    let (_, mask) = system.rasterize_glyph(&params, bounds).unwrap();
                    if ch.is_ascii() {
                        for alpha in mask {
                            latin_ink += usize::from(alpha > 10);
                            latin_midtones += usize::from((36..220).contains(&alpha));
                        }
                        continue;
                    }
                    let width = bounds.size.width.0 as usize;
                    for (i, alpha) in mask.iter().enumerate() {
                        let delta = alpha.abs_diff(if i < width { 0 } else { mask[i - width] });
                        edges += usize::from(delta > 36);
                        hard_edges += usize::from(delta > 215);
                    }
                    for alpha in mask {
                        for (n, table) in shaded.iter_mut().zip(&corrected) {
                            *n += usize::from((36..220).contains(&table[alpha as usize]));
                        }
                        coverage += u32::from(alpha);
                        ink += usize::from(alpha > 10);
                        intermediate += usize::from((36..220).contains(&alpha));
                    }
                }
                assert!(
                    latin_midtones * 5 > latin_ink,
                    "size={size}, scale={scale_factor}, x={x}, Latin={latin_midtones}/{latin_ink}"
                );
                for n in shaded {
                    assert!(n * 5 > ink, "{sample} {scale_factor} shaded={n}/{ink}");
                }
                // Density should stay stable for each weight as device scale changes.
                let density = coverage as f32
                    / (255. * sample.chars().count() as f32 * (size * scale_factor).powi(2));
                assert!(
                    density_range.contains(&density),
                    "sample={sample}, scale={scale_factor}, x={x}, density={density}"
                );
                // Measure vertical edges independently of the solid interior of bold glyphs.
                assert!(
                    hard_edges * 5 < edges,
                    "sample={sample}, scale={scale_factor}, x={x}, hard={hard_edges}/{edges}"
                );
                // At 125% the default one-axis masks have ~33% midtones vs ~60% symmetric.
                assert!(
                    weight != FontWeight::MEDIUM
                        || scale_factor > 1.5
                        || intermediate * 100 > ink * 45,
                    "size={size}, scale={scale_factor}, x={x}, intermediate={intermediate}/{ink}"
                );
            }
        }
    }
}

#[cfg(windows)]
#[test]
fn windows_harmony_localized_family_preserves_antialiasing() {
    use gpui_kit::{PlatformTextSystem, RenderGlyphParams};
    use std::borrow::Cow;
    let system = gpui_platform_windows::isolated_text_system().unwrap();
    system
        .add_fonts(include!(concat!(env!("OUT_DIR"), "/fonts.rs")))
        .unwrap();
    for ch in "外观与布局".chars() {
        for scale_factor in [1., 1.25, 1.5, 2.] {
            let raster = |family| {
                let font_id = system.font_id(&gpui_kit::font(family)).unwrap();
                let params = RenderGlyphParams {
                    font_id,
                    glyph_id: system.glyph_for_char(font_id, ch).unwrap(),
                    font_size: px(13.),
                    subpixel_variant: Default::default(),
                    scale_factor,
                    is_emoji: false,
                    subpixel_rendering: false,
                    dilation: 0,
                };
                let bounds = system.glyph_raster_bounds(&params).unwrap();
                (bounds, system.rasterize_glyph(&params, bounds).unwrap().1)
            };
            assert!(
                raster("HarmonyOS Sans SC") == raster("鸿蒙黑体"),
                "{ch} at {scale_factor}"
            );
        }
    }
}

#[cfg(windows)]
#[test]
fn windows_mixed_font_fallbacks_follow_each_run() {
    use gpui_kit::{FontRun, PlatformTextSystem};
    use std::borrow::Cow;
    let system = gpui_platform_windows::isolated_text_system().unwrap();
    system
        .add_fonts(include!(concat!(env!("OUT_DIR"), "/fonts.rs")))
        .unwrap();
    let ui = system.font_id(&crate::ui::ui_font(&json!({}))).unwrap();
    let code = system
        .font_id(&crate::ui::code_font("JetBrains Mono".into()))
        .unwrap();
    let expected = ["HarmonyOS Sans SC", "Noto Sans SC"].map(|name| {
        let id = system.font_id(&gpui_kit::font(name)).unwrap();
        system.glyph_for_char(id, '界').unwrap()
    });
    assert_ne!(expected[0], expected[1]);
    for (ids, want) in [
        ([ui, code], expected),
        ([code, ui], [expected[1], expected[0]]),
    ] {
        let runs = ids.map(|font_id| FontRun {
            font_id,
            len: "a界".len(),
        });
        let layout = system.layout_line("a界a界", px(13.), &runs);
        let actual: Vec<_> = layout
            .runs
            .iter()
            .flat_map(|run| &run.glyphs)
            .filter(|glyph| glyph.index % "a界".len() != 0)
            .map(|glyph| glyph.id)
            .collect();
        assert_eq!(actual, want);
    }
}

#[cfg(windows)]
#[test]
fn windows_respects_explicit_chinese_fallback() {
    use gpui_kit::{FontRun, PlatformTextSystem};
    use std::borrow::Cow;
    let system = gpui_platform_windows::isolated_text_system().unwrap();
    system
        .add_fonts(include!(concat!(env!("OUT_DIR"), "/fonts.rs")))
        .unwrap();
    let mut ui = gpui_kit::font("Segoe UI");
    ui.fallbacks = Some(gpui_kit::FontFallbacks::from_fonts(vec![
        "HarmonyOS Sans SC".into(),
    ]));
    let mut localized = ui.clone();
    localized.fallbacks = Some(gpui_kit::FontFallbacks::from_fonts(vec!["鸿蒙黑体".into()]));
    for (font, expected) in [
        (localized, "HarmonyOS Sans SC"),
        (ui, "HarmonyOS Sans SC"),
        (
            crate::ui::code_font("JetBrains Mono".into()),
            "Noto Sans SC",
        ),
        (crate::ui::code_font("Consolas".into()), "Noto Sans SC"),
    ] {
        let primary = &font.family;
        let sc = system.font_id(&gpui_kit::font(expected)).unwrap();
        let font_id = system.font_id(&font).unwrap();
        let text = "a终端字重";
        let layout = system.layout_line(
            text,
            px(13.),
            &[FontRun {
                font_id,
                len: text.len(),
            }],
        );
        let glyphs: Vec<_> = layout.runs.iter().flat_map(|run| &run.glyphs).collect();
        assert_eq!(glyphs.len(), text.chars().count());
        for (glyph, ch) in glyphs.iter().zip(text.chars()).skip(1) {
            assert_eq!(
                glyph.id,
                system.glyph_for_char(sc, ch).unwrap(),
                "{primary} {ch}"
            );
        }
    }
}

#[cfg(windows)]
#[gpui_kit::test]
fn windows_startup_uses_grayscale_text(cx: &mut gpui_kit::TestAppContext) {
    let (store, root) = fixture();
    cx.update(|cx| {
        crate::initialize(cx, &store);
        assert_eq!(
            cx.text_rendering_mode(),
            gpui_kit::TextRenderingMode::Grayscale
        );
    });
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn connected_workspace_restores_files_and_preserves_the_active_tab(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (view, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        connected_workspace(&view, w, cx);
        assert_eq!(w.find(("tab", 1usize)).selected(), Some(true));
        assert_eq!(w.find("file-panel-drawer-toggle").selected(), Some(false));
        let original = w.find("terminal-area").bounds();
        assert_eq!(original.left(), px(220.));
        w.click("file-panel-drawer-toggle", cx);
        assert!(w.find("terminal-area").bounds().size.height > original.size.height);
        assert_eq!(w.find("file-panel-drawer-toggle").selected(), Some(true));
        w.click("file-panel-drawer-toggle", cx);
        assert_eq!(w.find("terminal-area").bounds(), original);
        w.click("dock-history", cx);
        assert_eq!(w.find("dock-history").selected(), Some(true));
        w.click("dock-options", cx);
        assert_eq!(w.find("dock-history").selected(), Some(false));
        assert_eq!(w.find("dock-options").selected(), Some(true));
        assert_eq!(
            view.read(cx).sessions.active.as_deref(),
            Some("terminal-demo")
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn sidebar_rows_grow_with_text(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        for (percent, height) in [(150, 48.), (100, 40.), (80, 40.)] {
            workspace.update(cx, |s, cx| {
                s.store.preferences["uiFontScalePercent"] = percent.into();
                s.refresh_palette(w, cx);
                cx.notify();
            });
            w.render_frame(cx);
            let row = w.find("sidebar-material-dashboard").bounds();
            assert!(
                (row.size.height - px(height)).abs() <= px(1.),
                "{percent}: {row:?}"
            );
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn version_control_replaces_home_but_keeps_the_server_rail(cx: &mut gpui_kit::TestAppContext) {
    let (view, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1280.), px(820.)));
    cx.update(|w, cx| {
        w.render_frame(cx);
        let version = w.find("sidebar-app-svn").bounds();
        assert!(w.find("sidebar-app-transfer").bounds().bottom() < version.top());
        assert!(version.bottom() < w.find("sidebar-material-settings").bounds().top());
        w.click("sidebar-app-svn", cx);
        w.render_frame(cx);
        assert!(w.try_find("nav").is_none());
        assert_eq!(w.find("version-workspace").bounds().left(), px(0.));
        view.update(cx, |ws, cx| {
            ws.store.preferences["workspaceMode"] = "server-management".into();
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(w.find("sidebar-app-svn").selected(), Some(true));
        assert!(w.find("version-workspace").bounds().left() >= w.find("nav").bounds().right());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn navigate_to_connections(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        assert_home(w, cx);
        let home = w.find("sidebar-material-dashboard");
        assert_eq!(home.selected(), Some(true));
        assert_eq!(home.bounds().size, size(px(187.), px(40.)));
        assert_eq!(
            w.find(("tab", 0usize)).bounds().size,
            size(
                px(132.),
                px(if workspace.read(cx).palette.dark {
                    48.
                } else {
                    47.
                })
            )
        );
        w.click("overview-connections", cx);
        assert_eq!(w.find("sidebar-material-dashboard").selected(), Some(false));
        assert_eq!(
            w.find("sidebar-material-settings_ethernet").selected(),
            Some(true)
        );
        assert_eq!(workspace.read(cx).page, Page::Connections);
        assert_eq!(workspace.read(cx).store.profiles.len(), 3);
        workspace.update(cx, |s, cx| s.navigate(Page::Overview, cx));
        w.render_frame(cx);
        w.click("overview-new", cx);
        assert!(workspace.read(cx).editor.is_some());
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn workspace_tool_labels_follow_their_actions(cx: &mut gpui_kit::TestAppContext) {
    let (ws, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        w.render_frame(cx);
        assert_eq!(w.find("open_in_full").label(), Some("放大工作区"));
        w.click("open_in_full", cx);
        w.render_frame(cx);
        assert_eq!(w.find("close_fullscreen").label(), Some("缩小工作区"));
        w.click("close_fullscreen", cx);
        connected_workspace(&ws, w, cx);
        assert_eq!(
            w.find("material-auto_awesome").label(),
            Some("打开 AI Copilot")
        );
        w.click("material-auto_awesome", cx);
        w.render_frame(cx);
        assert_eq!(
            w.find("material-auto_awesome").label(),
            Some("关闭 AI Copilot")
        );
        w.click("material-auto_awesome", cx);
        assert!(!ws.read(cx).sessions.copilot_open);
        ws.update(cx, |ws, cx| {
            ws.sessions.tabs[0]["sessionType"] = "local".into();
            ws.sessions.snapshot["tabs"][0]["sessionType"] = "local".into();
            cx.notify();
        });
        w.render_frame(cx);
        assert_eq!(ws.read(cx).session_sidebar_width(), 0.);
        w.click("app-server", cx);
        w.render_frame(cx);
        assert!(w.try_find("host-tools-handle").is_some());
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        w.click("app-server", cx);
        assert!(!ws.read(cx).sessions.host_tools_open);
        w.click("material-settings", cx);
    });
    cx.run_until_parked();
    cx.update(|w, cx| {
        let child = ws.read(cx).forms[0].handle.unwrap();
        assert_ne!(child, w.window_handle());
        w.click("material-settings", cx);
        assert_eq!(ws.read(cx).forms.len(), 1);
        child
            .update(cx, |_, w, cx| {
                w.render_frame(cx);
                w.click("settings-close", cx);
            })
            .unwrap();
        assert!(ws.read(cx).forms.is_empty());
        assert_eq!(
            ws.read(cx).sessions.active.as_deref(),
            Some("terminal-demo")
        );
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn independent_home_tabs(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        w.click("overview-connections", cx);
        w.render_frame(cx);
        let plus = w.find("app-plus");
        assert_eq!(plus.label(), Some("新标签页"));
        assert_eq!(plus.bounds().size, size(px(28.), px(28.)));
        assert_eq!(
            plus.bounds().left() - w.find(("tab", 0usize)).bounds().right(),
            px(6.)
        );
        w.click("app-plus", cx);
        assert_eq!(workspace.read(cx).page, Page::Overview);
        assert_eq!(workspace.read(cx).sessions.order.len(), 2);
        w.press("ctrl-shift-tab", cx);
        assert_eq!(workspace.read(cx).page, Page::Connections);
        w.press("ctrl-tab", cx);
        assert_eq!(workspace.read(cx).page, Page::Overview);
        w.press(
            if cfg!(target_os = "macos") {
                "cmd-w"
            } else {
                "ctrl-shift-w"
            },
            cx,
        );
        assert_eq!(workspace.read(cx).page, Page::Connections);
        assert_eq!(workspace.read(cx).sessions.order.len(), 1);
        w.render_frame(cx);
        let close = w.find(("close", 0usize)).bounds();
        assert_eq!(close.size, size(px(18.), px(18.)));
        assert_eq!(
            close.center().y,
            w.find(("tab", 0usize)).bounds().center().y
        );
        w.click(("close", 0usize), cx);
        assert_eq!(workspace.read(cx).page, Page::Overview);
        assert_eq!(workspace.read(cx).sessions.order.len(), 1);
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn theme_switch_preserves_file_icons_and_separate_ui_and_code_fonts(
    cx: &mut gpui_kit::TestAppContext,
) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.update(|w, cx| {
        for mode in ["dark", "light"] {
            workspace.update(cx, |ws, cx| {
                let mut patch = crate::ui::presets::patch(&ws.store.preferences, "fileterm", mode);
                if mode == "dark" {
                    assert_eq!(ws.store.preferences["fileIconTheme"], "fileterm");
                    patch["fileIconTheme"] = json!("jetbrains");
                    patch["themeConfig"]["theme"]["fonts"] =
                        json!({"ui": "HarmonyOS Sans", "code": "JetBrains Mono"});
                }
                ws.set_preference(patch, w, cx);
            });
            assert_home(w, cx);
            assert_eq!(workspace.read(cx).palette.dark, mode == "dark");
            assert!(workspace.read(cx).palette.jetbrains_icons);
            assert_eq!(
                workspace.read(cx).store.preferences["fileIconTheme"],
                "jetbrains"
            );
            assert_eq!(
                gpui_kit::component::Theme::global(cx).font_family.as_ref(),
                "HarmonyOS Sans"
            );
            assert_eq!(crate::ui::mono(cx).family.as_ref(), "JetBrains Mono");
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn scale_and_preference_changes(cx: &mut gpui_kit::TestAppContext) {
    let (workspace, cx, root) = open_workspace(cx);
    cx.simulate_resize(size(px(1024.), px(640.)));
    cx.update(|w, cx| {
        workspace.update(cx, |ws, cx| {
            ws.set_preference(
                json!({
                    "theme":"fileterm-light", "followSystemTheme":false, "locale":"enUS",
                    "compactTabBar":true, "maskConnectionAddresses":true
                }),
                w,
                cx,
            )
        });
        assert!(!workspace.read(cx).zh);
        assert!(!workspace.read(cx).palette.dark);
        let prefs =
            fileterm_lib::commands::app_get_ui_preferences(workspace.read(cx).store.app.clone())
                .unwrap();
        assert!(prefs.compact_tab_bar && prefs.mask_connection_addresses);
        for factor in [1., 1.25, 1.5] {
            w.set_scale_factor(factor);
            assert_home(w, cx);
            w.click("overview-connections", cx);
            let actions = w.find("manager-actions").bounds();
            assert!(actions.right() <= w.viewport_size().width);
            assert!(actions.bottom() <= w.viewport_size().height);
            workspace.update(cx, |s, cx| s.navigate(Page::Overview, cx));
        }
    });
    std::fs::remove_dir_all(root).unwrap();
}

#[cfg(any(windows, target_os = "linux"))]
const EDITOR_SECTIONS: [(&str, &str); 6] = [
    ("advanced", "editor-advanced-server"),
    ("files", "editor-files"),
    ("network", "editor-network-settings"),
    ("terminal", "editor-terminal"),
    ("reliability", "editor-reliability"),
    ("logs", "editor-logs"),
];

// Run on a desktop with GPU support. The fixture never reads the installed library.
#[cfg(target_os = "windows")]
#[test]
#[ignore = "requires a native Windows graphics session"]
fn native_frames() {
    let (store, root) = fixture();
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/frames");
    std::fs::create_dir_all(&dir).unwrap();
    gpui_kit::application()
        .with_assets(gpui_kit::assets::Assets)
        .run(move |cx| {
            let mut options = crate::initialize(cx, &store);
            options.show = false;
            options.focus = false;
            let opening = gpui_kit::open_window(options, cx, move |w, cx| {
                cx.new(|cx| Workspace::new(store, w, cx))
            });
            cx.spawn(async move |cx| {
                let (window, view) = opening.await.unwrap();
                let capture = |name: &str, w: &mut Window, cx: &mut App| {
                    w.render_frame(cx);
                    let image = w.render_to_image().unwrap();
                    image.save(dir.join(format!("{name}.png"))).unwrap();
                    // Sample solid fills away from glyphs and rounded corners. Expected
                    // RGBs come from the rendered FileTerm theme at rest.
                    let fill = |bounds: gpui_kit::Bounds<gpui_kit::Pixels>, expected: [u8; 3]| {
                        let at = |v| (f32::from(v) * w.scale_factor()).round() as u32;
                        let pixel =
                            image.get_pixel(at(bounds.left() + px(5.)), at(bounds.center().y));
                        // The floating menu casts a translucent shadow on the active dock button.
                        let tolerance = match name {
                            "session-history" | "session-options" => 2,
                            "transfers" | "transfers-busy" => 1, // alpha blend rounding
                            _ => 0,
                        };
                        assert!(pixel.0[..3].iter().zip(expected).all(|(a,b)|a.abs_diff(b)<=tolerance),
                            "{name} / {bounds:?}: {:?}, expected {expected:?}",pixel.0);
                    };
                    let check = |id: &'static str, expected: [u8;3]|fill(w.find(id).bounds(),expected);
                    match name {
                        "session" => {
                            check("file-tab-files",[42;3]);
                            check("file-tab-commands",[36;3]);
                            fill(w.find(("process-sort",1usize)).bounds(),[41,63,95]);
                            fill(w.find(("tab",1usize)).bounds(),[30;3]);
                        }
                        "session-selected" => {
                            fill(w.find(("process-sort",0usize)).bounds(),[41,63,95]);
                            let mut row = w.find(("remote-item",0usize)).bounds();
                            row.origin.x += px(132.);
                            fill(row,[58,61,66]);
                        }
                        "session-history" => check("dock-history",[56,58,64]),
                        "session-options" => check("dock-options",[55,58,65]),
                        "overview" => {
                            check("sidebar-material-dashboard", [48; 3]);
                            check("sidebar-material-settings_ethernet", [36; 3]);
                            check("overview-new", [231; 3]);
                        }
                        "connections" => {
                            check("sidebar-material-dashboard", [36; 3]);
                            check("sidebar-material-settings_ethernet", [48; 3]);
                            check("nav-", [42; 3]);
                        }
                        "editor" => {
                            check("editor-section-general", [42; 3]);
                            check("editor-protocol-ssh", [36; 3]);
                            check("editor-protocol-rdp", [21; 3]);
                            check("editor-target-server", [39, 107, 204]);
                            check("editor-target-network-device", [21; 3]);
                            check("editor-save", [39, 107, 204]);
                        }
                        "editor-network" => {
                            check("editor-target-server", [21; 3]);
                            check("editor-target-network-device", [39, 107, 204]);
                        }
                        "editor-rdp" => {
                            check("editor-protocol-ssh", [21; 3]);
                            check("editor-protocol-rdp", [36; 3]);
                            let tab = w.find("editor-protocol-rdp").bounds();
                            let at = |v| (f32::from(v) * w.scale_factor()).round() as u32;
                            let y = at(tab.center().y);
                            // The monitor glyph is left of the centered RDP text.
                            let x = at(tab.center().x);
                            assert!((x-at(px(26.))..x-at(px(12.))).any(|i| {
                                (y-at(px(6.))..y+at(px(6.))).any(|j| image.get_pixel(i,j)[0] > 150)
                            }), "missing RDP icon");
                            assert!((at(tab.left()-px(4.))..at(tab.left())).any(|i| {
                                let pixel = image.get_pixel(i,y);
                                pixel[2] > 180 && pixel[2] > pixel[0]
                            }), "missing keyboard focus outline");
                        }
                        // 55% primary fill over the dark workspace before display color management.
                        "transfers" => check("transfer-copy", [31, 68, 122]),
                        "transfers-busy" => check("transfer-copy", [35, 90, 167]),
                        "editor-advanced" => {
                            check("editor-section-general", [36; 3]);
                            check("editor-section-advanced", [42; 3]);
                        }
                        "editor-light" => {
                            check("editor-section-general", [239; 3]);
                            check("editor-protocol-ssh", [235, 235, 238]);
                            check("editor-protocol-rdp", [250; 3]);
                            check("editor-target-network-device", [22, 94, 194]);
                        }
                        "connections-light" => check("sidebar-material-settings_ethernet", [231, 231, 234]),
                        "overview-light" => check("sidebar-material-dashboard", [231, 231, 234]),
                        _ => {}
                    }
                };
                let settle = std::time::Duration::from_millis(220);
                let entrance = std::time::Duration::from_millis(720);
                window.update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    let fonts = cx.text_system();
                    for family in ["HarmonyOS Sans","HarmonyOS Sans SC"] {
                        let id = fonts.resolve_font(&gpui_kit::font(family));
                        assert_eq!(fonts.get_font_for_id(id).unwrap().family.as_ref(),family);
                    }
                }).unwrap();
                let (profiles, folders) = view.update(cx, |ws, _| (
                    std::mem::take(&mut ws.store.profiles), std::mem::take(&mut ws.store.folders)
                ));
                for (page, name) in [
                    (Page::Overview, "overview-empty"),
                    (Page::Connections, "connections-empty"),
                    (Page::Proxies, "proxies-empty"),
                    (Page::Commands, "commands"),
                    (Page::Keys, "keys"),
                    (Page::Background, "background"),
                    (Page::Records, "records"),
                    (Page::Transfers, "transfers"),
                    (Page::Settings, "settings"),
                ] {
                    view.update(cx, |ws, cx| ws.navigate(page, cx));
                    window.update(cx, |_, w, cx| w.render_frame(cx)).unwrap();
                    cx.background_executor().timer(entrance).await;
                    window.update(cx, |_, w, cx| {
                        assert_eq!(view.read(cx).page, page);
                        capture(name, w, cx);
                        if page == Page::Transfers {
                            view.update(cx, |ws, cx| ws.set_transfer_busy_fixture(true, cx));
                            capture("transfers-busy", w, cx);
                            assert_eq!(w.find("transfer-copy").disabled(), Some(true));
                            view.update(cx, |ws, cx| ws.set_transfer_busy_fixture(false, cx));
                            w.render_frame(cx);
                            w.click(("close", 1usize), cx);
                            assert_eq!(view.read(cx).sessions.order.len(), 1);
                        }
                    }).unwrap();
                }
                window.update(cx, |_, w, cx| {
                    w.scroll("settings-theme-dark", gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.),px(-690.))),cx);
                    w.render_frame(cx);
                }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_, w, cx| capture("settings-zoom", w, cx)).unwrap();
                for id in [
                    "settings-workspace", "settings-terminal", "settings-shortcuts", "settings-ai",
                    "settings-agent", "settings-connections", "settings-security", "settings-sync",
                    "settings-updates", "settings-logs", "settings-language", "settings-about",
                ] {
                    window.update(cx, |_, w, cx| w.click(id, cx)).unwrap();
                    window.update(cx, |_, w, cx| w.render_frame(cx)).unwrap();
                    cx.background_executor().timer(entrance).await;
                    window.update(cx, |_, w, cx| {
                        if id == "settings-updates" {
                            view.update(cx,|ws,cx|ws.load_update_fixture(cx));
                            capture("settings-updates-release",w,cx);
                            view.update(cx,|ws,cx| assert!(ws.update_status_changed(json!({"state":"idle","updateMode":"in-app"}),cx)));
                        }
                        if id == "settings-ai" {
                            view.update(cx, |ws, cx| ws.load_empty_provider_fixture(cx));
                        }
                        w.render_frame(cx);
                        assert_eq!(w.find(id).selected(), Some(true));
                        capture(id, w, cx);
                    }).unwrap();
                }
                view.update(cx, |ws, cx| {
                    ws.store.profiles = profiles;
                    ws.store.folders = folders;
                    ws.navigate(Page::Overview, cx);
                });
                window.update(cx, |_, w, cx| w.render_frame(cx)).unwrap();
                cx.background_executor().timer(entrance).await;
                window
                    .update(cx, |_, w, cx| {
                        assert_home(w, cx);
                        w.hover("overview-welcome", cx);
                        capture("overview", w, cx);
                        w.click("overview-connections", cx);
                        assert_eq!(view.read(cx).page, Page::Connections);
                        w.hover("manager-head", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(entrance).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("connections", w, cx);
                        view.update(cx, |s, cx| s.edit_profile(None, false, w, cx));
                    })
                    .unwrap();
                let deadline = std::time::Instant::now() + std::time::Duration::from_secs(10);
                let child = loop {
                    if let Some(child) = cx.update(|cx| view.read(cx).editor_window) {
                        break child;
                    }
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Connection window did not open"
                    );
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(20))
                        .await;
                };
                // On Windows the requested bounds of a hidden window are applied on show.
                let requested = size(px(860.), px(680.));
                child.update(cx, |_, w, _| w.resize(requested)).unwrap();
                while child
                    .update(cx, |_, w, _| {
                        let actual = w.viewport_size();
                        (actual.width - requested.width).abs() > px(1.)
                            || (actual.height - requested.height).abs() > px(1.)
                    })
                    .unwrap()
                {
                    assert!(
                        std::time::Instant::now() < deadline,
                        "Connection window did not resize"
                    );
                    cx.background_executor()
                        .timer(std::time::Duration::from_millis(20))
                        .await;
                }
                child
                    .update(cx, |_, w, cx| {
                        capture("editor", w, cx);
                    })
                    .unwrap();
                for (section, name) in EDITOR_SECTIONS {
                    let id = format!("editor-section-{section}");
                    child.update(cx, |_, w, cx| w.click(id.clone(), cx)).unwrap();
                    cx.background_executor().timer(settle).await;
                    child.update(cx, |_, w, cx| {
                        capture(name, w, cx);
                        assert_eq!(w.find(id).selected(), Some(true), "{name}");
                    }).unwrap();
                }
                child
                    .update(cx, |_, w, cx| {
                        w.click("editor-section-general", cx);
                        w.render_frame(cx);
                        w.click("editor-target-network-device", cx);
                        w.hover("editor-input-name", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-network", w, cx);
                        w.click("editor-protocol-ssh", cx);
                        w.hover("editor-input-name", cx);
                        w.press("right", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-rdp", w, cx);
                        w.click("editor-protocol-ssh", cx);
                        w.click("editor-section-advanced", cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-advanced", w, cx);
                        w.click("editor-section-general", cx);
                        w.hover("editor-input-name", cx);
                        view.update(cx, |s, cx| {
                            s.set_preference(json!({"theme":"fileterm-light","followSystemTheme":false}), w, cx);
                        });
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        capture("editor-light", w, cx);
                        view.read(cx).store.app.emit("ssh:interaction", json!({
                            "requestId":"fixture", "flowId":"test", "tabId":"connection-test-fixture", "kind":"credentials", "passwordOnly":true
                        })).unwrap();
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        let ws = view.read(cx);
                        assert_eq!(ws.interactions.len(), 1);
                        assert_ne!(w.focused(cx), Some(ws.editor.as_ref().unwrap().focus.clone()));
                        assert!(w.focused(cx).is_some());
                        ws.store.app.emit("ssh:interaction-flow-ended", "test").unwrap();
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                child
                    .update(cx, |_, w, cx| {
                        assert!(view.read(cx).interactions.is_empty());
                        w.click("editor-cancel", cx);
                    })
                    .unwrap();
                window
                    .update(cx, |_, w, cx| {
                        assert!(view.read(cx).editor.is_none());
                        view.update(cx, |s, cx| {
                            s.set_preference(
                                json!({
                                    "theme":"fileterm-light", "followSystemTheme":false,
                                    "locale":"enUS", "maskConnectionAddresses":true
                                }),
                                w,
                                cx,
                            )
                        });
                        w.render_frame(cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("connections-light", w, cx);
                        view.update(cx, |s, cx| s.navigate(Page::Overview, cx));
                        w.render_frame(cx);
                    })
                    .unwrap();
                cx.background_executor().timer(entrance).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("overview-light", w, cx);
                        connected_workspace(&view,w,cx);
                        capture("session-light",w,cx);
                        view.update(cx, |s,cx|s.set_preference(json!({
                            "theme":"fileterm-dark","locale":"zhCN","followSystemTheme":false,"maskConnectionAddresses":false
                        }),w,cx));
                        w.render_frame(cx);
                    })
                    .unwrap();
                cx.background_executor().timer(settle).await;
                window
                    .update(cx, |_, w, cx| {
                        capture("session",w,cx);
                        w.click("dock-history",cx);
                        w.hover("file-tab-files",cx);
                        capture("session-history",w,cx);
                        w.click("dock-options",cx);
                        w.hover("file-tab-files",cx);
                        capture("session-options",w,cx);
                        w.click("dock-options",cx);
                        w.click("file-panel-drawer-toggle",cx);
                        capture("session-collapsed",w,cx);
                        w.click("file-panel-drawer-toggle",cx);
                        view.update(cx,|ws,cx|{
                            let session=&mut ws.sessions.snapshot["sessions"]["terminal-demo"];
                            session["aiSessionRevision"]="native-service-preview".into();
                            session["capabilities"]["shellIntegration"]=true.into();
                            cx.notify();
                        });
                        w.click("app-server",cx);
                        assert!(view.read(cx).sessions.host_tools_open);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx,|_,w,cx|{
                    capture("session-host",w,cx);
                    assert!(w.try_find(("host-tool-row",0usize)).is_some());
                    assert!((w.find("host-tools-wing").bounds().size.width-px(320.)).abs()<=px(1.));
                }).unwrap();
                window.update(cx, |_,w,cx|{
                        w.click("app-server",cx);
                        w.click("material-settings",cx);
                }).unwrap();
                cx.background_executor().timer(settle).await;
                let settings=cx.update(|cx|view.read(cx).forms.iter().find(|f|f.kind=="settings").unwrap().handle.unwrap());
                settings.update(cx,|_,w,_| w.resize(size(px(980.),px(720.)))).unwrap();
                cx.background_executor().timer(settle).await;
                settings.update(cx,|_,w,cx|{
                    capture("session-settings",w,cx);
                    w.click("settings-close",cx);
                }).unwrap();
                window.update(cx, |_,w,cx|{
                        w.render_frame(cx);
                        w.click("material-auto_awesome",cx);
                        assert!(view.read(cx).sessions.copilot_open);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_,w,cx|{
                        capture("session-ai",w,cx);
                        w.click("close-copilot",cx);
                        assert!(!view.read(cx).sessions.copilot_open);
                        w.render_frame(cx);
                        w.click("toggle-system-sidebar",cx);
                        capture("session-sidebar-compact",w,cx);
                        w.click("toggle-system-sidebar",cx);
                        w.render_frame(cx);
                        w.click(("process-sort",0usize),cx);
                        w.click(("remote-item",0usize),cx);
                        w.hover("file-tab-files",cx);
                        assert_eq!(w.find(("remote-item",0usize)).selected(),Some(true));
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_,w,cx|{
                        capture("session-selected",w,cx);
                        w.click("remote-capabilities",cx);
                        w.render_frame(cx);
                        assert_eq!(w.find("capability-body").bounds().size.width,px(300.));
                        capture("capabilities",w,cx);
                        w.click("remote-capabilities",cx);
                        view.update(cx,|ws,cx|{
                            let mut snapshot = crate::session::monitor_fixture();
                            snapshot["workspaceRevision"] = (ws.sessions.snapshot["workspaceRevision"].as_u64().unwrap() + 1).into();
                            snapshot["sessions"]["terminal-demo"]["aiSessionRevision"] = "monitor-preview".into();
                            ws.store.profiles = snapshot["profiles"].as_array().unwrap().clone();
                            ws.sessions.apply(snapshot,cx);
                            ws.sessions.active=Some("terminal-demo".into());
                        });
                        w.render_frame(cx);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_,w,cx|{
                        assert!(w.try_find("memory-composition").is_some());
                        capture("monitor",w,cx);
                        w.scroll(("metric",2usize),gpui_kit::ScrollDelta::Pixels(gpui_kit::point(px(0.),px(-152.))),cx);
                        w.render_frame(cx);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx, |_,w,cx|{
                        capture("monitor-scrolled",w,cx);
                        w.click("system-info",cx);
                        capture("details-system",w,cx);
                        w.click(("process-row",0usize),cx);
                        capture("details-process",w,cx);
                        w.click("network-rates",cx);
                        capture("details-network",w,cx);
                    }).unwrap();
                for (page,name) in [(Page::Keys,"keys-data"),(Page::Proxies,"proxies"),(Page::Records,"records-data"),(Page::Settings,"settings-interface")] {
                    window.update(cx,|_,w,cx|{
                        view.update(cx,|s,cx|{
                            if page == Page::Settings {s.navigate(page,cx);} else {s.set_library_fixture(page);}
                            cx.notify();
                        });
                        w.render_frame(cx);
                    }).unwrap();
                    cx.background_executor().timer(entrance).await;
                    window.update(cx,|_,w,cx|capture(name,w,cx)).unwrap();
                }
                window.update(cx,|_,w,cx|{
                        w.click("view",cx);
                        w.render_frame(cx);
                    }).unwrap();
                cx.background_executor().timer(settle).await;
                window.update(cx,|_,w,cx|{
                        capture("menu-view",w,cx);
                        w.remove_window();
                        cx.quit();
                    })
                    .unwrap();
            })
            .detach();
        });
    std::fs::remove_dir_all(root).unwrap();
}

#[gpui_kit::test]
fn restart_after_checkpoint_opens_one_home(app: &mut gpui_kit::TestAppContext) {
    const CHILD: &str = "FILETERM_TEST_RESTART_DIR";
    assert!(storage::portable_config_directory().is_none());
    let open = |root: PathBuf| {
        Store::from_app(AppHandle::from_web(StandaloneRuntime::new(
            root.clone(),
            root.clone(),
            root,
        )))
        .unwrap()
    };
    if let Some(path) = std::env::var_os(CHILD) {
        let mut store = open(path.into());
        assert!(store.profiles.is_empty());
        store.save_profile(None,json!({"type":"ssh","host":"restart.example.test","port":22,"name":"restart","group":"默认","remotePath":"/","username":"demo","authType":"password"})).unwrap();
        let (view, cx) = workspace_with_store(app, store);
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("app-plus", cx);
            w.render_frame(cx);
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                assert_eq!(ws.sessions.order.len(), 2);
                assert!(
                    fileterm_lib::commands::app_get_ui_state_item(
                        ws.store.app.clone(),
                        crate::tabs::state::KEY.into()
                    )
                    .unwrap()
                    .is_some()
                );
                ws.store
                    .runtime
                    .block_on(fileterm_lib::services::transfers::ensure_loaded(
                        &ws.store.app,
                    ))
                    .unwrap();
                ws.prepare_exit(w, cx);
            });
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.read(cx).store.runtime.block_on(async {
                for _ in 0..4 {
                    tokio::task::yield_now().await;
                }
            })
        });
        app.run_until_parked();
        app.update(|cx| {
            assert!(cx.windows().is_empty());
            assert!(view.read(cx).exit_checkpoint.is_some());
            view.read(cx).finish_main_window_close(false);
        });
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let status = std::process::Command::new(std::env::current_exe().unwrap())
        .args(["--exact", "visual::restart_after_checkpoint_opens_one_home"])
        .env(CHILD, root.path())
        .status()
        .unwrap();
    assert!(status.success());
    let store = open(root.path().into());
    assert_eq!(store.profiles.len(), 1);
    assert_eq!(store.profiles[0]["host"], "restart.example.test");
    assert!(
        fileterm_lib::commands::app_get_ui_state_item(
            store.app.clone(),
            crate::tabs::state::KEY.into()
        )
        .unwrap()
        .is_none()
    );
    let (view, cx) = workspace_with_store(app, store);
    cx.update(|w, cx| {
        assert_home(w, cx);
        assert_eq!(view.read(cx).sessions.order.len(), 1);
        assert_eq!(view.read(cx).page, Page::Overview);
    });
}
