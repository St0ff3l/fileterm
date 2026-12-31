use crate::{
    Page, Palette, Workspace, tr,
    ui::{button::Size, inherited_icon, unit},
};
use gpui_kit::{component::button::ButtonVariants, prelude::*, *};

impl Workspace {
    pub(super) fn open_sidebar_page(&mut self, page: Page, w: &mut Window, cx: &mut Context<Self>) {
        match page {
            Page::Transfers => self.open_tool_tab(page, cx),
            Page::VersionControl(_) => {
                let path = self.sessions.snapshot["localPath"]
                    .as_str()
                    .unwrap_or_default();
                self.open_version(None, path.to_owned(), w, cx);
            }
            _ => {
                if self.server_mode() && page == Page::Overview {
                    self.hosts.folder = None;
                }
                self.navigate(page, cx);
            }
        }
    }

    pub(super) fn version_tab_title(&self, index: usize) -> String {
        let source = if self.sessions.version_targets.contains_key(&index) {
            "SSH"
        } else {
            tr(self.zh, "本地", "Local")
        };
        format!("{} · {source}", Page::VersionControl(index).title(self.zh))
    }

    pub(crate) fn back_to_home(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        back_to_home(cx.weak_entity(), self.palette, self.zh, self.page)
    }
}

pub(crate) fn back_to_home(
    owner: WeakEntity<Workspace>,
    p: Palette,
    zh: bool,
    page: Page,
) -> impl IntoElement + use<> {
    let transfer = page == Page::Transfers;
    let label = tr(zh, "回到首页", "Back to Home");
    p.icon_button("tool-back-home")
        .ghost()
        .flex_none()
        .h(unit(if transfer { 28. } else { 24. }))
        .px(unit(if transfer { 8. } else { 7. }))
        .gap(unit(5.))
        .rounded(unit(4.))
        .text_color(p.muted)
        .child(inherited_icon("app-home", if transfer { 14. } else { 13. }))
        .child(if transfer {
            Size::Small.label(label).strong()
        } else {
            Size::Panel.label(label)
        })
        .accessibility_label(label)
        .tooltip(label)
        .on_click(move |_, _, cx| {
            let _ = owner.update(cx, |ws, cx| {
                if ws.page == page && ws.tool_from_home(page) {
                    ws.return_tool_home(cx);
                }
            });
        })
}

// Standard tool tabs keep the titlebar brand after the home sidebar disappears.
pub(super) fn wordmark() -> impl IntoElement {
    let mac = cfg!(target_os = "macos");
    let size = crate::ui::text(if mac { 16. } else { 15. });
    div()
        .id("tool-wordmark")
        .test_support()
        .font_family("Outfit")
        .font_weight(FontWeight::BOLD)
        .text_size(size)
        .line_height(size)
        .ml(unit(if mac { 76. } else { 2. }))
        .truncate()
        .child("FileTerm")
}

#[cfg(test)]
mod tests {
    use gpui_kit::{px, size, test::TestWindowExt};

    #[gpui_kit::test]
    fn tools_share_the_titlebar_but_have_no_terminal_actions(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        for (zh, scale, width) in [
            (true, 1., 1280.),
            (false, 1.25, 960.),
            (true, 1.5, 960.),
            (false, 2., 1280.),
        ] {
            cx.simulate_resize(size(px(width), px(820.)));
            cx.simulate_scale_factor_change(scale);
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.zh = zh;
                    cx.notify()
                });
                for (action, title) in [
                    (
                        "sidebar-app-svn",
                        if zh {
                            "版本控制 · 本地"
                        } else {
                            "Version control · Local"
                        },
                    ),
                    (
                        "sidebar-app-transfer",
                        if zh { "文件传输" } else { "File transfer" },
                    ),
                ] {
                    w.render_frame(cx);
                    w.click(action, cx);
                    w.render_frame(cx);
                    let tab = w.find(("tab", 0usize));
                    assert_eq!(tab.label(), Some(title));
                    assert!(w.find("tool-wordmark").bounds().right() <= tab.bounds().left());
                    assert_eq!(w.find("material-auto_awesome").disabled(), Some(true));
                    w.click("material-auto_awesome", cx);
                    assert!(!view.read(cx).sessions.copilot_open);
                    w.click("session-transfers", cx);
                    w.render_frame(cx);
                    assert!(w.find("transfer-empty").bounds().size.height >= px(89.));
                    w.click("close-transfer-center", cx);
                    w.click("tool-back-home", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("session-transfers").is_none());
                    assert!(w.try_find("tool-wordmark").is_none());
                }
            });
            cx.run_until_parked();
        }
        std::fs::remove_dir_all(root).unwrap();
    }
}
