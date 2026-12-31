# FileTerm Windows text rendering

Vendored gpui_platform_windows 0.3.0 from [GPUI](https://github.com/zed-industries/gpui/tree/531fd5df2f7fb9c6f8406f885c5254dfa5755ba9/crates/gpui_platform_windows), Apache-2.0.
Crates.io archive SHA-256 `95287a8a84146797f782a341fabb59650cb433cb24c5b02711406c3a5b30b700`.

- `src/direct_write.rs` uses natural symmetric grayscale sampling for the bundled HarmonyOS Sans families when DirectWrite recommends natural sampling. Both bounds and masks use the same mode. Fractional pixel sizes use unsnapped outlines for these grayscale UI faces. Integer sizes, ClearType and glyph advances retain their existing behavior.
- Medium HarmonyOS Sans SC grayscale masks use the existing contrast curve with a factor of 0.38. At 125% the 13.5 px navigation sample has about 35.7% coverage, between unadjusted Medium (33.5%) and SemiBold (37.5%). The curve preserves fully transparent and opaque pixels. Recheck the range if the bundled face changes.
- `src/gpui_platform_windows.rs` exposes an isolated text system under test-support.

When upgrading, run the Windows glyph regression in `apps/gpui/src/visual.rs`. Remove the patch once upstream supports equivalent sampling and isolated tests.
