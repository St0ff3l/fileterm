use super::*;
use crate::ui::PanelButton as _;
use crate::ui::unit;
use fileterm_lib::services::rdp_shared_folders;
use gpui_kit::component::{Disableable, button::ButtonVariants};

fn status_label(zh: bool, connected: bool, status: Option<(&str, Option<u32>)>) -> String {
    if !connected {
        return tr(
            zh,
            "已保存，下次连接时共享",
            "Saved for the next connection",
        )
        .into();
    }
    match status {
        Some(("accepted", _)) => tr(zh, "服务端已接受", "Accepted by the server").into(),
        Some(("unavailable", _)) => tr(zh, "本机目录不可用", "Local folder unavailable").into(),
        Some(("unconfirmed", _)) => tr(
            zh,
            "未收到服务端确认，请检查重定向设置或重连",
            "No server confirmation. Check redirection settings or reconnect.",
        )
        .into(),
        Some(("rejected", code)) => format!(
            "{} (0x{:08X})",
            tr(zh, "服务端拒绝", "Rejected by the server"),
            code.unwrap_or(0)
        ),
        _ => tr(zh, "等待服务端确认", "Waiting for the server").into(),
    }
}

enum Change {
    Add,
    Remove(String),
    ReadOnly(String, bool),
}

impl Workspace {
    fn can_change_shares(&self, profile: &str) -> bool {
        let Some(tab) = self.sessions.active.as_deref() else {
            return false;
        };
        !self.store.locked
            && self.sessions.share_task.is_none()
            && self
                .sessions
                .tabs
                .iter()
                .any(|t| t["id"] == tab && t["sessionType"] == "rdp" && t["profileId"] == profile)
            && self.sessions.snapshot["sessions"][tab]["rdpStandardSecurity"] != true
            && self
                .store
                .profiles
                .iter()
                .any(|p| p["id"] == profile && p["rdpStandardSecurity"] != true)
    }
    fn apply_shares(
        &mut self,
        profile: &str,
        turn: tokio::sync::OwnedMutexGuard<()>,
        result: Result<Vec<rdp_shared_folders::RdpSharedFolder>, fileterm_lib::AppError>,
        cx: &mut Context<Self>,
    ) {
        let folders = match result {
            Ok(items) => items,
            Err(err) => return self.show_error(err.to_string(), cx),
        };
        if let Some((key, items)) = &mut self.sessions.open_shares
            && Some(key.as_str()) == self.sessions.active.as_deref()
        {
            *items = folders;
        }
        let app = self.store.app.clone();
        let profile = profile.to_owned();
        let job = self.store.runtime.spawn(async move {
            native_desktop::notify_session_shared_folders(&app, &profile).await;
        });
        if let Some(tab) = self.sessions.active.clone() {
            let task = cx.spawn(async move |view, cx| {
                let _ = job.await;
                drop(turn);
                let _ = view.update(cx, |ws, cx| {
                    ws.sessions.share_task = None;
                    cx.notify();
                });
            });
            self.sessions.share_task = Some((tab, task));
        }
        cx.notify();
    }
    fn pick_share(&mut self, profile: String, cx: &mut Context<Self>) {
        self.change_shares(profile, Change::Add, cx);
    }

    fn change_shares(&mut self, profile: String, change: Change, cx: &mut Context<Self>) {
        if !self.can_change_shares(&profile) {
            return;
        }
        let Some(tab) = self.sessions.active.clone() else {
            return;
        };
        let Some(options) = self.sessions.desktop_settings.get(&tab) else {
            return;
        };
        let queue = options.actions.clone();
        if let Ok(turn) = queue.clone().try_lock_owned() {
            return self.run_share_change(profile, change, turn, cx);
        }
        let owner = tab.clone();
        let task = cx.spawn(async move |view, cx| {
            let turn = queue.lock_owned().await;
            let _ = view.update(cx, |ws, cx| {
                ws.sessions.share_task = None;
                cx.notify();
                if ws.sessions.active.as_ref() == Some(&owner) && ws.can_change_shares(&profile) {
                    ws.run_share_change(profile, change, turn, cx);
                }
            });
        });
        self.sessions.share_task = Some((tab, task));
        cx.notify();
    }

