#[cfg(all(test, target_os = "macos"))]
mod previews;

use super::{Entry, Operation, Panel, Side, Side::*, Workspace, icon, tr};
use crate::ui::PanelButton as _;
use crate::ui::{text, unit};
use fileterm_lib::commands::{self, BookmarkAction};
use gpui_kit::{
    component::{
        Disableable, Sizable, WindowExt,
        button::{ButtonCustomVariant, ButtonVariant, ButtonVariants},
    },
    prelude::*,
    *,
};
use serde_json::{Value, json};

impl Panel {
    pub(super) fn scope(&self, side: Side) -> String {
        if side == Local {
            "local".into()
        } else {
            format!("remote:{}", self.profile)
        }
    }
    pub(super) fn load_bookmarks(&mut self, ws: &Workspace, cx: &mut Context<Self>) {
        if cfg!(test) || ws.store.locked {
            return;
        }
        self.fetch_bookmarks(ws.store.app.clone(), ws.store.runtime.handle().clone(), cx);
    }
    fn fetch_bookmarks(
        &mut self,
        app: fileterm_lib::runtime::AppHandle,
        runtime: tokio::runtime::Handle,
        cx: &mut Context<Self>,
    ) {
        self.bookmark_request += 1;
        self.bookmark_busy = true;
        let request = self.bookmark_request;
        let remote = self.scope(Remote);
        let job = runtime.spawn_blocking(move || {
            ["local".into(), remote].map(|scope| {
                commands::app_get_path_bookmarks(app.clone(), scope)
                    .map(|entries| entries.into_iter().map(|e| json!(e)).collect::<Vec<_>>())
                    .map_err(|e| e.to_string())
            })
        });
        cx.spawn(async move |panel, cx| {
            let result = job.await;
            let _ = panel.update(cx, |panel, cx| {
                if panel.bookmark_request != request {
                    return;
                }
                panel.bookmark_busy = false;
                if panel
                    .owner
                    .upgrade()
                    .is_none_or(|ws| ws.read(cx).store.locked)
                {
                    return;
                }
                match result {
                    Ok(rows) => {
                        for (side, list) in [Local, Remote].into_iter().zip(rows) {
                            match list {
                                Ok(entries) => panel[side].bookmarks = entries,
                                Err(e) => panel.feedback = Some(Err(e)),
                            }
                        }
                    }
                    Err(e) => panel.feedback = Some(Err(e.to_string())),
                }
                cx.notify();
            });
        })
        .detach();
    }
    pub(super) fn update_bookmark(
        &mut self,
        side: Side,
        item: Value,
        action: BookmarkAction,
        cx: &mut Context<Self>,
    ) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        let scope = self.scope(side);
        if !self.current(ws)
            || !self.available(side)
            || self.bookmark_busy
            || (side == Remote && self.profile.is_empty())
            || item["scope"] != scope
            || item["path"]
                .as_str()
                .is_none_or(|s| s.is_empty() || s.starts_with("fileterm:"))
        {
            return;
        }
        #[cfg(test)]
        if !self.bookmark_hold {
            return;
        }
        let Ok(bookmark) = serde_json::from_value(item) else {
            return;
        };
        let message = match action {
            BookmarkAction::Add => tr(self.zh, "已收藏", "Bookmarked"),
            BookmarkAction::Remove => tr(self.zh, "已移除收藏", "Bookmark removed"),
            _ => tr(self.zh, "已更新顺序", "Order updated"),
        };
        self.bookmark_request += 1;
        self.bookmark_busy = true;
        self.feedback = None;
        let request = self.bookmark_request;
        #[cfg(test)]
        if self.bookmark_hold {
            cx.notify();
            return;
        }
        let app = ws.store.app.clone();
        let job = ws.store.runtime.spawn_blocking(move || {
            commands::app_update_path_bookmark(app, scope, action, bookmark)
        });
        cx.spawn(async move |panel, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|v| v.map_err(|e| e.to_string()));
            let _ = panel.update(cx, |panel, cx| {
                panel.finish_bookmark(
                    request,
                    side,
                    message,
                    result.map(|entries| entries.into_iter().map(|e| json!(e)).collect()),
                    cx,
                );
            });
        })
        .detach();
        cx.notify();
    }
    fn finish_bookmark(
        &mut self,
        request: u64,
        side: Side,
        message: &'static str,
        result: Result<Vec<Value>, String>,
        cx: &mut Context<Self>,
    ) {
        if self.bookmark_request != request || !self.bookmark_busy {
            return;
        }
        self.bookmark_busy = false;
        let locked = self
            .owner
            .upgrade()
            .is_none_or(|owner| owner.read(cx).store.locked);
        let success = result.is_ok();
        if !locked {
            match result {
                Ok(entries) => {
                    self[side].bookmarks = entries;
                    self.feedback = Some(Ok(message.into()));
                }
                Err(e) => self.feedback = Some(Err(e)),
            }
        }
        if (success || locked)
            && let Some((window, dialog)) = self.bookmark_confirmation.take()
        {
            cx.defer(move |cx| {
                let _ = window.update(cx, |_, w, cx| w.close_dialog_by_id(dialog, cx));
            });
        }
        cx.notify();
    }
    pub(super) fn bookmark_button(
        &self,
        side: Side,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let p = self.palette;
        let added = self[side]
            .bookmarks
            .iter()
            .any(|e| e["path"] == self[side].path);
        p.icon_button(format!("{}-bookmark", side.name()))
            .custom(
                ButtonCustomVariant::new(cx)
                    .foreground(p.faint)
                    .hover(p.hover),
            )
            .w(unit(20.))
            .h(unit(20.))
            .p_0()
            .child(icon(
                "app-star",
                13.,
                if added { p.warning } else { p.faint },
            ))
            .accessibility_label(tr(self.zh, "路径收藏", "Bookmarks"))
            .disabled(!self.available(side) || side == Remote && self.profile.is_empty())
            .on_click(cx.listener(move |panel, _, w, cx| panel.show_bookmarks(side, w, cx)))
    }
    pub(super) fn show_bookmarks(&mut self, side: Side, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if !self.current(ws) || !self.available(side) {
            return;
        }
        self.feedback = None;
        if !self.bookmark_busy && !cfg!(test) {
            self.fetch_bookmarks(ws.store.app.clone(), ws.store.runtime.handle().clone(), cx);
        }
        let zh = self.zh;
        let panel = cx.weak_entity();
        let dialog_panel = panel.clone();
        let scope = self.scope(side);
        let content = cx.new(|cx: &mut Context<Bookmarks>| {
            if let Some(panel) = panel.upgrade() {
                cx.observe(&panel, |_, _, cx| cx.notify()).detach();
            }
            Bookmarks { panel, scope, side }
        });
        w.open_dialog(cx, move |d, w, cx| {
            let busy = dialog_panel
                .upgrade()
                .is_some_and(|panel| panel.read(cx).bookmark_busy);
            crate::ui::confirm::panel_dialog(d, *cx.global::<crate::Palette>(), w, 600.)
                .title(crate::ui::confirm::closable_heading(
                    *cx.global::<crate::Palette>(),
                    tr(zh, "路径收藏", "Bookmarks"),
                    Some("app-star"),
                    busy,
                ))
                .child(content.clone())
                .keyboard(!busy)
                .overlay_closable(!busy)
                .on_cancel(move |_, _, _| !busy)
        });
        cx.notify();
    }
}

