use super::*;
use crate::ui::PanelButton as _;
use crate::ui::{text, toggle::Toggle};

fn ready_message(zh: bool, count: usize) -> String {
    if zh {
        format!("已准备 {count} 个文件，可在远端 Ctrl+V 粘贴")
    } else {
        format!("{count} file(s) ready to paste on remote (Ctrl+V)")
    }
}

fn file_size(bytes: u64) -> String {
    for (unit, suffix) in [(1 << 20, "MB"), (1 << 10, "KB")] {
        if bytes >= unit {
            let tenths = (u128::from(bytes) * 10 + u128::from(unit / 2)) / u128::from(unit);
            return format!("{}.{} {suffix}", tenths / 10, tenths % 10);
        }
    }
    format!("{bytes} B")
}

enum Files {
    Pick,
    Drop(Vec<std::path::PathBuf>),
    Download(u64, native_desktop::RemoteClipboardFile),
}

impl Workspace {
    pub(in crate::session::desktop) fn drop_desktop_files(
        &mut self,
        id: &str,
        generation: Option<u32>,
        paths: &ExternalPaths,
        w: &Window,
        cx: &mut Context<Self>,
    ) {
        if paths.paths().is_empty()
            || !self
                .sessions
                .desktop
                .as_ref()
                .is_some_and(|d| d.bounds.get().contains(&w.mouse_position()))
        {
            return;
        }
        self.pick_clipboard_files(
            id.to_owned(),
            generation,
            Files::Drop(paths.paths().to_vec()),
            cx,
        );
    }

    fn clipboard_surface(
        &self,
        id: &str,
        generation: Option<u32>,
        write: bool,
    ) -> Option<&Surface> {
        let d = self.sessions.desktop.as_ref()?;
        let options = self.sessions.desktop_settings.get(id)?;
        let session = &self.sessions.snapshot["sessions"][id];
        if self.store.locked
            || self.sessions.active.as_deref() != Some(id)
            || d.id != id
            || d.size.0 == 0
            || session["connected"] != true
            || session["rdpStandardSecurity"] == true
            || options.connection_busy
            || (write && options.read_only)
        {
            return None;
        }
        d.surface
            .as_ref()
            .filter(|s| !s.closed() && generation == Some(s.generation()))
    }

