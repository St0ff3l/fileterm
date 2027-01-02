//! Complete only user-typed text that the active SSH shell has echoed verbatim.
mod context;
mod matcher;
use super::{Terminal, Workspace, commands, paint, tr};
use crate::ui::{text, unit};
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::{sync::LazyLock, time::Duration};

static INDEX: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/fig-index.json")))
        .expect("generated Fig index")
});
static PACK: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/fig.data"));
static PROMPT: LazyLock<regex::Regex> = LazyLock::new(|| {
    regex::Regex::new(r"^(?:(?:\([^()]+\)\s*)?(?:\[[^\]]+\]|[^\s@]+@[^\s$#%❯]+|(?:bash|zsh|ash|sh)(?:-\d[\d.]*)?)[^\r\n]*?[$#%❯]|\s*[$#%❯❮➜→»›])\s*$").unwrap()
});

#[derive(Default)]
pub(super) struct Suggestions {
    row: u16,
    prompt: String,
    input: String,
    revision: String,
    items: Vec<(String, String)>,
    selected: usize,
    ticket: Option<String>,
    ready: bool,
    shown: bool,
}

fn names(v: &Value) -> impl Iterator<Item = &str> {
    v.as_str()
        .into_iter()
        .chain(v.as_array().into_iter().flatten().filter_map(Value::as_str))
}
fn spec(name: &str) -> Option<std::rc::Rc<Value>> {
    // Expanded subcommands load multiple specs while the user types.
    thread_local! {
        static RECENT: std::cell::RefCell<std::collections::VecDeque<(String, std::rc::Rc<Value>)>> = const {std::cell::RefCell::new(std::collections::VecDeque::new())};
    }
    RECENT.with(|recent| {
        let mut recent = recent.borrow_mut();
        if let Some(index) = recent.iter().position(|(key, _)| key == name) {
            let entry = recent.remove(index)?;
            let value = entry.1.clone();
            recent.push_front(entry);
            return Some(value);
        }
        let spec = std::rc::Rc::new(decode(name)?);
        recent.push_front((name.to_owned(), spec.clone()));
        if recent.len() > 8 {
            recent.pop_back();
        }
        Some(spec)
    })
}

fn decode(name: &str) -> Option<Value> {
    use std::io::Read;
    let row = INDEX.get(name)?;
    let bytes = PACK.get(row[0].as_u64()? as usize..row[1].as_u64()? as usize)?;
    let mut decoded = Vec::new();
    flate2::read::DeflateDecoder::new(bytes)
        .read_to_end(&mut decoded)
        .ok()?;
    serde_json::from_slice(&decoded).ok()
}
fn safe(s: &str) -> bool {
    !s.chars().any(char::is_control)
}
fn add(
    list: &mut Vec<(String, String)>,
    prefix: &str,
    value: &str,
    description: &str,
    quote: Option<char>,
) {
    if list.len() >= 80 || !safe(value) {
        return;
    }
    if let Some(suffix) = context::suffix(prefix, value, quote)
        && !list.iter().any(|v| v.0 == suffix)
    {
        list.push((suffix, format!("{value}   {description}")));
    }
}

fn complete(input: &str, history: &[String], zh: bool) -> (Vec<(String, String)>, Option<bool>) {
    let mut items = vec![];
    let Some(context) = context::parse(input) else {
        return (items, None);
    };
    let token = context.tokens.last().unwrap().as_str();
    let last = context.tokens.len() - 1;
    if last == context.command_index
        && !token.is_empty()
        && context.quote.is_none()
        && spec(token.rsplit('/').next().unwrap_or(token)).is_some()
    {
        let (items, _) = complete(&format!("{input} "), history, zh);
        return (
            items
                .into_iter()
                .map(|(s, label)| (format!(" {s}"), label))
                .collect(),
            None,
        );
    }
    let mut words = context.tokens[context.command_index..last]
        .iter()
        .map(String::as_str);
    let mut paths = token.contains('/').then_some(false);
    if let Some(cmd) = words.next() {
        if cmd == "cd" {
            paths = Some(true);
        }
        if let Some(root) = spec(cmd.rsplit('/').next().unwrap_or(cmd)) {
            let remaining: Vec<String> = words.map(str::to_owned).collect();
            let (matched, mode, preview) =
                matcher::bundled(root.as_ref().clone(), &remaining, token, context.quote);
            if preview {
                let (items, _) = complete(&format!("{input} "), history, zh);
                return (
                    items
                        .into_iter()
                        .map(|(suffix, label)| (format!(" {suffix}"), label))
                        .collect(),
                    None,
                );
            }
            items = matched;
            if cmd != "cd" {
                paths = mode;
            }
        }
    } else if !token.is_empty() {
        for (name, entry) in INDEX
            .as_object()
            .unwrap()
            .iter()
            .filter(|(n, _)| !n.contains('/'))
        {
            add(
                &mut items,
                token,
                name,
                entry[2].as_str().unwrap_or_default(),
                context.quote,
            );
        }
    }
    for command in history {
        if let Some(rest) = command
            .strip_prefix(input)
            .filter(|s| !s.is_empty() && safe(s))
            && items.len() < 80
            && !items.iter().any(|v| v.0 == rest)
        {
            items.push((
                rest.into(),
                format!("{}   {command}", tr(zh, "历史", "History")),
            ));
        }
    }
    (items, paths)
}

