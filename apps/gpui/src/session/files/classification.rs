//! File presentation and editor eligibility mirror file-kind.ts, file-time.ts
//! and getRemoteFileEditorBlockReason. No content reads are needed to classify a row.
use super::{Entry, tr};
use chrono::{DateTime, Local, NaiveDateTime, Utc};
use std::cmp::Ordering;

fn extension(name: &str) -> String {
    let lower = name.trim().to_lowercase();
    for suffix in [".tar.gz", ".tar.xz", ".tar.bz2", ".tar.zst"] {
        if lower.ends_with(suffix) {
            return suffix[1..].into();
        }
    }
    lower
        .rsplit_once('.')
        .map_or_else(String::new, |(_, e)| e.to_owned())
}

fn category(name: &str, ext: &str) -> (&'static str, &'static str) {
    if matches!(
        name.trim().to_ascii_lowercase().as_str(),
        "cmakelists.txt" | "dockerfile" | "jenkinsfile" | "makefile" | "rakefile"
    ) {
        return ("code", "app-code");
    }
    match ext {
        "iso" => ("disk", "app-disk"),
        "pdf" => ("pdf", "app-pdf"),
        "7z" | "bz2" | "cab" | "gz" | "lz" | "lz4" | "rar" | "tar" | "tgz" | "txz" | "xz"
        | "zip" | "zst" => ("archive", "app-archive"),
        "avi" | "flv" | "m4v" | "mkv" | "mov" | "mp4" | "mpeg" | "mpg" | "rm" | "rmvb" | "ts"
        | "webm" | "wmv" => ("video", "app-video"),
        "aac" | "aiff" | "alac" | "amr" | "ape" | "flac" | "m4a" | "mid" | "midi" | "mp3"
        | "ogg" | "opus" | "wav" | "wma" => ("audio", "app-audio"),
        "avif" | "bmp" | "gif" | "heic" | "ico" | "jpeg" | "jpg" | "png" | "psd" | "svg"
        | "tif" | "tiff" | "webp" => ("image", "app-image"),
        "csv" | "numbers" | "ods" | "tsv" | "xls" | "xlsb" | "xlsm" | "xlsx" => {
            ("sheet", "app-spreadsheet")
        }
        "key" | "odp" | "potx" | "pps" | "ppsx" | "ppt" | "pptm" | "pptx" => {
            ("slides", "app-presentation")
        }
        "cfg" | "conf" | "editorconfig" | "env" | "gitattributes" | "gitignore" | "ini"
        | "lock" | "npmrc" | "properties" | "toml" | "yaml" | "yml" => {
            ("config", "app-config-file")
        }
        "accdb" | "db" | "db3" | "mdb" | "sqlite" | "sqlite3" => ("database", "app-database"),
        "eot" | "otf" | "ttc" | "ttf" | "woff" | "woff2" => ("font", "app-font-file"),
        "apk" | "app" | "deb" | "dmg" | "msi" | "pkg" => ("package", "app-package"),
        "azw" | "azw3" | "doc" | "docm" | "docx" | "epub" | "md" | "mdx" | "mobi" | "odt"
        | "pages" | "rtf" | "txt" => ("document", "app-document"),
        "bash" | "bat" | "cmd" | "command" | "fish" | "ps1" | "sh" | "zsh" => {
            ("executable", "app-terminal-file")
        }
        "bin" | "com" | "exe" | "run" | "scr" | "wasm" => ("executable", "app-terminal-file"),
        "c" | "cc" | "cpp" | "cs" | "css" | "go" | "h" | "hpp" | "htm" | "html" | "java" | "js"
        | "json" | "jsx" | "kt" | "less" | "log" | "lua" | "mjs" | "php" | "pl" | "py" | "rb"
        | "rs" | "sass" | "scss" | "sql" | "swift" | "tsx" | "vue" | "xml" => ("code", "app-code"),
        _ => ("generic", "app-file"),
    }
}

impl Entry {
    pub(super) fn kind(&self, zh: bool) -> String {
        if self.folder {
            return tr(zh, "文件夹", "Folder").into();
        }
        let ext = extension(&self.name);
        if ext.is_empty() {
            tr(zh, "文件", "File").into()
        } else {
            ext.to_uppercase()
        }
    }
    pub(super) fn icon(&self) -> &'static str {
        if self.folder {
            "app-folder"
        } else {
            category(&self.name, &extension(&self.name)).1
        }
    }
    pub(super) fn kind_key(&self) -> (&'static str, String) {
        if self.folder {
            return ("", String::new());
        }
        let ext = extension(&self.name);
        (category(&self.name, &ext).0, ext)
    }
    pub(super) fn editor_block(&self, zh: bool) -> Option<String> {
        if self.folder {
            return None;
        }
        let lower = self.name.to_ascii_lowercase();
        if lower.rsplit_once('.').is_some_and(|(_, suffix)| {
            matches!(
                suffix,
                "7z" | "a"
                    | "apk"
                    | "bin"
                    | "bz2"
                    | "class"
                    | "db"
                    | "dll"
                    | "dmg"
                    | "exe"
                    | "gif"
                    | "gz"
                    | "ico"
                    | "img"
                    | "iso"
                    | "jar"
                    | "jpeg"
                    | "jpg"
                    | "mp3"
                    | "mp4"
                    | "o"
                    | "otf"
                    | "pdf"
                    | "png"
                    | "pyc"
                    | "rar"
                    | "so"
                    | "tar"
                    | "tgz"
                    | "ttf"
                    | "war"
                    | "webp"
                    | "xz"
                    | "zip"
            )
        }) {
            return Some(tr(zh,
                "这个文件看起来像二进制/镜像文件，不适合直接在文本编辑器里打开。建议先下载后用专用工具处理。",
                "This file looks like a binary or disk image, so it is not suitable for the text editor. Download it and open it with a dedicated tool instead.").into());
        }
        if super::model::bytes(&self.size) > 16 * 1024 * 1024 {
            let size = &self.size;
            return Some(if zh {
                format!(
                    "这个文件约为 {size}，超过内置文本编辑器建议上限 16 MB。为避免卡住文件面板，请先下载后再编辑。"
                )
            } else {
                format!(
                    "This file is about {size}, which exceeds the built-in editor recommendation of 16 MB. Download it first to avoid freezing the file pane."
                )
            });
        }
        None
    }
}

