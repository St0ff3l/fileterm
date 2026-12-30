use crate::{Workspace, tr, ui::text};
use fileterm_lib::commands;
use gpui_kit::{prelude::*, *};

#[derive(Default)]
pub(crate) struct Links {
    docs: Request,
    release: Request,
}

#[derive(Default)]
struct Request {
    opening: bool,
    error: Option<String>,
}

impl Workspace {
    pub(crate) fn open_docs(&mut self, cx: &mut Context<Self>) {
        self.open_browser("https://github.com/St0ff3l/fileterm".into(), false, cx)
    }

    pub(crate) fn open_browser(&mut self, url: String, release: bool, cx: &mut Context<Self>) {
        let request = if release {
            &mut self.links.release
        } else {
            &mut self.links.docs
        };
        if self.store.locked || request.opening {
            return;
        }
        request.opening = true;
        request.error = None;
        cx.notify();
        let job = self
            .store
            .runtime
            .spawn(commands::app_open_external_url(self.store.app.clone(), url));
        cx.spawn(async move |view, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = view.update(cx, |ws, cx| {
                let request = if release {
                    &mut ws.links.release
                } else {
                    &mut ws.links.docs
                };
                request.opening = false;
                if !ws.store.locked {
                    request.error = result.err().map(|err| {
                        format!(
                            "{}: {err}",
                            tr(ws.zh, "无法打开浏览器", "Could not open browser")
                        )
                    });
                }
                cx.notify();
            });
        })
        .detach();
    }

    pub(super) fn link_feedback(&self, release: bool) -> Option<impl IntoElement + use<>> {
        let request = if release {
            &self.links.release
        } else {
            &self.links.docs
        };
        let message = request.error.clone()?;
        Some(
            div()
                .id(if release {
                    "release-error"
                } else {
                    "docs-error"
                })
                .role(Role::Alert)
                .aria_label(message.clone())
                .min_w_0()
                .truncate()
                .text_size(text(11.5))
                .line_height(text(18.))
                .text_color(self.palette.danger)
                .child(message)
                .test_support(),
        )
    }
}