impl Terminal {
    fn echoed(&self) -> bool {
        let s = self.screen();
        let (row, col) = s.cursor_position();
        let q = &self.suggestions;
        !q.input.is_empty()
            && self.composition.is_empty()
            && self.search.is_none()
            && row == q.row
            && !s.alternate_screen()
            && s.scrollback() == 0
            && !s.row_wrapped(row)
            && s.contents_between(row, col, row, s.size().1.get())
                .trim()
                .is_empty()
            && s.cursor_line() == format!("{}{}", q.prompt, q.input)
    }
}

impl Workspace {
    fn completion_session(&self, id: &str) -> Option<(&str, &str)> {
        let session = &self.sessions.snapshot["sessions"][id];
        let profile = session["profileId"].as_str()?;
        let item = self.store.profiles.iter().find(|v| v["id"] == profile)?;
        if item["type"] != "ssh"
            || session["connected"] != true
            || session["deviceMode"] == "network-device"
            || item["deviceMode"] == "network-device"
            || item["connectionOverrides"]["terminalCommandCompletion"]
                .as_bool()
                .or_else(|| item["terminalCommandCompletion"].as_bool())
                == Some(false)
        {
            return None;
        }
        Some((profile, session["aiSessionRevision"].as_str()?))
    }

    pub(super) fn observe_completion(&mut self, id: &str, data: &str, typed: bool) {
        let rev = self.completion_session(id).map(|(_, r)| r.to_owned());
        let Some(term) = self.sessions.screens.get_mut(id) else {
            return;
        };
        let mut q = std::mem::take(&mut term.suggestions);
        let Some(revision) = rev else { return };
        if !typed
            || (data != "\x7f" && (!safe(data) || data.chars().count() != 1))
            || term.search.is_some()
        {
            return;
        }
        let s = term.screen();
        let (row, col) = s.cursor_position();
        if s.alternate_screen()
            || s.scrollback() != 0
            || s.row_wrapped(row)
            || !s
                .contents_between(row, col, row, s.size().1.get())
                .trim()
                .is_empty()
        {
            return;
        }
        let line = s.cursor_line();
        if q.prompt.is_empty()
            || q.row != row
            || q.revision != revision
            || !format!("{}{}", q.prompt, q.input).starts_with(&line)
        {
            if !PROMPT.is_match(&line) {
                return;
            }
            q = Suggestions {
                row,
                prompt: line,
                revision,
                ..Default::default()
            };
        }
        if data == "\x7f" {
            q.input.pop();
        } else {
            q.input.push_str(data);
        }
        if q.input.len() > 512 {
            return;
        }
        q.items.clear();
        q.selected = 0;
        q.ready = false;
        q.shown = false;
        q.ticket = None;
        term.suggestions = q;
    }

    pub(super) fn completion_key(&mut self, e: &KeyDownEvent, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.sessions.pane_id() else {
            return false;
        };
        let Some((_, rev)) = self.completion_session(id) else {
            return false;
        };
        let Some(term) = self.active_terminal() else {
            return false;
        };
        if !term.suggestions.shown || term.suggestions.revision != rev || !term.echoed() {
            return false;
        }
        let q = &mut self.active_terminal_mut().unwrap().suggestions;
        if e.keystroke.modifiers != Modifiers::default() {
            *q = Default::default();
            return false;
        }
        let n = q.items.len();
        match e.keystroke.key.as_str() {
            "up" => q.selected = (q.selected + n - 1) % n,
            "down" => q.selected = (q.selected + 1) % n,
            "escape" => *q = Default::default(),
            "tab" => {
                let suffix = q.items[q.selected].0.clone();
                *q = Default::default();
                self.write_input(suffix, true, false, cx);
            }
            _ => return false,
        }
        cx.notify();
        true
    }