pub(super) fn modified(value: &str) -> (String, i64) {
    let s = value.trim();
    let instant = DateTime::parse_from_rfc3339(s)
        .ok()
        .map(|t| t.with_timezone(&Utc))
        .or_else(|| {
            [
                "%Y/%m/%d %H:%M:%S",
                "%Y/%m/%d %H:%M",
                "%Y-%m-%d %H:%M:%S",
                "%Y-%m-%dT%H:%M:%S",
            ]
            .iter()
            .find_map(|format| NaiveDateTime::parse_from_str(s, format).ok())
            .map(|v| v.and_utc())
        });
    match instant {
        Some(t) => (
            t.with_timezone(&Local)
                .format("%Y-%m-%dT%H:%M:%S")
                .to_string(),
            t.timestamp_millis(),
        ),
        None => (value.into(), 0),
    }
}

// Compare arbitrarily long runs of digits without converting them to integers.
pub(super) fn compare_text(a: &str, b: &str) -> Ordering {
    let lower = (a.to_lowercase(), b.to_lowercase());
    let (mut left, mut right) = (lower.0.as_str(), lower.1.as_str());
    while !left.is_empty() && !right.is_empty() {
        if left.as_bytes()[0].is_ascii_digit() && right.as_bytes()[0].is_ascii_digit() {
            let digits = |s: &str| {
                s.as_bytes()
                    .iter()
                    .take_while(|b| b.is_ascii_digit())
                    .count()
            };
            let (a, tail) = left.split_at(digits(left));
            let (b, rest) = right.split_at(digits(right));
            let (a, b) = (a.trim_start_matches('0'), b.trim_start_matches('0'));
            let cmp = a.len().cmp(&b.len()).then_with(|| a.cmp(b));
            if cmp != Ordering::Equal {
                return cmp;
            }
            left = tail;
            right = rest;
        } else {
            let a = left.chars().next().unwrap();
            let b = right.chars().next().unwrap();
            if a != b {
                return a.cmp(&b);
            }
            left = &left[a.len_utf8()..];
            right = &right[b.len_utf8()..];
        }
    }
    left.len().cmp(&right.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::session::files::Side;
    use serde_json::json;

    fn row(name: &str, size: &str) -> Entry {
        Entry::parse(
            Side::Remote,
            "/",
            &json!({"type":"file","name":name,"size":size}),
        )
        .unwrap()
    }

    #[test]
    fn archive_labels_icons_and_remote_preview_limits() {
        for (name, icon, label) in [
            ("image.ISO", "app-disk", "ISO"),
            ("a.7Z", "app-archive", "7Z"),
            ("Dockerfile", "app-code", "File"),
            (".gitignore", "app-config-file", "GITIGNORE"),
            ("tool.ps1", "app-terminal-file", "PS1"),
        ] {
            let f = row(name, "4 KB");
            assert_eq!(f.icon(), icon);
            assert_eq!(f.kind(false), label);
        }
        assert_eq!(row("archive.tar.ZST", "-").kind(false), "TAR.ZST");
        assert!(
            row("a.TAR.GZ", "1 KB")
                .editor_block(true)
                .unwrap()
                .contains("二进制")
        );
        assert!(
            row("a.exe", "45 MB")
                .editor_block(false)
                .unwrap()
                .contains("binary")
        );
        for size in ["-", "", "16 MB", "16384 KB"] {
            assert_eq!(row("file.txt", size).editor_block(true), None);
        }
        assert!(
            row("draft", "16.01 MB")
                .editor_block(false)
                .unwrap()
                .contains("16 MB")
        );
    }
    #[test]
    fn legacy_utc_times_and_natural_comparison() {
        assert_eq!(
            modified("2024/08/01 02:05"),
            modified("2024-08-01T04:05:00+02:00")
        );
        assert_eq!(modified("-"), ("-".into(), 0));
        assert!(compare_text("foo-2", "Foo-10").is_lt());
        assert!(compare_text("a000002", "A2").is_eq());
        assert!(compare_text("日志9", "日志98765432109876543210987654321").is_lt());
    }
}
