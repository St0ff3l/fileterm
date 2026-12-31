use super::{controls::*, *};
use crate::ui::PanelButton as _;
use crate::ui::presets;
use crate::ui::unit;
use gpui_kit::BoxShadow;
use std::sync::{Arc, LazyLock};

macro_rules! image_variant {
    ($name:literal,$zh:literal,$en:literal) => {{
        #[cfg(target_os = "macos")]
        let bytes = fileterm_lib::app_icon::macos_icon_bytes($name);
        #[cfg(not(target_os = "macos"))]
        let bytes = fileterm_lib::app_icon::platform_icon_bytes($name, 512);
        (
            $name,
            $zh,
            $en,
            Arc::new(Image::from_bytes(ImageFormat::Png, bytes.to_vec())),
        )
    }};
}

type AppIcon = (&'static str, &'static str, &'static str, Arc<Image>);
static ICONS: LazyLock<[AppIcon; 9]> = LazyLock::new(|| {
    [
        image_variant!(
            "glass-light",
            "白色液态玻璃（默认）",
            "White Liquid Glass (Default)"
        ),
        image_variant!("glass-dark", "黑色液态玻璃", "Black Liquid Glass"),
        image_variant!("folder-straight", "平放文件夹", "Straight"),
        image_variant!("folder-stack", "层叠文件夹", "Stack"),
        image_variant!("folder-parallel", "平行文件夹", "Parallel"),
        image_variant!("folder-pocket", "口袋文件夹", "Pocket"),
        image_variant!("classic", "经典", "Classic"),
        image_variant!("material", "材质", "Material"),
        image_variant!("clean", "简约", "Clean"),
    ]
});

// Downsample once per physical size so the GPU does not skip fine strokes in 512px icons.
struct IconPreview;

fn thumbnail(bytes: &[u8], side: u32) -> image::ImageResult<image::RgbaImage> {
    let mut pixels = image::load_from_memory(bytes)?
        .thumbnail_exact(side, side)
        .into_rgba8();
    for pixel in pixels.pixels_mut() {
        pixel.0.swap(0, 2); // GPUI uploads BGRA.
    }
    Ok(pixels)
}

impl Asset for IconPreview {
    type Source = (Arc<Image>, u32);
    type Output = Result<Arc<RenderImage>, ImageCacheError>;

    fn load(
        source: Self::Source,
        _: &mut App,
    ) -> impl Future<Output = Self::Output> + Send + 'static {
        let (icon, side) = source;
        async move {
            let pixels = thumbnail(&icon.bytes, side)?;
            Ok(Arc::new(RenderImage::new(vec![image::Frame::new(pixels)])))
        }
    }
}

#[::core::prelude::v1::test]
fn icon_previews_keep_partial_coverage() {
    for (name, _, _, icon) in ICONS.iter() {
        let pixels = thumbnail(&icon.bytes, 50).unwrap();
        assert_eq!(pixels.dimensions(), (50, 50));
        assert!(pixels.pixels().any(|p| (1..255).contains(&p[3])), "{name}");
    }
}

// Draw one continuous outline instead of overlapping a border and a zero-blur shadow.
fn outline(color: Hsla, radius: f32, outset: f32, width: f32) -> Div {
    div()
        .absolute()
        .top(unit(-outset))
        .bottom(unit(-outset))
        .left(unit(-outset))
        .right(unit(-outset))
        .rounded(unit(radius))
        .border(unit(width))
        .border_color(color)
}

