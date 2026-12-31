use super::{Context, Window, Workspace, json};

pub(in crate::library) struct Saved {
    pub(super) tunnel: bool,
    pub(super) id: String,
    pub(super) editor_revision: Option<String>,
}

impl Workspace {
    pub(super) fn finish_route_save(
        &mut self,
        saved: Saved,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // A committed draft must not reappear as an editable new route after unlock.
        let kind = if saved.tunnel {
            "tunnel-form"
        } else {
            "proxy-form"
        };
        if let Some(index) = self
            .forms
            .iter()
            .position(|form| form.kind == kind && form.handle == Some(w.window_handle()))
        {
            self.forms.remove(index);
            w.remove_window();
        }
        self.library.saved_routes.push(saved);
        self.resume_library(cx);
        cx.notify();
    }

    pub(in crate::library) fn apply_saved_routes(&mut self, cx: &mut Context<Self>) {
        for saved in std::mem::take(&mut self.library.saved_routes) {
            if let Some(revision) = saved.editor_revision.as_deref()
                && self
                    .editor
                    .as_ref()
                    .and_then(|editor| editor.network_revision())
                    == Some(revision)
            {
                self.refresh_editor_routes(Some((saved.tunnel, &json!({"id":saved.id}))), cx);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Page;
    use gpui_kit::test::TestWindowExt;

    #[gpui_kit::test]
    fn committed_route_closes_while_locked_and_refreshes_once(cx: &mut gpui_kit::TestAppContext) {
        let (view, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            view.update(cx, |ws, cx| {
                ws.edit_route(false, &json!({"type":"socks5"}), w, cx);
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let handle = view.read(cx).forms[0].handle.unwrap();
            handle
                .update(cx, |_, w, cx| {
                    w.render_frame(cx);
                    view.update(cx, |ws, cx| {
                        ws.page = Page::Proxies;
                        ws.library.defer_load(Page::Proxies, None);
                        let before = ws.library.revision;
                        ws.store.locked = true;
                        ws.finish_route_save(
                            Saved {
                                tunnel: false,
                                id: "test".into(),
                                editor_revision: None,
                            },
                            w,
                            cx,
                        );
                        assert!(ws.store.locked);
                        assert_eq!(ws.library.revision, before);
                        assert!(ws.forms.is_empty());
                        assert_eq!(ws.library.saved_routes.len(), 1);
                    });
                })
                .unwrap();
        });
        cx.run_until_parked();
        let before = cx.update(|_, cx| {
            view.update(cx, |ws, cx| {
                // Isolate this refresh without stopping the workspace's existing event listeners.
                let mut runtime = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()
                    .unwrap();
                std::mem::swap(&mut ws.store.runtime, &mut runtime);
                let before = ws.library.revision;
                ws.store.locked = false;
                ws.resume_library(cx);
                assert!(ws.library.saved_routes.is_empty());
                assert_eq!(ws.library.revision, before + 1);
                ws.resume_library(cx);
                assert_eq!(ws.library.revision, before + 1);
                std::mem::swap(&mut ws.store.runtime, &mut runtime);
                runtime.block_on(async {
                    tokio::time::timeout(std::time::Duration::from_secs(3), async {
                        while runtime.metrics().num_alive_tasks() != 0 {
                            tokio::task::yield_now().await;
                        }
                    })
                    .await
                    .expect("route refresh did not finish");
                });
                before
            })
        });
        cx.run_until_parked();
        cx.update(|_, cx| {
            let ws = view.read(cx);
            assert!(!ws.library.loading);
            assert_eq!(ws.library.revision, before + 1);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
