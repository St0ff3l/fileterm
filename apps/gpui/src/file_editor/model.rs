use super::*;
use gpui_kit::component::input::{Rope, RopeExt};
use serde_json::{Value, json};

pub(super) const WHITESPACE: &str = "file-editor.show-whitespace";

#[derive(PartialEq, Eq, Debug)]
pub(super) struct Source {
    identity: Value,
    posix: bool,
}

impl Source {
    pub(super) fn capture(ws: &Workspace, tab: Option<&str>) -> Self {
        let session = tab
            .map(|id| &ws.sessions.snapshot["sessions"][id])
            .unwrap_or(&Value::Null);
        Self {
            identity: json!([
                session["profileId"],
                session["aiSessionRevision"],
                session["fileAccessMode"] == "root"
            ]),
            posix: matches!(
                session["systemMetrics"]["platform"].as_str(),
                Some("linux" | "busybox" | "darwin" | "freebsd")
            ),
        }
    }
    pub(super) fn valid(&self, ws: &Workspace, tab: Option<&str>) -> bool {
        if ws.store.locked {
            return false;
        }
        let Some(id) = tab else {
            return true;
        };
        let session = &ws.sessions.snapshot["sessions"][id];
        session["connected"] == true
            && session["capabilities"]["files"] != false
            && session["sftpUnavailableReason"]
                .as_str()
                .is_none_or(str::is_empty)
            && self.identity == Self::capture(ws, tab).identity
    }
    pub(super) fn crlf(&self, path: &str, text: &str) -> bool {
        preferred_crlf(path, text, self.posix, cfg!(windows))
    }
}

fn preferred_crlf(path: &str, text: &str, posix: bool, windows: bool) -> bool {
    // Match Monaco's majority choice for mixed files. The OS default only
    // matters before the first newline is inserted in a one-line document.
    let lf = text.bytes().filter(|&b| b == b'\n').count();
    let cr = text.bytes().filter(|&b| b == b'\r').count();
    if lf + cr > 0 {
        return cr * 2 > lf + cr - text.matches("\r\n").count();
    }
    let shell = path.rsplit_once('.').is_some_and(|(_, ext)| {
        matches!(
            ext.to_ascii_lowercase().as_str(),
            "sh" | "bash" | "zsh" | "ksh" | "fish"
        )
    }) || text
        .trim_start_matches('\u{feff}')
        .strip_prefix("#!")
        .is_some_and(|first| {
            first
                .split(|c: char| !c.is_alphanumeric() && c != '_')
                .any(|s| matches!(s, "sh" | "bash" | "dash" | "zsh" | "ksh" | "fish"))
        });
    windows && !posix && !shell
}

pub(super) fn normalized(text: &str) -> String {
    text.strip_prefix('\u{feff}')
        .unwrap_or(text)
        .replace("\r\n", "\n")
        .replace('\r', "\n")
}

#[derive(Default)]
pub(super) struct Endings {
    undo: Vec<Rope>,
    redo: Vec<Rope>,
}

impl Document {
    pub(super) fn editable(&self, cx: &App) -> bool {
        self.loaded && !self.loading && !self.saving && self.source_available(cx)
    }
    pub(super) fn source_available(&self, cx: &App) -> bool {
        self.owner
            .upgrade()
            .is_some_and(|owner| self.source.valid(owner.read(cx), self.tab.as_deref()))
    }
    pub(super) fn counts(&self, cx: &App) -> (usize, usize) {
        let text = self.input.read(cx).text();
        let lines = text.lines_len();
        (
            lines,
            text.len_utf16()
                + if self.crlf {
                    lines.saturating_sub(1)
                } else {
                    0
                },
        )
    }
    pub(super) fn cursor(&self, cx: &App) -> (usize, usize) {
        let input = self.input.read(cx);
        let rope = input.text();
        let offset = input.cursor();
        let row = rope.offset_to_point(offset).row;
        let column = rope.offset_to_offset_utf16(offset)
            - rope.offset_to_offset_utf16(rope.line_start_offset(row));
        (row + 1, column + 1)
    }
    pub(super) fn changed(&mut self, cx: &mut Context<Self>) {
        self.saved = None;
        self.refresh_matches(cx);
        cx.notify();
    }
    pub(super) fn ending(&mut self, crlf: bool, w: &mut Window, cx: &mut Context<Self>) {
        if !self.editable(cx) {
            return;
        }
        if self.crlf != crlf {
            self.endings.undo.push(self.input.read(cx).text().clone());
            self.endings.redo.clear();
            self.crlf = crlf;
            self.changed(cx);
        }
        self.input.update(cx, |input, cx| input.focus(w, cx));
    }
    pub(super) fn undo_ending(&mut self, redo: bool, cx: &mut Context<Self>) -> bool {
        if !self.editable(cx) {
            return false;
        }
        let Endings { undo, redo: future } = &mut self.endings;
        let (from, to) = if redo { (future, undo) } else { (undo, future) };
        if from.last() != Some(self.input.read(cx).text()) {
            return false;
        }
        to.push(from.pop().unwrap());
        self.crlf = !self.crlf;
        self.changed(cx);
        true
    }
    pub(super) fn show_saved(&mut self, cx: &mut Context<Self>) {
        self.saved = Some(cx.spawn(async move |doc, cx| {
            cx.background_executor()
                .timer(std::time::Duration::from_secs(2))
                .await;
            let _ = doc.update(cx, |doc, cx| {
                doc.saved = None;
                cx.notify();
            });
        }));
    }

    pub(super) fn finish_reload(
        &mut self,
        result: Result<String, String>,
        encoding: &'static str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.loading = false;
        if !self.dirty(cx) && self.source_available(cx) {
            match result {
                Ok(text) => {
                    if self.finding(cx) {
                        self.close_find(w, cx);
                    }
                    self.input.update(cx, |input, cx| {
                        let contents = normalized(&text);
                        input.set_tab_size(location::indentation(&contents), cx);
                        input.set_value(contents, w, cx);
                        input.focus(w, cx);
                    });
                    self.baseline = self.input.read(cx).text().clone();
                    self.crlf = self.source.crlf(&self.path, &text);
                    self.baseline_crlf = self.crlf;
                    self.endings = Endings::default();
                    self.encoding = if encoding == "utf-8" && text.starts_with('\u{feff}') {
                        "utf-8-bom"
                    } else {
                        encoding
                    };
                    self.original = text;
                    self.loaded = true;
                    self.saved = None;
                    self.error = None;
                }
                Err(e) => self.error = Some(e),
            }
        }
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::{normalized, preferred_crlf};
    #[test]
    fn line_ending_detection_handles_posix_shell_windows_and_mixed_files() {
        assert!(preferred_crlf("a.txt", "text", false, true));
        assert!(!preferred_crlf("a.txt", "", true, true));
        assert!(!preferred_crlf("a.txt", "", false, false));
        assert!(!preferred_crlf("a.BASH", "", false, true));
        assert!(!preferred_crlf(
            "script",
            "\u{feff}#!/usr/bin/env sh",
            false,
            true
        ));
        assert!(preferred_crlf("a.sh", "a\r\n", true, true));
        assert!(!preferred_crlf("a", "a\r\nb\nc\n", false, true));
        assert_eq!(normalized("\u{feff}1\r\n2\r3\n"), "1\n2\n3\n");
    }
}
