use super::platform_icon_bytes;

#[cfg(target_os = "windows")]
#[test]
fn windows_tray_uses_256px_artwork() {
    for variant in crate::commands::APP_ICON_VARIANTS {
        let bytes = super::tray_icon_bytes(variant);
        assert_eq!(bytes, platform_icon_bytes(variant, 256));
        let icon = tauri::image::Image::from_bytes(bytes).unwrap();
        assert_eq!((icon.width(), icon.height()), (256, 256));
    }
}

fn assert_icon_fills_canvas(bytes: &[u8], size: u32) {
    let icon = tauri::image::Image::from_bytes(bytes).unwrap();
    assert_eq!(icon.width(), size);
    assert_eq!(icon.height(), size);

    let mut bounds = [size, size, 0, 0];
    for y in 0..size {
        for x in 0..size {
            let alpha = icon.rgba()[((y * size + x) * 4 + 3) as usize];
            if alpha > 0 {
                bounds[0] = bounds[0].min(x);
                bounds[1] = bounds[1].min(y);
                bounds[2] = bounds[2].max(x);
                bounds[3] = bounds[3].max(y);
            }
        }
    }
    assert!(
        bounds[0] <= 1 && bounds[1] <= 1 && bounds[2] >= size - 2 && bounds[3] >= size - 2,
        "icon artwork should fill its platform canvas, got alpha bounds {bounds:?} for {size}px"
    );
}

#[test]
fn linux_static_icons_match_the_default_artwork() {
    for (bytes, size) in [
        (
            &include_bytes!("../../../../../apps/tauri/src-tauri/icons/app/linux/32x32.png")[..],
            32,
        ),
        (
            &include_bytes!("../../../../../apps/tauri/src-tauri/icons/app/linux/128x128.png")[..],
            128,
        ),
        (
            &include_bytes!("../../../../../apps/tauri/src-tauri/icons/app/linux/128x128@2x.png")[..],
            256,
        ),
    ] {
        assert_icon_fills_canvas(bytes, size);
    }
    assert_eq!(
        &include_bytes!("../../../../../apps/tauri/src-tauri/icons/app/linux/32x32.png")[..],
        &include_bytes!("../../../../../apps/tauri/src-tauri/icons/tray/linux/glass-light-32.png")
            [..]
    );
    assert_eq!(
        &include_bytes!("../../../../../apps/tauri/src-tauri/icons/app/linux/128x128@2x.png")[..],
        platform_icon_bytes(crate::commands::DEFAULT_APP_ICON, 256)
    );
}

#[test]
fn unknown_and_missing_variants_use_the_default_across_platforms() {
    for key in [
        "",
        "unknown",
        "folder-material",
        "folder-blue",
        "folder-clean",
        "folder-large",
    ] {
        assert_eq!(super::icon_bytes(key), super::icon_bytes("glass-light"));
        assert_eq!(
            super::windows_icon_bytes(key),
            super::windows_icon_bytes("glass-light")
        );
        assert_eq!(
            super::macos_icon_bytes(key),
            super::macos_icon_bytes("glass-light")
        );
    }
    let mut distinct = std::collections::HashSet::new();
    for key in crate::commands::APP_ICON_VARIANTS {
        assert!(distinct.insert(super::icon_bytes(key)));
        let dock = tauri::image::Image::from_bytes(super::macos_icon_bytes(key)).unwrap();
        assert_eq!((dock.width(), dock.height()), (1024, 1024));
        let alpha = |x: usize, y: usize| dock.rgba()[4 * (y * 1024 + x) + 3];
        for pos in 0..1024 {
            let inside = (100..924).contains(&pos);
            assert_eq!(alpha(512, pos) > 0, inside, "{key}");
            assert_eq!(alpha(pos, 512) > 0, inside, "{key}");
        }
    }
}

#[cfg(target_os = "windows")]
#[test]
fn windows_packaged_icon_matches_default_runtime_icon() {
    let packaged = tauri::image::Image::from_bytes(include_bytes!(
        "../../../../../apps/tauri/src-tauri/icons/app/windows/glass-light.ico"
    ))
    .unwrap();
    let runtime = tauri::image::Image::from_bytes(platform_icon_bytes(
        crate::commands::DEFAULT_APP_ICON,
        256,
    ))
    .unwrap();
    assert_eq!(packaged.rgba(), runtime.rgba());
}

#[test]
fn each_app_icon_variant_is_an_rgba_png() {
    for variant in crate::commands::APP_ICON_VARIANTS {
        let bytes = super::icon_bytes(variant);
        assert_eq!(bytes, platform_icon_bytes(variant, 1024));
        assert_eq!(&bytes[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!(&bytes[12..16], b"IHDR");
        assert_eq!(bytes[24], 8);
        assert_eq!(bytes[25], 6);
        assert_icon_fills_canvas(bytes, 1024);
        assert_icon_fills_canvas(platform_icon_bytes(variant, 512), 512);
        assert_icon_fills_canvas(platform_icon_bytes(variant, 256), 256);
    }
}

#[test]
fn platform_tray_icon_assets_keep_native_sizes_and_rgba_format() {
    for variant in crate::commands::APP_ICON_VARIANTS {
        for icon in [
            icon_asset!(
                variant,
                "../../../../../apps/tauri/src-tauri/icons/tray/linux/",
                "-32.png"
            ),
            icon_asset!(
                variant,
                "../../../../../apps/tauri/src-tauri/icons/tray/windows/",
                "-32.png"
            ),
        ] {
            assert_eq!(&icon[24..26], &[8, 6], "tray PNGs must be 8-bit RGBA");
            assert_icon_fills_canvas(icon, 32);
        }
    }
}