struct Bookmarks {
    panel: WeakEntity<Panel>,
    scope: String,
    side: Side,
}

impl Bookmarks {
    fn remove(&self, item: Value, w: &mut Window, cx: &mut Context<Self>) {
        let Some(panel) = self.panel.upgrade() else {
            return;
        };
        let zh = panel.read(cx).zh;
        let panel = self.panel.clone();
        let side = self.side;
        let scope = self.scope.clone();
        let cancel = cx.focus_handle();
        let initial = cancel.clone();
        w.open_alert_dialog(cx, move |dialog, w, cx| {
            let owner = panel.upgrade();
            let state = owner.as_ref().map(|p| p.read(cx));
            let valid = state.is_some_and(|p| {
                p.scope(side) == scope
                    && p.available(side)
                    && p.owner
                        .upgrade()
                        .is_some_and(|owner| p.current(owner.read(cx)))
                    && p[side]
                        .bookmarks
                        .iter()
                        .any(|entry| entry["id"] == item["id"])
            });
            let busy = state.is_some_and(|p| p.bookmark_busy);
            let error = state
                .and_then(|p| p.feedback.as_ref())
                .and_then(|result| result.as_ref().err())
                .cloned();
            let target = item.clone();
            let panel = panel.clone();
            let cancel_panel = panel.clone();
            crate::ui::confirm::action(
                dialog,
                cx,
                tr(zh, "取消收藏", "Remove bookmark"),
                Some(item["path"].as_str().unwrap_or_default().to_owned()),
            )
            .in_window(w)
            .cancel_focus(initial.clone())
            .ok_variant(ButtonVariant::Danger)
            .ok_text(tr(zh, "取消收藏", "Remove bookmark"))
            .cancel_text(tr(zh, "取消", "Cancel"))
            .ok_disabled(!valid)
            .submitting(busy)
            .when_some(error, |dialog, error| {
                dialog.child(
                    crate::interaction::modal_error(*cx.global::<crate::Palette>(), error)
                        .id("bookmark-remove-error")
                        .test_support(),
                )
            })
            .on_cancel(move |_, w, cx| {
                if busy {
                    return false;
                }
                let dialog = w.active_dialog(cx);
                let _ = cancel_panel.update(cx, |panel, _| {
                    if panel
                        .bookmark_confirmation
                        .as_ref()
                        .is_some_and(|(_, id)| Some(*id) == dialog)
                    {
                        panel.bookmark_confirmation = None;
                    }
                });
                true
            })
            .on_ok(move |_, w, cx| {
                if let Some(dialog) = w.active_dialog(cx) {
                    let _ = panel.update(cx, |panel, cx| {
                        if !panel.bookmark_busy {
                            panel.update_bookmark(side, target.clone(), BookmarkAction::Remove, cx);
                            if panel.bookmark_busy {
                                panel.bookmark_confirmation = Some((w.window_handle(), dialog));
                                w.refresh();
                            }
                        }
                    });
                }
                false
            })
        });
        cancel.focus(w, cx);
    }
}

