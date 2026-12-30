//! User-initiated authentication for a single file panel. Only the modal owns
//! the password field. Connection profiles supply availability flags, never text.
use super::{FileScope, InputEvent, InputState, Local, Panel, Remote, tr};
use crate::ui::{select::select, text, unit};
use crate::{Workspace, session::MonitorPage};
use fileterm_lib::{commands, sessions::local_files as local};
use gpui_kit::{
    component::{Disableable, WindowExt, button::ButtonVariant},
    prelude::*,
    *,
};
use serde_json::{Value, json};

enum Purpose {
    Elevated { login: String, saved: [bool; 2] },
    Share { path: String, shares: Vec<String> },
}
enum Response {
    Session(Value),
    Directory(local::LocalNetworkShareConnectionResult),
}

enum Origin {
    Files(WeakEntity<Panel>, FileScope),
    Network {
        generation: Value,
        revision: Value,
        profile: Value,
    },
}

struct Target {
    owner: WeakEntity<Workspace>,
    id: String,
    origin: Origin,
}

struct Access {
    target: Target,
    purpose: Purpose,
    user: Entity<InputState>,
    password: Entity<InputState>,
    choice: String,
    zh: bool,
    busy: bool,
    finished: bool,
    error: Option<String>,
}

impl Panel {
    pub(super) fn request_root(&self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(owner) = self.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        if self.root || !self.ssh || !self.available(Remote) || !self.current(ws) {
            return;
        }
        self.access_dialog(elevation(ws, &self.id), w, cx);
    }

    pub(super) fn request_share(&self, path: String, w: &mut Window, cx: &mut Context<Self>) {
        if self
            .owner
            .upgrade()
            .is_some_and(|o| self.current(o.read(cx)))
        {
            self.access_dialog(
                Purpose::Share {
                    path,
                    shares: vec![],
                },
                w,
                cx,
            );
        }
    }

