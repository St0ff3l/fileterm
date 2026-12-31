use super::*;

pub(super) fn rules(zh: bool) -> Vec<Choice> {
    choices(&[
        ("local", tr(zh, "本地 (−L)", "Local (-L)")),
        ("remote", tr(zh, "远程 (−R)", "Remote (-R)")),
        ("dynamic", tr(zh, "动态 (−D)", "Dynamic (-D)")),
    ])
}
pub(super) fn kinds(tunnel: bool, ssh_only: bool, zh: bool) -> Vec<Choice> {
    if ssh_only {
        choices(&[("ssh", tr(zh, "SSH 隧道", "SSH tunnel"))])
    } else if tunnel {
        choices(&[
            ("ssh", tr(zh, "SSH 隧道", "SSH tunnel")),
            ("http", tr(zh, "HTTP 隧道", "HTTP tunnel")),
        ])
    } else {
        choices(&[
            ("socks5", tr(zh, "SOCKS5 代理", "SOCKS5 proxy")),
            ("http", "HTTP CONNECT"),
        ])
    }
}
pub(super) fn hosts(ws: &Workspace, current: &str) -> Vec<Choice> {
    let zh = ws.zh;
    let mut hosts = choices(&[("", tr(zh, "不独立运行", "No standalone connection"))]);
    hosts.extend(
        ws.store
            .profiles
            .iter()
            .filter(|p| p["type"] == "ssh")
            .map(|p| Choice(field(p, "id").to_owned(), field(p, "name").to_owned())),
    );
    if !hosts.iter().any(|item| item.0 == current) {
        hosts.push(Choice(
            current.to_string(),
            tr(
                zh,
                "关联的 SSH 连接已不存在",
                "Associated SSH connection is missing",
            )
            .into(),
        ));
    }
    hosts
}

fn relabel(control: &Picker, items: Vec<Choice>, w: &mut Window, cx: &mut App) {
    let key = selected(control, cx).to_owned();
    control.update(cx, |picker, cx| {
        picker.set_items(MenuItems::from(items), w, cx);
        picker.set_selected_value(&key, w, cx);
    });
}

impl Route {
    pub(super) fn refresh_locale(
        &mut self,
        zh: bool,
        hosts: Vec<Choice>,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let validation = self.error.is_some() && self.draft(cx).err() == self.error.as_deref();
        self.zh = zh;
        relabel(&self.kind, kinds(self.tunnel, self.ssh_only, zh), w, cx);
        relabel(&self.connection, hosts, w, cx);
        for rule in &self.rules {
            relabel(&rule.kind, rules(zh), w, cx);
            rule.name.update(cx, |input, cx| {
                input.set_placeholder(tr(zh, "规则名称", "Rule name"), w, cx)
            });
        }
        if self.saved {
            self.secret.update(cx, |input, cx| {
                input.set_placeholder(
                    tr(zh, "留空保持不变", "Leave blank to keep existing"),
                    w,
                    cx,
                )
            });
        }
        if validation {
            self.error = self.draft(cx).err().map(str::to_owned);
        }
        cx.notify();
    }
}