    fn run_share_change(
        &mut self,
        profile: String,
        change: Change,
        turn: tokio::sync::OwnedMutexGuard<()>,
        cx: &mut Context<Self>,
    ) {
        let Some(o) = self
            .sessions
            .active
            .as_ref()
            .and_then(|tab| self.sessions.desktop_settings.get_mut(tab))
            .filter(|o| o.owns_action(&turn))
        else {
            return;
        };
        if o.connection_error.take().is_some() {
            cx.notify();
        }
        match change {
            Change::Remove(id) => {
                let result = rdp_shared_folders::remove_folder(&self.store.app, &profile, &id);
                return self.apply_shares(&profile, turn, result, cx);
            }
            Change::ReadOnly(id, next) => {
                let result =
                    rdp_shared_folders::set_read_only(&self.store.app, &profile, &id, next);
                return self.apply_shares(&profile, turn, result, cx);
            }
            Change::Add => {}
        }
        let selected = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: true,
            prompt: None,
        });
        let Some(tab) = self.sessions.active.clone() else {
            return;
        };
        let task = cx.spawn(async move |view, cx| {
            let paths = selected.await;
            let _ = view.update(cx, |ws, cx| {
                ws.sessions.share_task = None;
                cx.notify();
                if !ws.can_change_shares(&profile)
                    || !ws
                        .sessions
                        .active
                        .as_ref()
                        .and_then(|tab| ws.sessions.desktop_settings.get(tab))
                        .is_some_and(|o| o.owns_action(&turn))
                {
                    return;
                }
                match paths {
                    Ok(Ok(Some(paths))) if !paths.is_empty() => {
                        let result =
                            rdp_shared_folders::add_folders(&ws.store.app, &profile, paths);
                        ws.apply_shares(&profile, turn, result, cx);
                    }
                    Ok(Err(error)) => ws.show_error(error.to_string(), cx),
                    Ok(Ok(_)) => {
                        match rdp_shared_folders::list_for_profile(&ws.store.app, &profile) {
                            Ok(items) => {
                                if let Some((_, folders)) = &mut ws.sessions.open_shares {
                                    *folders = items;
                                }
                            }
                            Err(e) => ws.show_error(e.to_string(), cx),
                        }
                    }
                    Err(_) => {}
                }
            });
        });
        self.sessions.share_task = Some((tab, task));
        cx.notify();
    }
    pub(super) fn desktop_shares(
        &self,
        tab: &Value,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let tab_id = tab["id"].as_str().unwrap_or_default().to_owned();
        let profile = tab["profileId"].as_str().unwrap_or_default().to_owned();
        let busy = self.sessions.share_task.is_some();
        let owner = cx.weak_entity();
        let zh = self.zh;
        let p = self.palette;
        let source = self
            .sessions
            .desktop
            .as_ref()
            .and_then(|d| d.surface.clone());
        let connected = self.sessions.snapshot["sessions"][tab["id"].as_str().unwrap_or_default()]
            ["connected"]
            == true;
        let title = tr(zh, "共享文件夹 (RDPDR)", "Shared folders (RDPDR)");
        let open = owner.clone();
        let key = profile.clone();
        let folders = self
            .sessions
            .open_shares
            .as_ref()
            .filter(|(key, _)| key == &tab_id)
            .map(|(_, folders)| folders.clone());
        gpui_kit::base::Popover::new(format!("desktop-shares-{tab_id}"))
            .anchor(Anchor::TopRight)
            .offset(unit(6.))
            .trigger_with(move |open, _, _| {
                let button = p
                    .icon_button("desktop-shares")
                    .ghost()
                    .rounded(unit(6.))
                    .when(open, |b| b.bg(p.accent_muted))
                    .p_0()
                    .size(unit(24.))
                    .map(crate::ui::button_tip(title))
                    .child(icon(
                        "app-hard-drive",
                        14.,
                        if open { p.highlight } else { p.muted },
                    ));
                PopoverTrigger {
                    key: "desktop-shares-focus",
                    button,
                    open,
                    disabled: false,
                }
                .into_any_element()
            })
            .on_open_change(move |shown, _, cx| {
                let _ = open.update(cx, |ws, cx| {
                    if *shown && !ws.store.locked && ws.sessions.active.as_ref() == Some(&tab_id) {
                        match rdp_shared_folders::list_for_profile(&ws.store.app, &key) {
                            Ok(items) => ws.sessions.open_shares = Some((tab_id.clone(), items)),
                            Err(e) => {
                                ws.sessions.open_shares = None;
                                ws.show_error(e.to_string(), cx);
                            }
                        }
                    } else if ws
                        .sessions
                        .open_shares
                        .as_ref()
                        .is_some_and(|(k, _)| k == &tab_id)
                    {
                        ws.sessions.open_shares = None;
                    }
                    cx.notify();
                });
            })
            .content(move |_, w, cx| {
                let font = crate::ui::mono(cx);
                ShareCard {
                    owner,
                    profile,
                    source,
                    folders,
                    zh,
                    p,
                    busy,
                    connected,
                    title,
                }
                .render_card(w, font)
            })
    }
}
struct ShareCard {
    owner: WeakEntity<Workspace>,
    profile: String,
    source: Option<Surface>,
    folders: Option<Vec<rdp_shared_folders::RdpSharedFolder>>,
    zh: bool,
    p: crate::Palette,
    busy: bool,
    connected: bool,
    title: &'static str,
}
impl ShareCard {
    fn render_card(self, w: &Window, font: gpui_kit::Font) -> Div {
        let Self {
            owner,
            profile,
            source,
            folders,
            zh,
            p,
            busy,
            connected,
            title,
        } = self;
        let view = owner.clone();
        let key = profile.clone();
        let mut card = div()
            .flex()
            .flex_col()
            .w(unit(320.).min((w.viewport_size().width - unit(24.)).max(unit(160.))))
            .p(unit(8.))
            .gap(unit(6.))
            .rounded(unit(8.))
            .bg(p.context_menu)
            .border_1()
            .border_color(p.menu_border)
            .text_size(crate::ui::text(12.))
            .line_height(crate::ui::text(16.))
            .text_color(p.text)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(unit(6.))
                    .child(icon("app-hard-drive", 14., p.muted))
                    .child(div().flex_1().truncate().child(title))
                    .child(
                        p.action_button("desktop-share-add")
                            .disabled(busy || folders.is_none())
                            .h(unit(26.))
                            .px(unit(8.))
                            .child(icon("app-plus", 12., p.text))
                            .toolbar_label(tr(zh, "添加文件夹", "Add folder"))
                            .on_click(move |_, _, cx| {
                                let _ = view.update(cx, |ws, cx| ws.pick_share(key.clone(), cx));
                            }),
                    ),
            );
        let Some(folders) = folders else { return card };
        if folders.is_empty() {
            card=card.child(div().py(unit(10.)).px(unit(8.)).border_1().border_color(p.border_default).rounded(unit(6.)).text_color(p.faint).text_center().whitespace_normal().child(tr(zh,"将本机文件夹挂载为支持驱动器重定向的远程桌面上的虚拟磁盘。","Mount local folders as virtual drives on remote desktops that support drive redirection.")));
        } else {
            let statuses = source
                .as_ref()
                .map(Surface::share_statuses)
                .unwrap_or_default();
            let mut list = div()
                .flex()
                .flex_col()
                .gap(unit(4.))
                .when(folders.len() > 1, |d| d.pr(unit(10.)));
            for folder in folders {
                let status = status_label(
                    zh,
                    connected,
                    statuses
                        .iter()
                        .find(|(id, _, _)| id == &folder.id)
                        .map(|(_, state, code)| (*state, *code)),
                );
                let copy = div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .flex_col()
                    .gap(unit(2.))
                    .text_color(p.faint)
                    .child(
                        div()
                            .truncate()
                            .text_color(p.text)
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(folder.name.clone()),
                    )
                    .children(
                        [
                            folder.path.clone(),
                            status,
                            format!("xrdp: {}", folder.short_name),
                        ]
                        .into_iter()
                        .enumerate()
                        .map(|(i, text)| {
                            let hint = text.clone();
                            div()
                                .id(("share-detail", i))
                                .truncate()
                                .font(font.clone())
                                .child(text)
                                .tooltip(move |w, cx| crate::ui::compact_tip(hint.clone(), w, cx))
                        }),
                    );
                let ro = tr(zh, "只读", "Read only");
                let view = owner.clone();
                let key = profile.clone();
                let id = folder.id.clone();
                let toggle = crate::ui::toggle::Toggle {
                    id: format!("share-access-{id}").into(),
                    label: format!("{ro}: {}", folder.name).into(),
                    checked: folder.read_only,
                    disabled: busy,
                    p,
                }
                .on_change(move |next, _, cx| {
                    let _ = view.update(cx, |ws, cx| {
                        ws.change_shares(key.clone(), Change::ReadOnly(id.clone(), next), cx);
                    });
                });
                let key = profile.clone();
                let view = owner.clone();
                let remove = tr(zh, "移除文件夹", "Remove folder");
                let id_row = folder.id.clone();
                let button = p
                    .icon_button(format!("remove-share-{}", folder.id))
                    .ghost()
                    .size(unit(26.))
                    .p_0()
                    .disabled(busy)
                    .map(crate::ui::button_tip(remove))
                    .child(icon("app-trash", 13., p.muted))
                    .on_click(move |_, _, cx| {
                        let _ = view.update(cx, |ws, cx| {
                            ws.change_shares(key.clone(), Change::Remove(folder.id.clone()), cx);
                        });
                    });
                list = list.child(
                    div()
                        .id(format!("folder-{}", id_row))
                        .flex()
                        .items_center()
                        .gap(unit(6.))
                        .py(unit(4.))
                        .px(unit(6.))
                        .border_1()
                        .border_color(p.border)
                        .rounded(unit(4.))
                        .bg(p
                            .bg
                            .blend(p.context_menu.opacity(0.35))
                            .blend(p.accent.opacity(0.045)))
                        .child(copy)
                        .child(div().text_color(p.muted).child(ro))
                        .child(toggle)
                        .child(button),
                );
            }
            card = card.child(crate::scroll::bounded("desktop-share-list", 140., list, p));
        }
        card.child(div().border_t_1().border_color(p.border).pt(unit(6.)).text_color(p.faint).whitespace_normal().child(tr(zh,r"Windows：在此电脑或 \\tsclient 查看。xrdp：在 thinclient_drives 或配置的挂载目录查看。共享配置仅存本机。",r"Windows: open This PC or \\tsclient. xrdp: open thinclient_drives or the configured mount directory. Settings stay on this device.")))
    }
}