impl Render for Bookmarks {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(panel) = self.panel.upgrade() else {
            return div();
        };
        let panel = panel.read(cx);
        let side = self.side;
        let (p, zh) = (panel.palette, panel.zh);
        if panel.scope(side) != self.scope
            || panel
                .owner
                .upgrade()
                .is_none_or(|o| !panel.current(o.read(cx)))
        {
            return div();
        }
        let pane = &panel[side];
        let path = pane.path.clone();
        let name = path
            .rsplit(['/', '\\'])
            .find(|s| !s.is_empty())
            .unwrap_or(&path);
        let item = json!({"id":"","name":name,"path":path,"scope":self.scope,"type":"folder"});
        let busy = panel.bookmark_busy || !panel.available(side);
        let added = pane.bookmarks.iter().any(|e| e["path"] == path);
        let add = tr(zh, "收藏当前目录", "Bookmark this path");
        let saved = tr(zh, "已收藏当前目录", "Bookmarked");
        let size = crate::ui::button::Size::Panel;
        let reserve = size
            .label(add)
            .width(p, w)
            .max(size.label(saved).width(p, w));
        let disabled = busy || path.is_empty() || path.starts_with("fileterm:");
        let mut body = div()
            .min_w_0()
            .flex()
            .flex_col()
            .gap(unit(8.))
            .text_size(text(12.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .flex_wrap()
                    .gap(unit(6.))
                    .border_1()
                    .border_color(p.border)
                    .p(unit(12.))
                    .rounded(unit(8.))
                    .child(
                        div()
                            .min_w_0()
                            .flex_1()
                            .flex()
                            .flex_col()
                            .text_color(p.muted)
                            .child(tr(zh, "当前目录", "Current folder"))
                            .child(div().text_color(p.text).truncate().child(path.clone())),
                    )
                    .child(
                        p.action_button("bookmark-current")
                            // The secondary variant already reserves a border on both sides.
                            .when(!added, |b| {
                                b.primary().border_1().border_color(p.accent.opacity(0.))
                            })
                            .disabled(disabled || added)
                            .accessibility_label(if added { saved } else { add })
                            .h(unit(32.))
                            .px(unit(12.))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .gap(unit(6.))
                                    .w(reserve + unit(14. + 6.))
                                    .child(icon(
                                        if added { "app-check" } else { "app-plus" },
                                        14.,
                                        if added { p.text } else { p.on_accent },
                                    ))
                                    .child(size.label(if added { saved } else { add })),
                            )
                            .on_click(cx.listener(move |b, _, _, cx| {
                                let _ = b.panel.update(cx, |panel, cx| {
                                    if panel[side].path == item["path"] {
                                        panel.update_bookmark(
                                            side,
                                            item.clone(),
                                            BookmarkAction::Add,
                                            cx,
                                        );
                                    }
                                });
                            })),
                    )
                    .child(
                        p.action_button("bookmark-default")
                            .disabled(disabled || panel.profile.is_empty())
                            .panel_label(tr(zh, "设为默认目录", "Set as default directory"))
                            .on_click(cx.listener(move |b, _, w, cx| {
                                let _ = b.panel.update(cx, |panel, cx| {
                                    if panel[side].path == path && panel.scope(side) == b.scope {
                                        panel.run(Operation::Default(side), w, cx);
                                    }
                                });
                            })),
                    ),
            );
        let mut list = div().flex().flex_col().gap(unit(4.));
        for (i, row) in pane.bookmarks.iter().enumerate() {
            let Some(entry) = Entry::parse(side, "", row) else {
                continue;
            };
            let target = entry.clone();
            let mut line = div().flex().items_center().gap(unit(4.)).child(
                div()
                    .id(("bookmark-open", i))
                    .role(Role::Button)
                    .aria_label(entry.name.clone())
                    .tab_index(0)
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .gap(unit(8.))
                    .p(unit(6.))
                    .rounded(unit(4.))
                    .child(p.file_icon(&entry.path, entry.folder, false, 15.))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(entry.name.clone()))
                            .child(
                                div()
                                    .truncate()
                                    .text_color(p.muted)
                                    .text_size(text(11.))
                                    .child(entry.path),
                            ),
                    )
                    .when(!busy, |d| {
                        d.cursor_pointer()
                            .hover(|s| s.bg(p.hover))
                            .on_click(cx.listener(move |b, _, w, cx| {
                                let _ = b.panel.update(cx, |panel, cx| {
                                    if panel.scope(side) != b.scope || !panel.available(side) {
                                        return;
                                    }
                                    w.close_dialog(cx);
                                    if target.folder {
                                        panel.open_path(side, target.path.clone(), w, cx);
                                    } else {
                                        panel.run(Operation::Read(side, target.clone()), w, cx);
                                    }
                                });
                            }))
                    })
                    .test_support(),
            );
            for (index, (label, glyph, off)) in [
                (tr(zh, "上移", "Move up"), "app-arrow-up", i == 0),
                (
                    tr(zh, "下移", "Move down"),
                    "app-arrow-down",
                    i + 1 == pane.bookmarks.len(),
                ),
                (tr(zh, "移除", "Remove"), "app-trash", false),
            ]
            .into_iter()
            .enumerate()
            {
                let item = row.clone();
                line = line.child(
                    p.icon_button(("bookmark-action", 3 * i + index))
                        .ghost()
                        .small()
                        .disabled(busy || off)
                        .map(crate::ui::button_tip(label))
                        .accessibility_label(format!("{label} · {}", entry.name))
                        .child(icon(
                            glyph,
                            13.,
                            if index == 2 { p.danger } else { p.muted },
                        ))
                        .on_click(cx.listener(move |b, _, w, cx| {
                            if index == 2 {
                                b.remove(item.clone(), w, cx);
                            } else {
                                let _ = b.panel.update(cx, |panel, cx| {
                                    panel.update_bookmark(
                                        side,
                                        item.clone(),
                                        if index == 0 {
                                            BookmarkAction::Up
                                        } else {
                                            BookmarkAction::Down
                                        },
                                        cx,
                                    )
                                });
                            }
                        })),
                );
            }
            list = list.child(line);
        }
        if pane.bookmarks.is_empty() {
            list = list.child(div().p(unit(16.)).text_color(p.muted).child(
                if panel.bookmark_busy {
                    tr(zh, "正在读取收藏…", "Loading bookmarks…")
                } else {
                    tr(zh, "暂无收藏路径", "No bookmarks yet")
                },
            ));
        }
        if let Some(result) = &panel.feedback {
            let (value, color) = match result {
                Ok(s) => (s, p.success),
                Err(e) => (e, p.danger),
            };
            body = body.child(div().text_color(color).child(value.clone()));
        }
        body.child(crate::scroll::bounded(
            "file-bookmarks",
            (crate::ui::design(w.viewport_size().height) - 260.).clamp(100., 360.),
            list,
            p,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::{Local, Remote};
    use gpui_kit::{component::WindowExt, test::TestWindowExt};
    #[gpui_kit::test]
    fn bookmark_dialog_keeps_scopes_and_requires_removal_confirmation(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w,cx|{
            let panel=super::super::tests::fixture_panel(&ws,w,cx);
            panel.update(cx,|p,cx|{
                p.remote.bookmarks=vec![serde_json::json!({"name":"draft","type":"file","path":"/foo/draft","id":"id","scope":p.scope(Remote)})];
                p.show_bookmarks(Remote,w,cx);
            });
            w.render_frame(cx);
            assert_eq!(w.find(("bookmark-open",0usize)).label(),Some("draft"));
            w.click(("bookmark-action",2usize),cx);
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            w.click("cancel",cx);
            w.render_frame(cx);
            assert_eq!(panel.read(cx).remote.bookmarks.len(),1);
            assert!(panel.read(cx).local.bookmarks.is_empty());
            w.close_dialog(cx);
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn bookmark_removal_waits_and_retries_without_closing_parent(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        let panel = cx.update(|w, cx| {
            let panel = super::super::tests::fixture_panel(&ws, w, cx);
            panel.update(cx, |p, cx| {
                p.bookmark_hold = true;
                p.remote.bookmarks = vec![serde_json::json!({"name":"draft","type":"file","path":"/foo/draft","id":"id","scope":p.scope(Remote)})];
                p.show_bookmarks(Remote, w, cx);
            });
            w.render_frame(cx);
            let parent = w.active_dialog(cx).unwrap();
            w.click(("bookmark-action", 2usize), cx);
            w.render_frame(cx);
            assert_ne!(w.active_dialog(cx), Some(parent));
            panel
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(panel.read(cx).current(ws.read(cx)));
            assert!(panel.read(cx).available(Remote));
            assert_ne!(w.find("ok").disabled(), Some(true));
            let confirmation = w.active_dialog(cx);
            w.click("ok", cx);
            w.render_frame(cx);
            assert!(panel.read(cx).bookmark_busy);
            assert_eq!(w.active_dialog(cx), confirmation);
            w.press("escape", cx);
            w.render_frame(cx);
            assert_eq!(w.active_dialog(cx), confirmation);
            let request = panel.read(cx).bookmark_request;
            panel.update(cx, |p, cx| {
                p.finish_bookmark(request - 1, Remote, "removed", Err("stale".into()), cx);
                assert!(p.bookmark_busy);
                p.finish_bookmark(
                    request,
                    Remote,
                    "removed",
                    Err("synthetic failure".into()),
                    cx,
                );
            });
            w.render_frame(cx);
            assert!(w.try_find("bookmark-remove-error").is_some());
            assert_eq!(panel.read(cx).remote.bookmarks.len(), 1);
            w.click("ok", cx);
            w.render_frame(cx);
            assert!(panel.read(cx).bookmark_busy);
            panel.update(cx, |p, cx| {
                let request = p.bookmark_request;
                p.finish_bookmark(request, Remote, "removed", Ok(vec![]), cx);
            });
        });
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(panel.read(cx).remote.bookmarks.is_empty());
            assert!(w.try_find("bookmark-remove-error").is_none());
            w.close_dialog(cx);
        });
        cx.run_until_parked();
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn default_directory_waits_for_write_and_closes_only_on_success(
        cx: &mut gpui_kit::TestAppContext,
    ) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        let (panel, real_profile) = cx.update(|w, cx| {
            let real_profile = ws.read(cx).store.profiles[0]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            let panel = super::super::tests::fixture_panel(&ws, w, cx);
            panel.update(cx, |p, cx| {
                p.local.path = "/tmp/fileterm-default-fixture".into();
                p.show_bookmarks(Local, w, cx);
            });
            (panel, real_profile)
        });
        let settle = |cx: &mut gpui_kit::VisualTestContext| {
            for _ in 0..100 {
                cx.update(|_, cx| {
                    ws.read(cx).store.runtime.block_on(async {
                        tokio::time::sleep(std::time::Duration::from_millis(10)).await;
                    });
                });
                cx.run_until_parked();
                if cx.update(|_, cx| !panel.read(cx).bookmark_busy) {
                    return;
                }
            }
            panic!("default directory write did not finish");
        };
        cx.run_until_parked();
        cx.update(|w, cx| {
            w.render_frame(cx);
            let dialog = w.active_dialog(cx);
            w.click("bookmark-default", cx);
            w.render_frame(cx);
            assert!(panel.read(cx).bookmark_busy);
            w.press("escape", cx);
            assert_eq!(w.active_dialog(cx), dialog);
        });
        settle(cx);
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            assert!(panel.read(cx).feedback.as_ref().is_some_and(Result::is_err));
            ws.update(cx, |ws, _| {
                ws.sessions.snapshot["sessions"]["terminal-demo"]["profileId"] =
                    real_profile.clone().into();
            });
            panel.update(cx, |p, _| p.profile = real_profile.clone());
            w.render_frame(cx);
            w.click("bookmark-default", cx);
            assert!(panel.read(cx).bookmark_busy);
            panel.update(cx, |p, _| p.local.listing += 1);
        });
        settle(cx);
        cx.update(|w, cx| {
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx));
            assert!(!panel.read(cx).bookmark_busy);
            let profiles =
                fileterm_lib::storage::read_json_array(&ws.read(cx).store.app, "profiles.json")
                    .unwrap();
            let profile = profiles.iter().find(|p| p["id"] == real_profile).unwrap();
            assert_eq!(profile["localPath"], "/tmp/fileterm-default-fixture");
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
