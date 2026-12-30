#[test]
fn bundled_fonts_cover_mixed_settings_rows() {
    check_settings_fonts(
        gpui_renderer_wgpu::CosmicTextSystem::new_without_system_fonts("IBM Plex Sans"),
    );
}

#[test]
fn system_fonts_do_not_displace_configured_cjk_fallbacks() {
    use gpui_kit::PlatformTextSystem;
    use std::borrow::Cow;
    let system = gpui_renderer_wgpu::CosmicTextSystem::new("IBM Plex Sans");
    // Exercise competing CJK coverage even on a minimal Linux installation.
    system
        .add_fonts(vec![Cow::Borrowed(include_bytes!(
            "../../../tauri/src/renderer/assets/fonts/text/noto-sans-sc/NotoSansSC-Variable.ttf"
        ))])
        .unwrap();
    check_settings_fonts(system);
}

fn check_settings_fonts(system: gpui_renderer_wgpu::CosmicTextSystem) {
    use gpui_kit::{FontRun, FontWeight, PlatformTextSystem, px};
    use std::borrow::Cow;
    system
        .add_fonts(include!(concat!(env!("OUT_DIR"), "/fonts.rs")))
        .unwrap();
    for (font, family) in [
        (gpui_kit::font("HarmonyOS Sans"), "HarmonyOS Sans SC"),
        (
            crate::ui::code_font("JetBrains Mono".into()),
            "Noto Sans SC",
        ),
    ] {
        let font_id = system.font_id(&font).unwrap();
        let expected = system.font_id(&gpui_kit::font(family)).unwrap();
        let text = "外观与布局";
        let layout = system.layout_line(
            text,
            px(13.),
            &[FontRun {
                font_id,
                len: text.len(),
            }],
        );
        assert_eq!(layout.runs.len(), 1);
        assert_eq!(layout.runs[0].font_id, expected, "{family}");
    }
    // Some kit controls inherit only the UI family, without the explicit fallback list.
    let mut inherited = gpui_kit::font("HarmonyOS Sans");
    inherited.weight = FontWeight::BOLD;
    let mut sc = gpui_kit::font("HarmonyOS Sans SC");
    sc.weight = inherited.weight;
    let code = crate::ui::code_font("JetBrains Mono".into());
    let noto = gpui_kit::font("Noto Sans SC");
    for pair in [
        [(&inherited, &sc), (&code, &noto)],
        [(&code, &noto), (&inherited, &sc)],
    ] {
        let runs = pair.map(|(font, _)| FontRun {
            font_id: system.font_id(font).unwrap(),
            len: "a界".len(),
        });
        let layout = system.layout_line("a界a界", px(13.), &runs);
        let ids: Vec<_> = layout.runs.iter().map(|run| run.font_id).collect();
        let expected: Vec<_> = pair
            .iter()
            .flat_map(|(font, fallback)| [font, fallback])
            .map(|font| system.font_id(font).unwrap())
            .collect();
        assert_eq!(ids, expected);
    }
    let line = "FileTerm 外观与布局 100%";
    let mut ink = Vec::new();
    for weight in [
        FontWeight::NORMAL,
        FontWeight::MEDIUM,
        FontWeight::SEMIBOLD,
        FontWeight::BOLD,
        FontWeight::NORMAL,
    ] {
        let mut font = crate::ui::ui_font(&serde_json::json!({}));
        font.weight = weight;
        let font_id = system.font_id(&font).unwrap();
        let layout = system.layout_line(
            line,
            px(13.),
            &[FontRun {
                font_id,
                len: line.len(),
            }],
        );
        font.family = "HarmonyOS Sans SC".into();
        font.fallbacks = None;
        let sc = system.font_id(&font).unwrap();
        for id in [font_id, sc] {
            assert_eq!(system.font_weight_and_style(id).unwrap().0, weight);
        }
        let mut coverage = [0u64; 5];
        let mut count = 0;
        for run in &layout.runs {
            for glyph in &run.glyphs {
                let ch = line[glyph.index..].chars().next().unwrap();
                let expected = if ch.is_ascii() { font_id } else { sc };
                assert_eq!(run.font_id, expected, "{ch} {weight:?}");
                assert_eq!(
                    glyph.id,
                    system.glyph_for_char(expected, ch).unwrap(),
                    "{ch} {weight:?}"
                );
                if !ch.is_ascii() {
                    for (index, scale_factor) in [1., 1.25, 1.5, 1.75, 2.].into_iter().enumerate() {
                        let params = gpui_kit::RenderGlyphParams {
                            font_id: run.font_id,
                            glyph_id: glyph.id,
                            font_size: px(13.),
                            subpixel_variant: Default::default(),
                            scale_factor,
                            is_emoji: false,
                            subpixel_rendering: false,
                            dilation: 0,
                        };
                        let bounds = system.glyph_raster_bounds(&params).unwrap();
                        let (_, mask) = system.rasterize_glyph(&params, bounds).unwrap();
                        coverage[index] += mask.iter().map(|a| u64::from(*a)).sum::<u64>();
                        let mid = mask.iter().filter(|&&a| (36..220).contains(&a)).count();
                        assert!(mid * 10 > mask.len(), "{ch} {weight:?} {scale_factor}");
                    }
                }
                count += 1;
            }
        }
        assert_eq!(count, line.chars().count());
        ink.push(coverage);
    }
    assert_eq!(ink[0], ink[4]);
    for pair in ink[..4].windows(2) {
        assert!(pair[0].iter().zip(pair[1]).all(|(a, b)| *a < b), "{ink:?}");
    }
}