fn preview(p: Palette, theme: &str, light: bool, split: bool) -> Div {
    let mode = if light { "light" } else { "dark" };
    let color = |part: &str| Palette::preview_color(theme, &format!("preview-{mode}-{part}"));
    let sidebar = color("sidebar");
    let divider = color("divider");
    let header = div()
        .h(unit(14.))
        .flex_none()
        .relative()
        .bg(sidebar)
        .rounded_t(unit(5.))
        .border_b_1()
        .border_color(divider)
        .flex()
        .items_center()
        .gap(unit(4.))
        .pl(unit(6.))
        .children(
            ["traffic-close", "traffic-minimize", "traffic-maximize"].map(|key| {
                div()
                    .size(unit(5.))
                    .rounded_full()
                    .bg(Palette::preview_color(theme, key).opacity(0.85))
            }),
        )
        .child(
            div()
                .absolute()
                .left(unit(33.))
                .h_full()
                .w(unit(1.))
                .bg(divider),
        );
    div()
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .rounded(unit(6.))
        .overflow_hidden()
        .bg(color("canvas"))
        .border_1()
        .border_color(p.border)
        .child(header)
        .child(
            div()
                .flex()
                .flex_1()
                .child(
                    div()
                        .w(unit(34.))
                        .bg(sidebar)
                        .rounded_bl(unit(5.))
                        .border_r_1()
                        .border_color(divider),
                )
                .child(
                    div().flex_1().py(unit(6.)).px(unit(8.)).child(
                        div()
                            .w(relative(0.65))
                            .h(unit(5.))
                            .rounded(unit(2.))
                            .bg(color("content")),
                    ),
                ),
        )
        .when(split, |d| {
            d.child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .h_full()
                    .w(relative(0.5))
                    .overflow_hidden()
                    .child(
                        div()
                            .h_full()
                            .w(relative(2.))
                            .child(preview(p, theme, true, false)),
                    ),
            )
        })
}