    pub(super) fn completion_popup(
        &mut self,
        id: &str,
        area: Size<Pixels>,
        w: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let term = self.sessions.screens.get(id)?;
        if term.suggestions.input.is_empty() {
            return None;
        }
        if self.sessions.pane_id() != Some(id)
            || !self.sessions.focus.is_focused(w)
            || !self.terminal_allowed()
        {
            self.sessions.screens.get_mut(id)?.suggestions = Default::default();
            return None;
        }
        let (profile, rev) = self.completion_session(id)?;
        if !term.echoed() || term.suggestions.revision != rev {
            return None;
        }
        if !term.suggestions.ready {
            let history = self
                .sessions
                .docks
                .get(id)
                .map(|dock| dock.suggestions(profile))
                .unwrap_or_default();
            let session = &self.sessions.snapshot["sessions"][id];
            let q = &mut self.sessions.screens.get_mut(id)?.suggestions;
            let (items, paths) = complete(&q.input, &history, self.zh);
            q.items = items;
            q.ready = true;
            if let Some(folders) = paths
                && let Some(cwd) = session["shellCwd"].as_str().filter(|s| s.starts_with('/'))
                && session["remotePath"] == cwd
                && session["sftpUnavailableReason"].is_null()
                && let Some(context) = context::parse(&q.input)
                && let Some((dir, part)) = context::path_request(&context, cwd)
            {
                let ticket = fileterm_lib::storage::new_id("suggest");
                q.ticket = Some(ticket.clone());
                let app = self.store.app.clone();
                let id = id.to_string();
                let cwd = cwd.to_owned();
                let quote = context.quote;
                cx.spawn(async move |owner, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(160))
                        .await;
                    let Ok(Some(job)) = owner.update(cx, |ws, _| {
                        let term = ws.sessions.screens.get(&id)?;
                        if ws.sessions.pane_id() != Some(&id)
                            || !ws.terminal_allowed()
                            || !term.echoed()
                            || term.suggestions.ticket.as_ref() != Some(&ticket)
                            || ws.completion_session(&id)?.1 != term.suggestions.revision
                            || ws.sessions.snapshot["sessions"][&id]["shellCwd"] != cwd
                        {
                            return None;
                        }
                        Some(ws.store.runtime.spawn(commands::app_list_remote_directory(
                            app,
                            id.clone(),
                            dir,
                        )))
                    }) else {
                        return;
                    };
                    let Ok(Ok(rows)) = job.await else { return };
                    let _ = owner.update(cx, |ws, cx| {
                        if ws.sessions.snapshot["sessions"][&id]["shellCwd"] != cwd {
                            return;
                        }
                        let Some(term) = ws.sessions.screens.get_mut(&id) else {
                            return;
                        };
                        if !term.echoed() || term.suggestions.ticket.as_ref() != Some(&ticket) {
                            return;
                        }
                        for row in rows {
                            let folder = row["type"] == "folder";
                            if folders && !folder {
                                continue;
                            }
                            let Some(name) = row["name"].as_str() else {
                                continue;
                            };
                            if matches!(name, "." | "..")
                                || name.contains('/')
                                || (!part.starts_with('.') && name.starts_with('.'))
                            {
                                continue;
                            }
                            let value = if folder {
                                format!("{name}/")
                            } else {
                                name.into()
                            };
                            add(
                                &mut term.suggestions.items,
                                &part,
                                &value,
                                tr(ws.zh, "路径", "Path"),
                                quote,
                            );
                        }
                        cx.notify();
                    });
                })
                .detach();
            }
        }
        let term = self.sessions.screens.get_mut(id)?;
        let (row, col) = term.screen().cursor_position();
        let q = &mut term.suggestions;
        q.shown = false;
        if q.items.is_empty() {
            return None;
        }
        let width = unit(520.).min(area.width - unit(16.));
        let y = unit(paint::TOP) + px(term.grid.height * row as f32);
        let below = area.height - y - px(term.grid.height) - unit(12.);
        let above = below < y.min(unit(320.));
        let room = if above { y - unit(12.) } else { below };
        if room < unit(64.) || width < unit(100.) {
            return None;
        }
        let count = q
            .items
            .len()
            .min(11)
            .min(((room - unit(10.)) / unit(26.)) as usize);
        let first = (q.selected + 1).saturating_sub(count);
        let height = unit(10. + 26. * count as f32);
        let p = self.palette;
        q.shown = true;
        Some(
            div()
                .id("ssh-completions")
                .absolute()
                .occlude()
                .w(width)
                .h(height)
                .left(
                    (unit(paint::LEFT) + px(term.grid.width * col as f32))
                        .min(area.width - width - unit(8.)),
                )
                .top(if above {
                    y - height - unit(4.)
                } else {
                    y + px(term.grid.height) + unit(4.)
                })
                .bg(p.card)
                .border_1()
                .border_color(p.border)
                .rounded(unit(8.))
                .shadow_lg()
                .p(unit(4.))
                .flex()
                .flex_col()
                .gap(unit(2.))
                .text_size(text(12.))
                .children(q.items.iter().enumerate().skip(first).take(count).map(
                    |(i, (suffix, label))| {
                        let pane = id.to_owned();
                        let revision = q.revision.clone();
                        let input = q.input.clone();
                        let suffix = suffix.clone();
                        div()
                            .id(("ssh-completion", i))
                            .cursor_pointer()
                            .on_mouse_down(
                                MouseButton::Left,
                                cx.listener(move |ws, _, w, cx| {
                                    w.prevent_default();
                                    cx.stop_propagation();
                                    if ws.sessions.pane_id() != Some(pane.as_str())
                                        || !ws.terminal_has_focus(w, cx)
                                        || !ws
                                            .completion_session(&pane)
                                            .is_some_and(|(_, r)| r == revision)
                                        || !ws.active_terminal().is_some_and(|t| {
                                            t.echoed()
                                                && t.suggestions.shown
                                                && t.suggestions.input == input
                                                && t.suggestions
                                                    .items
                                                    .get(i)
                                                    .is_some_and(|item| item.0 == suffix)
                                        })
                                    {
                                        return;
                                    }
                                    ws.active_terminal_mut().unwrap().suggestions =
                                        Default::default();
                                    ws.write_input(suffix.clone(), true, false, cx);
                                }),
                            )
                            .h(unit(24.))
                            .px(unit(8.))
                            .rounded(unit(4.))
                            .when(i == q.selected, |d| d.bg(p.active))
                            .truncate()
                            .child(label.clone())
                    },
                ))
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{PROMPT, complete, context};
    #[test]
    fn shell_only_and_safe_suffixes() {
        assert!(!PROMPT.is_match("Password: "));
        assert!(!PROMPT.is_match("mysql> "));
        assert!(PROMPT.is_match("dev@host:~$ "));
        assert_eq!(
            context::suffix("", "x y;z", None).as_deref(),
            Some("x\\ y\\;z")
        );
        if !super::PACK.is_empty() {
            assert!(
                complete("git che", &[], false)
                    .0
                    .iter()
                    .any(|v| v.0 == "ckout")
            );
            assert!(complete("gi", &[], false).0.iter().any(|v| v.0 == "t"));
            assert!(
                complete("git", &[], false)
                    .0
                    .iter()
                    .any(|v| v.0 == " status")
            );
            assert!(
                complete("env FOO=bar /usr/bin/git che", &[], false)
                    .0
                    .iter()
                    .any(|v| v.0 == "ckout")
            );
            assert!(
                complete("echo ok && git 'che", &[], false)
                    .0
                    .iter()
                    .any(|v| v.0 == "ckout'")
            );
            if super::spec("docker").is_some() {
                for (input, suffix) in [
                    ("docker", " compose"),
                    ("docker compose", " up"),
                    ("docker compose up --", "detach"),
                    ("docker container ", "inspect"),
                    ("env FOO=bar /usr/bin/docker logs --", "follow"),
                ] {
                    assert!(
                        complete(input, &[], false).0.iter().any(|v| v.0 == suffix),
                        "{input}"
                    );
                }
                assert!(
                    !complete("docker logs --tail 10 --", &[], false)
                        .0
                        .iter()
                        .any(|v| v.1.starts_with("--tail "))
                );
                assert!(
                    !complete("docker logs --tail --", &[], false)
                        .0
                        .iter()
                        .any(|v| v.1.starts_with("--follow "))
                );
            }
        }
        assert_eq!(complete("cd fo", &[], false).1, Some(true));
        assert_eq!(complete("sudo -u root cd 'fo", &[], false).1, Some(true));
        assert!(
            complete("ls", &["ls -l".into(), "ls\r".into()], true)
                .0
                .iter()
                .any(|v| v.0 == " -l")
        );
    }
}