    fn pick_clipboard_files(
        &mut self,
        id: String,
        generation: Option<u32>,
        files: Files,
        cx: &mut Context<Self>,
    ) {
        let dropped = matches!(files, Files::Drop(_));
        let write = !matches!(files, Files::Download(..));
        if self.clipboard_surface(&id, generation, write).is_none() {
            return;
        }
        let Some(d) = self.sessions.desktop.as_mut() else {
            return;
        };
        let busy = if write {
            &mut d.clipboard.file_busy
        } else {
            &mut d.clipboard.download_busy
        };
        if *busy {
            return;
        }
        *busy = true;
        let next = self.sessions.desktop_settings[&id].next_action();
        cx.notify();
        cx.spawn(async move |view, cx| {
            let _turn = next.await;
            let prompts = view
                .update(cx, |ws, cx| {
                    ws.clipboard_surface(&id, generation, write)?;
                    if ws
                        .sessions
                        .desktop_settings
                        .get_mut(&id)?
                        .connection_error
                        .take()
                        .is_some()
                    {
                        cx.notify();
                    }
                    let save = if let Files::Download(_, file) = &files {
                        Some(crate::services::save::Save::Clipboard.pick(cx, &file.name, None))
                    } else {
                        None
                    };
                    let picker = matches!(files, Files::Pick).then(|| {
                        cx.prompt_for_paths(PathPromptOptions {
                            files: true,
                            directories: false,
                            multiple: true,
                            prompt: None,
                        })
                    });
                    Some((save, picker))
                })
                .ok()
                .flatten();
            let (picked, download) = match (files, prompts) {
                (Files::Download(version, file), Some((Some(save), _))) => (
                    save.await.map(|path| path.map(|target| vec![target.path])),
                    Some((version, file)),
                ),
                (Files::Pick, Some((_, Some(picker)))) => (
                    picker
                        .await
                        .map_err(std::io::Error::other)
                        .and_then(|r| r.map_err(std::io::Error::other)),
                    None,
                ),
                (Files::Drop(paths), Some(_)) => (Ok(Some(paths)), None),
                (_, None) => (Ok(None), None),
                _ => unreachable!(),
            };
            let job = view
                .update(cx, |ws, cx| {
                    let surface = ws
                        .clipboard_surface(&id, generation, download.is_none())?
                        .clone();
                    match picked {
                        Ok(Some(paths)) if !paths.is_empty() => {
                            Some(ws.store.runtime.spawn(async move {
                                if let Some((version, file)) = download {
                                    surface
                                        .download_clipboard_file(
                                            version,
                                            file.index,
                                            paths[0].clone(),
                                        )
                                        .await
                                        .map(|_| 0)
                                } else {
                                    surface.offer_clipboard_files(paths).await
                                }
                            }))
                        }
                        Err(e) => {
                            ws.show_error(e.to_string(), cx);
                            None
                        }
                        _ => None,
                    }
                })
                .ok()
                .flatten();
            let result = if let Some(job) = job {
                job.await.map_err(|e| e.to_string()).and_then(|v| v)
            } else {
                Ok(0)
            };
            let _ = view.update(cx, |ws, cx| {
                let current = ws.clipboard_surface(&id, generation, write).is_some();
                if let Some(d) = ws.sessions.desktop.as_mut().filter(|d| {
                    d.id == id && d.surface.as_ref().map(Surface::generation) == generation
                }) {
                    if write {
                        d.clipboard.file_busy = false;
                    } else {
                        d.clipboard.download_busy = false;
                    }
                    if current {
                        match result {
                            Ok(count) if dropped && count > 0 => {
                                d.show_toast(ready_message(ws.zh, count), cx)
                            }
                            Err(err) => ws.show_error(err, cx),
                            _ => {}
                        }
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }

    pub(super) fn desktop_clipboard_menu(
        &self,
        id: &str,
        rdp: bool,
        ready: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let zh = self.zh;
        let d = self.sessions.desktop.as_ref();
        let surface = d.and_then(|d| d.surface.as_ref());
        let generation = surface.map(Surface::generation);
        #[cfg(test)]
        let preview = d
            .map(|d| d.clipboard.preview_files.clone())
            .unwrap_or_default();
        let surface = surface.cloned();
        let busy = d.is_some_and(|d| d.clipboard.file_busy);
        let downloading = d.is_some_and(|d| d.clipboard.download_busy);
        let options = self.sessions.desktop_settings.get(id);
        let sending = options.is_some_and(|o| o.pending.contains(&Key::Send));
        let receiving = options.is_some_and(|o| o.pending.contains(&Key::Receive));
        let sync = options.is_some_and(|o| o.sync_clipboard);
        let read_only = options.is_none_or(|o| o.read_only);
        let tab = id.to_owned();
        let owner = cx.weak_entity();
        let refresh_tab = tab.clone();
        let refresh_owner = owner.clone();
        let file_tab = tab.clone();
        let file_owner = owner.clone();
        let label = tr(zh, "剪贴板", "Clipboard");
        gpui_kit::base::Popover::new("desktop-clipboard-popover")
            .anchor(Anchor::TopRight)
            .offset(unit(6.))
            .trigger_with(move |open, _, _| {
                let button = p.icon_button("desktop-clipboard")
                    .ghost()
                    .size(unit(24.))
                    .p_0()
                    .map(crate::ui::button_tip(label))
                    .when(open, |b| b.bg(p.accent_muted)).child(icon("app-clipboard", 14., if open {p.highlight} else {p.muted}));
                PopoverTrigger { key: "desktop-clipboard-focus", button, open, disabled: !ready }.into_any_element()
            })
            .on_open_change(move |open, _, cx| {
                let _ = refresh_owner.update(cx, |ws, cx| {
                    let Some(d) = ws.sessions.desktop.as_mut() else { return; };
                    if d.id != refresh_tab || d.surface.as_ref().map(Surface::generation) != generation {
                        return;
                    }
                    d.clipboard.menu_refresh = (*open && rdp).then(|| cx.spawn(async move |view, cx| {
                        loop {
                            cx.background_executor().timer(Duration::from_millis(1500)).await;
                            if view.update(cx, |_, cx| cx.notify()).is_err() {
                                break;
                            }
                        }
                    }));
                });
            })
            .content(move |_, w, cx| {
                let (version, offered, files) = surface
                    .as_ref()
                    .map(Surface::clipboard_files)
                    .unwrap_or_default();
                #[cfg(test)]
                let files = if preview.is_empty() { files } else { preview.clone() };
                let mono = crate::ui::mono(cx);
                let download_owner = file_owner.clone();
                let download_tab = file_tab.clone();
                let act = move |action, w: &mut Window, cx: &mut App| {
                    let _ = owner.update(cx, |ws, cx| {
                        if ws
                            .clipboard_surface(&tab, generation, matches!(action, Action::Send))
                            .is_some()
                        {
                            ws.desktop_action(&tab, action, w, cx);
                        }
                    });
                };
                let toggle = act.clone();
                let send = act.clone();
                let title = tr(zh, "同步剪贴板", "Sync clipboard");
                let button = |key: &'static str, glyph, label: &'static str| {
                    let offer = key == "desktop-clipboard-offer";
                    p.action_button(key)
                        .h(unit(if offer {24.} else {26.}))
                        .px(unit(if offer {8.} else {6.}))
                        .when(offer,|b|b.gap(unit(4.)).flex_none())
                        .text_size(text(11.))
                        .child(icon(glyph, if offer {12.} else {13.}, p.text))
                        .toolbar_label(label)
                };
                div()
                    .id("desktop-clipboard-panel")
                    .test_support()
                    .flex()
                    .flex_col()
                    .gap(unit(6.))
                    .w(unit(278.).min(w.viewport_size().width - unit(24.)))
                    .p(unit(8.))
                    .bg(p.context_menu)
                    .rounded(unit(8.))
                    .border_1()
                    .border_color(p.menu_border)
                    .text_color(p.text)
                    .text_size(text(11.)).line_height(text(16.))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(unit(6.))
                            .child(icon("app-clipboard", 14., p.muted))
                            .child(div().flex_1().child(title))
                            .child(
                                Toggle {
                                    id: "desktop-clipboard-sync".into(),
                                    label: title.into(),
                                    checked: sync,
                                    disabled: !ready,
                                    p,
                                }
                                .on_change(move |_, w, cx| toggle(Action::SyncClipboard, w, cx)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap(unit(6.))
                            .child(
                                button(
                                    "desktop-clipboard-send",
                                    "app-clipboard",
                                    tr(zh, "推送本机剪贴板", "Push local clipboard"),
                                )
                                .flex_1()
                                .disabled(!ready || read_only || sending)
                                .on_click(move |_, w, cx| send(Action::Send, w, cx)),
                            )
                            .child(
                                button(
                                    "desktop-clipboard-receive",
                                    "app-download",
                                    tr(zh, "接收远程文本", "Receive remote text"),
                                )
                                .flex_1()
                                .disabled(!ready || receiving)
                                .on_click(move |_, w, cx| act(Action::Receive, w, cx)),
                            ),
                    )
                    .when(rdp, |panel| {
                        panel
                            .child(
                                div()
                                    .border_t_1()
                                    .border_color(p.border)
                                    .pt(unit(8.))
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .gap(unit(8.))
                                    .child(div().flex().items_center().gap(unit(6.)).child(icon("app-file",13.,p.muted)).child(tr(zh, "RDP 剪贴板文件", "RDP clipboard files")))
                                    .child(
                                        button(
                                            "desktop-clipboard-offer",
                                            "app-upload",
                                            tr(zh, "发送本地文件...", "Send local files..."),
                                        )
                                        .disabled(!ready || read_only || busy)
                                        .on_click(
                                            move |_, _, cx| {
                                                let _ = file_owner.update(cx, |ws, cx| {
                                                    ws.pick_clipboard_files(
                                                        file_tab.clone(),
                                                        generation,
                                                        Files::Pick,
                                                        cx,
                                                    )
                                                });
                                            },
                                        ),
                                    ),
                            )
                            .when(offered > 0, |panel| {
                                panel.child(div().px(unit(6.)).py(unit(4.)).rounded(unit(4.)).bg(p.accent_muted).text_color(p.highlight).child(ready_message(zh,offered)))
                            })
                            .when(files.is_empty(), |panel| {
                                panel.child(div().text_color(p.faint).child(tr(
                                    zh,
                                    "远程复制的文件可在此下载；本地文件可拖到画布发送。",
                                    "Download remote files here, or drag local files onto the canvas to send.",
                                )))
                            })
                            .when(!files.is_empty(), |panel| {
                                panel.child(
                                    div()
                                        .id("desktop-clipboard-files")
                                        .flex()
                                        .flex_col()
                                        .gap(unit(4.))
                                        .max_h(unit(140.))
                                        .overflow_y_scroll()
                                        .children(files.into_iter().map(|file| {
                                            let owner = download_owner.clone();
                                            let id = download_tab.clone();
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap(unit(6.)).px(unit(6.)).py(unit(4.))
                                                .border_1().border_color(p.border).rounded(unit(4.))
                                                .bg(p.bg.blend(p.context_menu.opacity(0.35)).blend(p.accent.opacity(0.045)))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .truncate()
                                                        .id(("desktop-clipboard-filename",file.index as usize))
                                                        .tooltip({let name=file.name.clone();move |w,cx|crate::ui::compact_tip(name.clone(),w,cx)})
                                                        .child(file.name.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .font(mono.clone()).text_color(p.faint)
                                                        .child(file_size(file.size)),
                                                )
                                                .when(!file.is_directory, |row| {
                                                    row.child(
                                                        p.action_button((
                                                            "desktop-clipboard-download",
                                                            file.index as usize,
                                                        ))
                                                        .ghost()
                                                        .h(unit(24.))
                                                        .text_size(text(11.))
                                                        .toolbar_label(tr(zh, "下载", "Download"))
                                                        .disabled(!ready || downloading)
                                                        .on_click(move |_, _, cx| {
                                                            let _ = owner.update(cx, |ws, cx| {
                                                                ws.pick_clipboard_files(
                                                                    id.clone(),
                                                                    generation,
                                                                    Files::Download(version, file.clone()),
                                                                    cx,
                                                                )
                                                            });
                                                        }),
                                                    )
                                                })
                                        })),
                                )
                            })
                    })
            })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn clipboard_sizes_match_toolbar_units_and_half_rounding() {
        assert_eq!(super::file_size(1023), "1023 B");
        assert_eq!(super::file_size(1280), "1.3 KB");
        assert_eq!(super::file_size(1 << 30), "1024.0 MB");
    }
    #[gpui_kit::test]
    fn replaced_file_notice_gets_a_full_timeout(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        use std::time::Duration;
        let (view, cx, root) = crate::visual::open_workspace(cx);
        super::super::tests::ready_desktop(&view, cx);
        for count in [1, 3] {
            cx.update(|_, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions
                        .desktop
                        .as_mut()
                        .unwrap()
                        .show_toast(super::ready_message(true, count), cx)
                })
            });
            cx.run_until_parked();
            cx.executor().advance_clock(Duration::from_millis(2799));
            cx.run_until_parked();
            cx.update(|w, cx| {
                w.render_frame(cx);
                assert!(w.try_find("desktop-toast").is_some());
            });
        }
        cx.executor().advance_clock(Duration::from_millis(1));
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.try_find("desktop-toast").is_none());
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn clipboard_menu_only_offers_files_for_nonstandard_rdp(cx: &mut gpui_kit::TestAppContext) {
        use gpui_kit::test::TestWindowExt;
        for (protocol, standard) in [("vnc", false), ("rdp", false), ("rdp", true)] {
            let (view, cx, root) = crate::visual::open_workspace(cx);
            super::super::tests::ready_desktop(&view, cx);
            cx.update(|w, cx| {
                view.update(cx, |ws, cx| {
                    ws.sessions.tabs[0]["sessionType"] = protocol.into();
                    ws.sessions.snapshot["sessions"]["terminal-demo"]["rdpStandardSecurity"] =
                        standard.into();
                    cx.notify();
                });
                w.render_frame(cx);
                if standard {
                    assert!(w.try_find("desktop-clipboard").is_none());
                } else {
                    w.click("desktop-clipboard", cx);
                    w.render_frame(cx);
                    assert!(w.try_find("desktop-clipboard-panel").is_some());
                    assert!(w.try_find("desktop-clipboard-send").is_some());
                    assert!(w.try_find("desktop-clipboard-receive").is_some());
                    assert_eq!(
                        w.try_find("desktop-clipboard-offer").is_some(),
                        protocol == "rdp"
                    );
                    assert_eq!(
                        view.read(cx)
                            .sessions
                            .desktop
                            .as_ref()
                            .unwrap()
                            .clipboard
                            .menu_refresh
                            .is_some(),
                        protocol == "rdp"
                    );
                    w.click("desktop-clipboard", cx);
                    w.render_frame(cx);
                    assert!(
                        view.read(cx)
                            .sessions
                            .desktop
                            .as_ref()
                            .unwrap()
                            .clipboard
                            .menu_refresh
                            .is_none()
                    );
                }
            });
            std::fs::remove_dir_all(root).unwrap();
        }
    }
}