    #[cfg(all(test, windows))]
    pub(super) fn preview_access(&self, name: &str, w: &mut Window, cx: &mut Context<Self>) {
        let purpose = if name == "root-access" {
            Purpose::Elevated {
                login: "demo".into(),
                saved: [false, false],
            }
        } else {
            Purpose::Share {
                path: "smb://nas.example".into(),
                shares: if name == "smb-shares" {
                    vec!["team".into(), "archive".into()]
                } else {
                    vec![]
                },
            }
        };
        let form = self.access_dialog(purpose, w, cx);
        if name == "smb-shares" {
            form.update(cx, |f, cx| {
                f.choice = "team".into();
                cx.notify();
            });
        }
    }
    fn access_dialog(
        &self,
        purpose: Purpose,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<Access> {
        Access::open(
            Target {
                owner: self.owner.clone(),
                id: self.id.clone(),
                origin: Origin::Files(cx.weak_entity(), self.file_scope()),
            },
            self.zh,
            self.user.clone(),
            purpose,
            w,
            cx,
        )
    }
}

fn elevation(ws: &Workspace, id: &str) -> Purpose {
    let session = &ws.sessions.snapshot["sessions"][id];
    let profile = ws
        .store
        .profiles
        .iter()
        .find(|v| v["id"] == session["profileId"])
        .unwrap_or(&Value::Null);
    Purpose::Elevated {
        login: profile["username"].as_str().unwrap_or("-").to_owned(),
        saved: [
            session["hasReusableSudoAuth"] == true || profile["hasSavedSudoPassword"] == true,
            profile["hasSavedSuPassword"] == true,
        ],
    }
}

impl Workspace {
    pub(in crate::session) fn request_network_root(
        &self,
        id: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let session = &self.sessions.snapshot["sessions"][id];
        let target = Target {
            owner: cx.weak_entity(),
            id: id.to_string(),
            origin: Origin::Network {
                generation: session["monitoring"]["generation"].clone(),
                revision: session["aiSessionRevision"].clone(),
                profile: session["profileId"].clone(),
            },
        };
        let user = session["sudoUser"]
            .as_str()
            .filter(|v| !v.is_empty())
            .unwrap_or("root");
        Access::open(target, self.zh, user.into(), elevation(self, id), w, cx);
    }
}

impl Access {
    fn open<V: 'static>(
        target: Target,
        zh: bool,
        name: String,
        purpose: Purpose,
        w: &mut Window,
        cx: &mut Context<V>,
    ) -> Entity<Self> {
        let elevated = matches!(purpose, Purpose::Elevated { .. });
        let form = cx.new(|cx: &mut Context<Access>| {
            let user = cx.new(|cx| {
                InputState::new(w, cx).default_value(if elevated { name } else { String::new() })
            });
            let password = cx.new(|cx| InputState::new(w, cx).masked(true));
            for input in [&user, &password] {
                cx.subscribe_in(input, w, |form, _, event: &InputEvent, w, cx| {
                    if matches!(event, InputEvent::PressEnter { .. }) {
                        form.submit(w, cx);
                    }
                })
                .detach();
            }
            let mut form = Access {
                target,
                purpose,
                user,
                password,
                choice: if elevated {
                    "sudo".into()
                } else {
                    String::new()
                },
                zh,
                busy: false,
                finished: false,
                error: None,
            };
            form.reset_password(w, cx);
            form
        });
        let dialog = w.open_alert_dialog(cx, {
            let form = form.clone();
            move |dialog, w, cx| {
                let state = form.read(cx);
                let busy = state.busy;
                let select_share = state.selecting_share();
                let submit = form.clone();
                let title = if elevated {
                    tr(zh, "启用 root 视角", "Enable root access")
                } else if select_share {
                    tr(zh, "选择 SMB 共享文件夹", "Select an SMB share")
                } else {
                    tr(zh, "连接 SMB 网络共享", "Connect to an SMB share")
                };
                crate::ui::confirm::form(
                    dialog,
                    w,
                    cx,
                    title,
                    Some(if elevated {
                        "app-shield"
                    } else {
                        "manager-app-folder"
                    }),
                    if elevated { 560. } else { 500. },
                    busy,
                )
                .child(form.clone())
                .when(select_share, |dialog| {
                    let change = form.clone();
                    dialog.extra(
                        crate::ui::confirm::dialog_button(
                            cx,
                            *cx.global::<crate::Palette>(),
                            "file-smb-change-user",
                            tr(zh, "更换凭据", "Change credentials"),
                            ButtonVariant::Secondary,
                        )
                        .disabled(busy)
                        .on_click(move |_, w, cx| {
                            change.update(cx, |form, cx| {
                                if !form.busy
                                    && let Purpose::Share { shares, .. } = &mut form.purpose
                                {
                                    shares.clear();
                                    form.choice.clear();
                                    form.error = None;
                                    form.reset_password(w, cx);
                                    cx.notify();
                                }
                            })
                        }),
                    )
                })
                .ok_text(if elevated {
                    tr(zh, "进入 root 视角", "Enable root access")
                } else if select_share {
                    tr(zh, "打开文件夹", "Open folder")
                } else {
                    tr(zh, "连接并打开", "Connect and open")
                })
                .cancel_text(tr(zh, "取消", "Cancel"))
                .on_cancel(move |_, _, _| !busy)
                .on_ok(move |_, w, cx| {
                    submit.update(cx, |form, cx| form.submit(w, cx));
                    false
                })
            }
        });
        if !form.read(cx).selecting_share() {
            let input = if elevated {
                form.read(cx).password.clone()
            } else {
                form.read(cx).user.clone()
            };
            input.update(cx, |s, cx| s.focus(w, cx));
        }
        cx.observe_in(&form, w, move |_, form, w, cx| {
            if form.read(cx).finished {
                w.close_dialog_by_id(dialog, cx);
            }
        })
        .detach();
        form
    }
}