impl Workspace {
    fn theme_cards(&self, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let epoch = self.settings.theme_epoch;
        let follows = self.store.preferences["followSystemTheme"] == true;
        let theme = self.store.preferences["theme"]
            .as_str()
            .unwrap_or("fileterm-dark");
        let options = [
            ("system", tr(zh, "跟随系统", "System"), follows),
            ("light", tr(zh, "浅色", "Light"), !follows && !p.dark),
            ("dark", tr(zh, "深色", "Dark"), !follows && p.dark),
        ];
        div()
            .flex()
            .gap(unit(16.))
            .children(options.map(|(mode, label, selected)| {
                let button = div()
                    .id(format!("settings-theme-{mode}"))
                    .role(Role::Button)
                    .aria_selected(selected)
                    .aria_label(label)
                    .tab_index(0)
                    .cursor_pointer()
                    .min_w_0()
                    .flex_1()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(unit(8.))
                    .px(unit(12.))
                    .pt(unit(10.))
                    .pb(unit(12.))
                    .border_1()
                    .relative()
                    .rounded(unit(10.))
                    .focus_visible(|d| {
                        d.shadow(vec![
                            BoxShadow::new(unit(0.), unit(0.), p.outline).spread_radius(unit(6.)),
                            BoxShadow::new(unit(0.), unit(0.), p.panel).spread_radius(unit(4.)),
                        ])
                    })
                    .child(div().w_full().h(unit(72.)).child(preview(
                        p,
                        theme,
                        mode == "light",
                        mode == "system",
                    )))
                    .child(
                        div()
                            .text_size(crate::ui::text(12.5))
                            .line_height(crate::ui::text(12.5))
                            .font_weight(FontWeight::MEDIUM)
                            .truncate()
                            .child(label),
                    )
                    .on_click(cx.listener(move |ws, _, w, cx| {
                        if !ws.theme_current(epoch) {
                            return;
                        }
                        let patch = theme::variant(
                            &ws.store.preferences,
                            ws.settings.editing_theme.as_deref(),
                            mode,
                        );
                        if ws.persist_preference(patch, w, cx) {
                            ws.settings.theme_epoch += 1;
                        }
                    }));
                HoverButton::new(button, move |d, t| {
                    let d = d.top(unit(-t));
                    if selected {
                        d.bg(p.hover)
                            .border_color(p.border.opacity(0.))
                            .child(outline(p.outline, 12., 3., 3.))
                    } else {
                        d.bg(p.hover_color(p.card, p.hover, t))
                            .border_color(p.hover_color(p.border, p.faint, t))
                    }
                })
            }))
    }
    fn app_icons(&self, cx: &Context<Self>) -> Div {
        let p = self.palette;
        let zh = self.zh;
        let generation = self.settings.generation;
        let active = self.store.preferences["appIcon"]
            .as_str()
            .unwrap_or("glass-light");
        let title = ICONS
            .iter()
            .find(|v| v.0 == active)
            .map(|item| tr(zh, item.1, item.2))
            .unwrap_or_default();
        let caption_height = if zh && cfg!(target_os = "macos") {
            17.
        } else {
            15.
        };
        let mut picker = div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(unit(24.))
            .gap_y(unit(12.))
            .pb(unit(4.));
        for (title, range) in [
            (tr(zh, "液态玻璃", "Liquid Glass"), 0..2),
            (tr(zh, "新版", "New"), 2..6),
            (tr(zh, "旧版", "Legacy"), 6..9),
        ] {
            let mut group = div().flex().items_center().gap(unit(9.));
            let divider = range.start > 0;
            for (key, cn, en, image) in &ICONS[range] {
                let selected = active == *key;
                let label = tr(zh, cn, en);
                group = group.child(
                    div()
                        .id(format!("settings-icon-{key}"))
                        .cursor_pointer()
                        .role(Role::Button)
                        .aria_label(label)
                        .aria_selected(selected)
                        .tab_index(0)
                        .size(unit(40.))
                        .rounded(unit(11.))
                        .relative()
                        .group("app-icon-option")
                        .focus_visible(|d| {
                            d.shadow(vec![
                                BoxShadow::new(unit(0.), unit(0.), p.focus_ring)
                                    .spread_radius(unit(6.)),
                            ])
                        })
                        .child(if selected {
                            outline(p.outline, 15., 4., 2.)
                        } else {
                            outline(p.border_strong, 14., 3., 1.)
                                .invisible()
                                .group_hover("app-icon-option", |s| s.visible())
                        })
                        .child(
                            img(ImageSource::Custom(Arc::new(move |w, cx| {
                                let side = (f32::from(unit(40.)) * w.scale_factor()).round().max(1.)
                                    as u32;
                                w.use_asset::<IconPreview>(&(image.clone(), side), cx)
                            })))
                            .size_full(),
                        )
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            if ws.settings_current(generation) {
                                ws.set_preference(json!({"appIcon":key}), w, cx)
                            }
                        }))
                        .test_support(),
                );
            }
            picker = picker.child(
                div()
                    .flex()
                    .flex_col()
                    .gap(unit(9.))
                    .relative()
                    .when(divider, |d| {
                        d.child(
                            div()
                                .absolute()
                                .left(unit(-12.))
                                .bottom(unit(2.))
                                .h(unit(36.))
                                .w(unit(1.))
                                .bg(p.border_default),
                        )
                    })
                    .child(
                        div()
                            .text_size(crate::ui::text(12.))
                            .line_height(crate::ui::text(caption_height))
                            .text_color(p.muted)
                            .child(title),
                    )
                    .child(group),
            );
        }
        div()
            .border_t_1()
            .border_color(p.border)
            .pt(unit(16.))
            .px(unit(4.))
            .flex()
            .flex_wrap()
            .items_center()
            .gap_x(unit(20.))
            .gap_y(unit(12.))
            .child(
                div()
                    .flex_1()
                    .flex_basis(unit(202.))
                    .min_w(unit(140.))
                    .flex()
                    .flex_col()
                    .gap(unit(6.))
                    .child(
                        line()
                            .flex_wrap()
                            .gap_x(unit(10.))
                            .gap_y(unit(4.))
                            .text_size(crate::ui::text(13.))
                            .line_height(crate::ui::text(if zh && cfg!(target_os = "macos") {
                                18.
                            } else {
                                15.
                            }))
                            .child(div().font_weight(FontWeight::BOLD).child(tr(
                                zh,
                                "应用图标",
                                "App icon",
                            )))
                            .child(
                                div()
                                    .text_size(crate::ui::text(12.))
                                    .line_height(crate::ui::text(caption_height))
                                    .font_weight(FontWeight::NORMAL)
                                    .text_color(p.muted)
                                    .child(title),
                            ),
                    )
                    .child(hint(
                        p,
                        if cfg!(windows) {
                            tr(
                                zh,
                                "切换当前窗口和任务栏的图标。",
                                "Change the window and taskbar icon.",
                            )
                        } else {
                            tr(
                                zh,
                                "保存应用图标偏好。此处展示所选图标的预览。",
                                "Save your app icon preference and preview the selection.",
                            )
                        },
                    )),
            )
            .child(picker)
    }
    fn icon_theme_fields(&self, w: &Window, cx: &Context<Self>) -> Div {
        let zh = self.zh;
        let stacked = crate::ui::design(w.viewport_size().width) <= 560.;
        let field = |key, label| {
            self.select_field(
                key,
                appearance_field(self.palette, label),
                vec![
                    (
                        json!("fileterm"),
                        tr(zh, "FileTerm（单色）", "FileTerm (monochrome)").into(),
                    ),
                    (
                        json!("jetbrains"),
                        tr(zh, "JetBrains（彩色）", "JetBrains (color)").into(),
                    ),
                ],
                cx,
            )
            .when(!stacked, |d| d.w_auto().flex_1())
        };
        div()
            .flex()
            .flex_none()
            .min_w_0()
            .items_start()
            .gap(unit(12.))
            .when(stacked, |d| d.flex_col())
            .child(field(
                "fileIconTheme",
                tr(zh, "文件区域图标主题", "File panel icon theme"),
            ))
            .child(field(
                "versionControlFileIconTheme",
                tr(zh, "版本控制图标主题", "Version control icon theme"),
            ))
    }

    pub(super) fn appearance_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let zh = self.zh;
        let p = self.palette;
        let name = tr(zh, "自定义主题名称", "Custom theme name");
        let family = presets::selected(&self.store.preferences);
        let saved = self.store.preferences["customThemes"]
            .as_array()
            .and_then(|list| {
                list.iter()
                    .find(|v| v["id"] == self.settings.editing_theme.as_deref().unwrap_or(family))
            });
        if let Some(saved) = saved {
            self.settings.editing_theme = saved["id"].as_str().map(str::to_owned);
        }
        let initial = saved
            .and_then(|v| v["name"].as_str())
            .unwrap_or_default()
            .to_owned();
        let editing = self.settings.editing_theme.is_some();
        let field = self.settings_input("theme-name", name, &initial, false, w, cx);
        let family = self
            .settings
            .editing_theme
            .as_ref()
            .map(|id| format!("saved:{id}"))
            .unwrap_or_else(|| presets::selected(&self.store.preferences).to_owned());
        let variants = &self.store.preferences["customThemes"];
        let mut choices = vec![
            (json!("fileterm"), "FileTerm".into()),
            (json!("codex"), "Codex".into()),
        ];
        choices.extend(
            presets::PRESETS
                .iter()
                .map(|(id, label, _)| (json!(id), label.to_string())),
        );
        if let Some(saved) = variants.as_array() {
            choices.extend(saved.iter().map(|t| {
                (
                    json!(format!("saved:{}", t["id"].as_str().unwrap_or_default())),
                    t["name"].as_str().unwrap_or_default().to_string(),
                )
            }));
        }
        choices.push((json!("custom"), tr(zh, "自定义", "Custom").into()));
        let display = choices
            .iter()
            .find(|(id, _)| id.as_str() == Some(family.as_str()))
            .map(|(_, label)| label.clone())
            .unwrap_or_else(|| family.to_string());
        let epoch = self.settings.theme_epoch;
        let preset = select(
            "theme-family",
            json!(family),
            choices,
            p,
            cx,
            move |ws, value, w, cx| {
                if ws.theme_current(epoch)
                    && let Some(id) = value.as_str()
                {
                    ws.choose_preset(id, w, cx)
                }
            },
        );
        let stacked = crate::ui::design(w.viewport_size().width) <= 760.;
        let control = |title| {
            appearance_field(p, title)
                .when(stacked, |d| d.flex_none().w_full())
                .when(!stacked, |d| d.flex_basis(unit(180.)).min_w(unit(160.)))
        };
        let save_label = if editing {
            tr(zh, "更新自定义主题", "Update custom theme")
        } else {
            tr(zh, "保存自定义主题", "Save custom theme")
        };
        let save = p
            .action_button("save-theme")
            .primary()
            .when(stacked, |d| d.flex_1())
            .child(icon("app-edit", 16., p.on_accent))
            .regular_label(save_label)
            .px(unit(12.))
            .on_click(cx.listener(move |ws, _, w, cx| {
                if ws.theme_current(epoch) {
                    ws.save_theme(w, cx)
                }
            }));
        let actions = line()
            .gap(unit(8.))
            .flex_none()
            .when(stacked, |d| d.w_full())
            .child(save)
            .when(editing, |d| {
                d.child(
                    p.action_button("delete-theme")
                        .custom(
                            gpui_kit::component::button::ButtonCustomVariant::new(cx)
                                .foreground(p.danger)
                                .hover(p.card.blend(p.danger.opacity(0.18)))
                                .active(p.danger_surface),
                        )
                        .bg(p.card.blend(p.danger.opacity(0.10)))
                        .border_1()
                        .border_color(p.border.blend(p.danger.opacity(0.40)))
                        .regular_label(tr(zh, "删除", "Delete"))
                        .px(unit(12.))
                        .when(stacked, |b| b.flex_1())
                        .map(crate::ui::button_tip(tr(
                            zh,
                            "删除自定义主题",
                            "Delete custom theme",
                        )))
                        .child(icon("material-delete", 14., p.danger))
                        .on_click(cx.listener(move |ws, _, w, cx| {
                            if ws.theme_current(epoch) {
                                ws.confirm_delete_theme(w, cx)
                            }
                        })),
                )
            });
        let fields = line()
            .when(!stacked, |d| d.flex_wrap().items_end())
            .when(stacked, |d| d.flex_col().items_stretch())
            .child(control(tr(zh, "主题预设", "Theme preset")).child(preset))
            .child(control(name).child(field))
            .child(actions);
        // The heading has an 8px bottom margin and the hint pulls up 4px.
        let heading = appearance_section(p, tr(zh, "主题自定义", "Theme customization"))
            .gap(unit(4.))
            .child(hint(p, tr(
                zh,
                "自定义主题会分别保存深色和浅色变体；未修改的颜色跟随所选基础主题，代码语义色和终端 ANSI 调色板按需展开。",
                "Custom themes save independent dark and light variants; unchanged colors follow the selected base theme. Expand code semantics or the terminal ANSI palette only when needed.",
            )).id("theme-config-hint").test_support());
        let mut custom = div()
            .flex()
            .flex_col()
            .flex_shrink_0()
            .min_w_0()
            .gap(unit(18.))
            .child(heading)
            .child(
                div()
                    .id("theme-config-toolbar")
                    .test_support()
                    .flex()
                    .flex_col()
                    .gap(unit(12.))
                    .p(unit(14.))
                    .border_1()
                    .border_color(p.border)
                    .rounded(unit(8.))
                    .bg(p.card)
                    .child(fields)
                    .child(self.theme_sample(display, &family)),
            )
            .child(
                div()
                    .id("appearance-advanced")
                    .role(Role::Button)
                    .tab_index(0)
                    .cursor_pointer()
                    .flex()
                    .gap(unit(6.))
                    .items_center()
                    .text_color(p.muted)
                    .child(tr(zh, "高级", "Advanced"))
                    .child(icon(
                        if self.settings.advanced {
                            "app-chevron-down"
                        } else {
                            "app-chevron-right"
                        },
                        14.,
                        p.muted,
                    ))
                    .on_click(cx.listener(move |ws, _, _, cx| {
                        if ws.theme_current(epoch) {
                            ws.settings.advanced = !ws.settings.advanced;
                            cx.notify();
                        }
                    }))
                    .test_support(),
            );
        if self.settings.advanced {
            custom = custom
                .child(self.color_groups(false, cx))
                .child(self.font_controls(cx))
                .child(self.color_groups(true, cx));
        }
        let panel = panel().child(appearance_section(p,tr(zh,"外观与主题","Appearance and theme")).child(self.theme_cards(cx)).child(self.app_icons(cx)))
            .child(custom)
            .child(appearance_section(p,tr(zh,"界面与文件区域","Interface and file panels"))
            .child(tools_hint(w,p,tr(zh,"界面缩放会同时放大布局与文字，界面字号会额外放大文字；综合字号上限为 200%。终端文字保留独立字号，可保存文件面板布局。","Interface zoom scales the layout and text; interface text size adds to that scale, up to 200% combined. Terminal text keeps its own size; save the file panel layout here.")))
            .child(self.select_field("uiZoomPercent",appearance_field(p,tr(zh,"界面缩放","Interface Zoom")),(80..=200).step_by(10).map(|i|(json!(i),format!("{i}%"))).collect(),cx))
            .child(self.select_field("uiFontScalePercent",appearance_field(p,tr(zh,"界面字号","Interface text size")),(80..=150).step_by(10).map(|i|(json!(i),format!("{i}%"))).collect(),cx)
                .child(hint(p,theme::effective_scale(&self.store.preferences,zh)).mt(-unit(4.))))
            .child(self.icon_theme_fields(w, cx))
            .child(div().flex().flex_col().gap(unit(10.))
            .child(self.pref_check("uiZoomLocked",tr(zh,"锁定界面缩放","Lock interface zoom"),tr(zh,"开启后，视图菜单不能更改应用界面大小；终端字号缩放仍由终端设置单独控制。","When enabled, the View menu cannot change the app interface size. Terminal font zoom remains independent."),cx))
            .child(self.pref_check("compactTabBar",tr(zh,"紧凑标签栏","Compact tab bar"),tr(zh,"开启后顶部标签栏高度为 36px；关闭后恢复原来的 48px。","Shrinks the top tab bar to 36px. Turn it off to restore the original 48px height."),cx))
            .child(self.pref_check("pillButtons",tr(zh,"圆形胶囊按钮","Rounded pill buttons"),tr(zh,"开启后全局按钮使用胶囊大圆角（方形图标按钮使用 12px 圆角）；关闭后恢复经典小圆角。","Use pill corners for action buttons and 12px rounded squares for icon buttons. Turn off for classic corners."),cx))
            .child(self.pref_check("filePanelRememberRatio",tr(zh,"记住面板比例与表格列宽","Remember panel ratio and table column widths"),tr(zh,"拖动结束或隐藏/展开后保存，下次打开同一连接时恢复面板比例及表格列宽。","Save the panel ratio and table column widths after resizing or hiding/showing, then restore them for the same connection."),cx))
            .child(self.pref_check("maskConnectionAddresses",tr(zh,"隐藏连接地址","Hide connection addresses"),tr(zh,"在服务器总览、系统侧栏、系统信息、网络连接页和拓扑画板遮盖连接地址；悬停或键盘聚焦可查看，方便截图或录屏。","Masks connection addresses in the server overview, system sidebar, system info, network connections, and topology board. Hover or focus to reveal them for screenshots and recordings."),cx))));
        #[cfg(any(target_os = "linux", test))]
        let panel = self.with_linux_mode(panel, cx);
        panel.child(
            appearance_section(p, tr(zh, "窗口与应用", "Window & App"))
                .when(cfg!(target_os = "macos"), |d| {
                    d.child(self.pref_check(
                        "showMacosMenuBarIcon",
                        tr(zh, "显示菜单栏图标", "Show menu bar icon"),
                        tr(zh, "关闭后可通过 Dock 图标重新打开窗口。", "When hidden, reopen the window from the Dock icon."),
                        cx,
                    ))
                })
                .child(self.pref_check(
                    "rememberWindowSize",
                    tr(zh, "记住窗口大小", "Remember window size"),
                    tr(zh, "开启后启动时恢复上次关闭前的窗口尺寸和最大化状态。关闭后每次以 1280 × 820 启动。", "When enabled, restore the window size and maximized state from the previous session. When disabled, start at 1280 × 820."),
                    cx,
                )),
        )
    }
}