#[cfg(test)]
mod tests {
    use super::status_label;
    #[gpui_kit::test]
    fn menu_cache_expires_on_tab_switch_and_lock(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.sessions.open_shares = Some(("previous".into(), vec![]));
                ws.sync_desktop(w, cx);
                assert!(ws.sessions.open_shares.is_none());
                ws.sessions.active = Some("current".into());
                ws.sessions.open_shares = Some(("current".into(), vec![]));
                ws.store.locked = true;
                ws.sync_desktop(w, cx);
                assert!(ws.sessions.open_shares.is_none());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[gpui_kit::test]
    fn picker_cancel_reloads_and_late_reply_cannot_share_after_lock(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        use super::rdp_shared_folders;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let folder = root.join("Projects");
        std::fs::create_dir_all(&folder).unwrap();
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                ws.sessions.open_shares = Some(("terminal-demo".into(), vec![]));
                ws.pick_share("id0".into(), cx);
                assert!(!ws.can_change_shares("id0"));
                rdp_shared_folders::add_folders(&ws.store.app, "id0", vec![folder.clone()])
                    .unwrap();
            })
        });
        cx.simulate_path_prompt_response(|options| {
            assert!(!options.files && options.directories && options.multiple);
            None
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                assert!(ws.can_change_shares("id0"));
                assert_eq!(ws.sessions.open_shares.as_ref().unwrap().1.len(), 1);
                ws.pick_share("id0".into(), cx);
            })
        });
        cx.simulate_path_prompt_response(|_| Some(vec![root.clone()]));
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.store.locked = true;
                ws.sync_desktop(w, cx);
                assert!(ws.sessions.share_task.is_none());
                assert!(ws.sessions.open_shares.is_none());
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert_eq!(
                rdp_shared_folders::list_for_profile(&ws.store.app, "id0")
                    .unwrap()
                    .len(),
                1
            );
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn stale_picker_cannot_add_a_folder_to_a_reopened_session(cx: &mut gpui_kit::TestAppContext) {
        use super::rdp_shared_folders;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                ws.pick_share("id0".into(), cx);
                ws.sessions
                    .desktop_settings
                    .insert("terminal-demo".into(), Default::default());
            })
        });
        cx.simulate_path_prompt_response(|_| Some(vec![root.clone()]));
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(
                rdp_shared_folders::list_for_profile(&ws.store.app, "id0")
                    .unwrap()
                    .is_empty()
            );
            assert!(ws.can_change_shares("id0"));
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn removing_share_only_removes_mapping(cx: &mut gpui_kit::TestAppContext) {
        use super::rdp_shared_folders;
        use gpui_kit::{component::WindowExt, test::TestWindowExt};
        let (view, cx, root) = crate::visual::open_workspace(cx);
        let folder = root.join("Projects");
        std::fs::create_dir_all(&folder).unwrap();
        let key = cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.desktop_fixture("rdp", w, cx);
                ws.sessions
                    .desktop_settings
                    .get_mut("terminal-demo")
                    .unwrap()
                    .read_only = true;
                let items =
                    rdp_shared_folders::add_folders(&ws.store.app, "id0", vec![folder.clone()])
                        .unwrap();
                cx.notify();
                format!("remove-share-{}", items[0].id)
            })
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            w.click("desktop-shares", cx);
            w.render_frame(cx);
            w.render_frame(cx);
            w.click(key, cx);
            assert!(!w.has_active_dialog(cx));
            assert!(
                rdp_shared_folders::list_for_profile(&view.read(cx).store.app, "id0")
                    .unwrap()
                    .is_empty()
            );
            assert!(folder.is_dir());
        });
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn saved_shares_do_not_reuse_stale_server_status() {
        assert_eq!(
            status_label(false, false, Some(("accepted", None))),
            "Saved for the next connection"
        );
        assert_eq!(
            status_label(false, true, Some(("rejected", Some(0x1af)))),
            "Rejected by the server (0x000001AF)"
        );
        assert_eq!(status_label(true, true, None), "等待服务端确认");
    }
}