impl Access {
    fn selecting_share(&self) -> bool {
        matches!(&self.purpose,Purpose::Share{shares,..} if !shares.is_empty())
    }
    fn reset_password(&mut self, w: &mut Window, cx: &mut App) {
        let reuse = matches!(&self.purpose,Purpose::Elevated{saved,..} if saved[usize::from(self.choice=="su")]);
        self.password.update(cx, |s, cx| {
            s.set_value("", w, cx);
            s.set_placeholder(
                if reuse {
                    "••••••••••••"
                } else {
                    ""
                },
                w,
                cx,
            );
        });
    }
    fn valid(&self, cx: &App) -> bool {
        let Some(owner) = self.target.owner.upgrade() else {
            return false;
        };
        let ws = owner.read(cx);
        let session = &ws.sessions.snapshot["sessions"][&self.target.id];
        match &self.target.origin {
            Origin::Network {
                generation,
                revision,
                profile,
            } => {
                ws.can_navigate()
                    && !ws.store.locked
                    && ws.sessions.active.as_ref() == Some(&self.target.id)
                    && ws
                        .sessions
                        .inspector
                        .as_ref()
                        .is_some_and(|i| i.page == MonitorPage::Network)
                    && session["connected"] == true
                    && session["remoteFilesLoading"] != true
                    && session["fileAccessMode"] != "root"
                    && session["monitoring"]["generation"] == *generation
                    && session["aiSessionRevision"] == *revision
                    && session["profileId"] == *profile
                    && ws
                        .sessions
                        .tabs
                        .iter()
                        .any(|tab| tab["id"] == self.target.id && tab["sessionType"] == "ssh")
            }
            Origin::Files(panel, scope) => {
                let Some(panel) = panel.upgrade() else {
                    return false;
                };
                let panel = panel.read(cx);
                if !panel.current(ws) || scope.connection != panel.connection {
                    return false;
                }
                match self.purpose {
                    Purpose::Elevated { .. } => {
                        panel.ssh
                            && !panel.root
                            && panel.available(Remote)
                            && session["connected"] == true
                            && session["remoteFilesLoading"] != true
                    }
                    Purpose::Share { .. } => {
                        scope.local == panel.local.listing && panel.available(Local)
                    }
                }
            }
        }
    }
    fn validation(&self, cx: &App) -> Option<&'static str> {
        let zh = self.zh;
        let user = self.user.read(cx).value();
        match &self.purpose {
            Purpose::Elevated { .. }
                if user.trim().is_empty() || !matches!(self.choice.as_str(), "su" | "sudo") =>
            {
                Some(tr(zh, "请输入目标用户", "Enter a target user"))
            }
            Purpose::Share { shares, .. }
                if !shares.is_empty() && !shares.contains(&self.choice) =>
            {
                Some(tr(zh, "请选择一个共享文件夹。", "Select a shared folder."))
            }
            Purpose::Share { .. }
                if user.trim().is_empty() || self.password.read(cx).value().is_empty() =>
            {
                Some(tr(
                    zh,
                    "请输入账号和密码。",
                    "Enter a username and password.",
                ))
            }
            _ => None,
        }
    }
    fn submit(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.finished {
            return;
        }
        if !self.valid(cx) {
            self.reset_password(w, cx);
            self.error = Some(
                tr(
                    self.zh,
                    "连接或目录已变化，请重新打开。",
                    "Connection or directory changed. Reopen this dialog.",
                )
                .into(),
            );
            cx.notify();
            return;
        }
        if let Some(reason) = self.validation(cx) {
            self.error = Some(reason.into());
            cx.notify();
            return;
        }
        // Synthetic tests exercise validation and reply handling without starting a service.
        if cfg!(test) {
            return;
        }
        let Some(owner) = self.target.owner.upgrade() else {
            return;
        };
        let ws = owner.read(cx);
        let name = self.user.read(cx).value().trim().to_owned();
        let password = self.password.read(cx).value().to_string();
        let job = match &self.purpose {
            Purpose::Elevated { .. } => {
                let options = json!({"rootAccessMethod":self.choice,"sudoUser":name,
                    "sudoPassword":password,"useSavedPassword":password.is_empty()});
                let app = ws.store.app.clone();
                let id = self.target.id.clone();
                ws.store.runtime.spawn(async move {
                    commands::app_set_remote_file_access_mode(app, id, "root".into(), Some(options))
                        .await
                        .map(Response::Session)
                })
            }
            Purpose::Share { path, .. } => {
                let path = path.clone();
                let share = self.selecting_share().then(|| self.choice.clone());
                ws.store.runtime.spawn(async move {
                    local::app_connect_local_network_share(path, name, password, share)
                        .await
                        .map(Response::Directory)
                })
            }
        };
        self.busy = true;
        self.error = None;
        cx.notify();
        cx.spawn_in(w, async move |form, cx| {
            let result = job
                .await
                .map_err(|e| e.to_string())
                .and_then(|r| r.map_err(|e| e.to_string()));
            let _ = form.update_in(cx, |form, w, cx| form.reply(result, w, cx));
        })
        .detach();
    }
    fn reply(&mut self, result: Result<Response, String>, w: &mut Window, cx: &mut Context<Self>) {
        self.busy = false;
        if !self.valid(cx) {
            self.finished = true;
        } else {
            match result {
                Err(error) => self.error = Some(error),
                Ok(Response::Session(snapshot)) => {
                    let _ = self.target.owner.update(cx, |ws, cx| {
                        ws.sessions.apply(snapshot, cx);
                        if matches!(self.target.origin, Origin::Network { .. }) {
                            ws.refresh_sockets(cx);
                        }
                    });
                    self.finished = true;
                }
                Ok(Response::Directory(data))
                    if data.kind == "select-share"
                        && !data.shares.is_empty()
                        && !self.selecting_share() =>
                {
                    self.purpose = Purpose::Share {
                        path: data.path,
                        shares: data.shares,
                    };
                    self.choice.clear();
                }
                Ok(Response::Directory(data))
                    if data.kind == "connected" && !data.path.is_empty() =>
                {
                    let Origin::Files(panel, _) = &self.target.origin else {
                        return;
                    };
                    let _ = panel.update(cx, |panel, cx| {
                        if let Some(owner) = panel.owner.upgrade() {
                            let runtime = owner.read(cx).store.runtime.handle().clone();
                            panel.load_local_directory(data.path, runtime, false, w, cx);
                            cx.notify();
                        }
                    });
                    self.finished = true;
                }
                _ => {
                    self.error = Some(
                        tr(
                            self.zh,
                            "无法打开共享文件夹",
                            "Unable to open the shared folder",
                        )
                        .into(),
                    )
                }
            }
        }
        if self.finished {
            self.reset_password(w, cx);
        }
        cx.notify();
    }
}

impl Render for Access {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = *cx.global::<crate::Palette>();
        let zh = self.zh;
        let busy = self.busy;
        let mut content = div()
            .flex()
            .flex_col()
            .min_w_0()
            .pt(unit(6.))
            .gap(unit(8.))
            .text_size(text(12.))
            .text_color(p.text);
        let info = |s: &'static str| div().text_color(p.muted).whitespace_normal().child(s);
        let mut general = crate::ui::confirm::group(p, tr(zh, "常规", "General")).gap(unit(6.));
        let mut auth = crate::ui::confirm::group(p, tr(zh, "认证", "Authentication")).gap(unit(6.));
        let user_label = match &self.purpose {
            Purpose::Elevated { login, .. } => {
                general = general
                    .child(info(tr(
                        zh,
                        "选择 sudo 或 su，输入目标用户和认证密码。目标用户默认 root。",
                        "Choose sudo or su and enter the target user (default root) and password.",
                    )))
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_center()
                            .gap(unit(8.))
                            .p(unit(9.))
                            .bg(p.input)
                            .rounded(unit(4.))
                            .border_1()
                            .border_color(p.border)
                            .child(info(tr(zh, "当前 SSH 登录用户", "SSH login")))
                            .child(div().min_w_0().truncate().child(login.clone())),
                    );
                let method = select(
                    "file-root-method",
                    json!(self.choice),
                    vec![(json!("sudo"), "sudo".into()), (json!("su"), "su".into())],
                    p,
                    cx,
                    |form, value, w, cx| {
                        if !form.busy
                            && let Some(method @ ("sudo" | "su")) = value.as_str()
                            && method != form.choice
                        {
                            form.choice = method.into();
                            form.reset_password(w, cx);
                            form.error = None;
                            cx.notify();
                        }
                    },
                );
                auth = auth
                    .child(tr(zh, "提权方式", "Access method"))
                    .child(method.disabled(busy))
                    .child(info(tr(
                        zh,
                        "sudo/su 的密码要求由服务器 sudo/PAM 策略决定。",
                        "Password requirements depend on the server's sudo/PAM policy.",
                    )));
                tr(zh, "目标用户", "Target user")
            }
            Purpose::Share { path, shares } => {
                let hint = if self.selecting_share() {
                    tr(
                        zh,
                        "账号验证成功，请选择要打开的共享文件夹。",
                        "Authenticated. Choose a share to open.",
                    )
                } else {
                    tr(
                        zh,
                        "账号和密码只用于本次连接，不会保存到连接配置。",
                        "Credentials are used for this connection only.",
                    )
                };
                general = general.child(info(hint)).child(
                    div()
                        .flex()
                        .justify_between()
                        .gap(unit(8.))
                        .child(info(tr(zh, "网络路径", "Network path")))
                        .child(
                            div()
                                .min_w_0()
                                .whitespace_normal()
                                .font_weight(FontWeight::MEDIUM)
                                .child(path.clone()),
                        ),
                );
                if self.selecting_share() {
                    general = general
                        .gap(unit(10.))
                        .pb(unit(14.))
                        .child(tr(zh, "共享文件夹", "Shared folder"))
                        .child(
                            select(
                                "file-smb-share",
                                json!(self.choice),
                                shares.iter().map(|s| (json!(s), s.clone())).collect(),
                                p,
                                cx,
                                |form, value, _, cx| {
                                    if !form.busy
                                        && let Some(name) = value.as_str()
                                    {
                                        form.choice = name.into();
                                        form.error = None;
                                        cx.notify();
                                    }
                                },
                            )
                            .autofocus()
                            .disabled(busy),
                        );
                }
                tr(zh, "账号", "Username")
            }
        };
        content = content.child(general);
        if !self.selecting_share() {
            let password = tr(zh, "认证密码", "Password");
            content = content.child(
                auth.child(user_label)
                    .child(
                        crate::ui::form_input(&self.user, p, w, cx)
                            .id("file-access-user")
                            .accessibility_id("file-access-user")
                            .aria_label(user_label)
                            .disabled(busy),
                    )
                    .child(password)
                    .child(
                        crate::ui::form_input(&self.password, p, w, cx)
                            .id("file-access-password")
                            .accessibility_id("file-access-password")
                            .aria_label(password)
                            .disabled(busy),
                    ),
            );
        }
        content.when(matches!(self.purpose,Purpose::Elevated{..}),|d|d.child(
            div().flex().flex_col().gap(unit(8.)).p(unit(10.)).border_1().border_color(p.outline.opacity(0.25)).bg(p.outline.opacity(0.07))
                .child(tr(zh,"说明","Note")).child(info(tr(zh,"具体认证规则以服务器 sudo/PAM 配置为准。免密时可留空。","Follow the server's sudo/PAM policy. Leave blank for passwordless access.")))
        )).when_some(self.error.clone(), |d, e| {
            d.child(div().text_color(p.danger).child(e))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{Purpose, Response, local};
    use gpui_kit::{component::WindowExt, test::TestWindowExt};

    #[gpui_kit::test]
    fn share_choice_and_stale_reply_never_start_a_connection(cx: &mut gpui_kit::TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let panel = super::super::tests::fixture_panel(&ws, w, cx);
            let form = panel.update(cx, |panel, cx| {
                panel.access_dialog(
                    Purpose::Share {
                        path: "smb://example.test".into(),
                        shares: vec![],
                    },
                    w,
                    cx,
                )
            });
            w.render_frame(cx);
            assert!(w.has_active_dialog(cx));
            form.update(cx, |f, cx| {
                assert!(f.validation(cx).is_some());
                f.user.update(cx, |s, cx| s.set_value("fixture", w, cx));
                f.password
                    .update(cx, |s, cx| s.set_value("synthetic", w, cx));
                assert!(f.validation(cx).is_none());
                f.reply(
                    Ok(Response::Directory(
                        local::LocalNetworkShareConnectionResult {
                            path: "smb://example.test".into(),
                            shares: vec!["scratch".into()],
                            kind: "select-share".into(),
                        },
                    )),
                    w,
                    cx,
                );
                assert!(f.selecting_share() && f.validation(cx).is_some());
                f.choice = "unlisted".into();
                assert!(f.validation(cx).is_some());
                f.choice = "scratch".into();
                assert!(f.validation(cx).is_none());
                f.reply(Err("denied".into()), w, cx);
                assert_eq!(f.error.as_deref(), Some("denied"));
                f.busy = true;
            });
            ws.update(cx, |ws, _| ws.store.locked = true);
            form.update(cx, |f, cx| {
                f.reply(Err("late".into()), w, cx);
                assert!(f.finished && f.password.read(cx).value().is_empty());
            });
        });
        std::fs::remove_dir_all(root).unwrap();
    }

    #[gpui_kit::test]
    fn root_method_has_no_password_value_and_can_be_cancelled(cx: &mut gpui_kit::TestAppContext) {
        let (ws, cx, root) = crate::visual::open_workspace(cx);
        cx.update(|w, cx| {
            let panel = super::super::tests::fixture_panel(&ws, w, cx);
            let form = panel.update(cx, |panel, cx| {
                panel.access_dialog(
                    Purpose::Elevated {
                        login: "synthetic".into(),
                        saved: [true, false],
                    },
                    w,
                    cx,
                )
            });
            w.render_frame(cx);
            form.update(cx, |f, cx| {
                assert_eq!(f.choice, "sudo");
                assert!(f.password.read(cx).value().is_empty());
                f.password
                    .update(cx, |s, cx| s.set_value("synthetic", w, cx));
                f.choice = "su".into();
                f.reset_password(w, cx);
                assert!(f.password.read(cx).value().is_empty());
                f.user.update(cx, |s, cx| s.set_value("", w, cx));
                assert!(f.validation(cx).is_some());
            });
            w.click("cancel", cx);
            w.render_frame(cx);
            assert!(!w.has_active_dialog(cx) && !panel.read(cx).root);
        });
        std::fs::remove_dir_all(root).unwrap();
    }
}
