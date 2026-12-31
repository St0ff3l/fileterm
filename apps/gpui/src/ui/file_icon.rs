use super::{Palette, unit};
use gpui_kit::{prelude::*, *};
use serde_json::Value;
use std::sync::{Arc, LazyLock};

static THEMES: LazyLock<Value> = LazyLock::new(|| {
    serde_json::from_str(include_str!(
        "../../../../assets/ui/file-icons/jetbrains.json"
    ))
    .unwrap()
});

// Share the bytes and GPUI image identity between rows, even in large directories.
fn image(key: &str) -> Option<Arc<Image>> {
    macro_rules! cached_svg {
        ($data:literal) => {{
            static ICON: LazyLock<Arc<Image>> = LazyLock::new(|| {
                Arc::new(Image::from_bytes(
                    ImageFormat::Svg,
                    $data.as_bytes().to_vec(),
                ))
            });
            ICON.clone()
        }};
    }
    Some(include!(concat!(env!("OUT_DIR"), "/jetbrains_icons.rs")))
}

fn asset(key: &str) -> Option<&'static str> {
    Some(include!(concat!(env!("OUT_DIR"), "/file_icons.rs")))
}

fn colored(name: &str, folder: bool, dark: bool) -> Option<&'static str> {
    let theme = &THEMES[if dark {
        "jetbrains-dark"
    } else {
        "jetbrains-light"
    }];
    if folder {
        return theme["folderNames"]
            .get(name)
            .unwrap_or(&theme["folder"])
            .as_str();
    }
    theme["fileNames"][name].as_str().or_else(|| {
        name.match_indices('.')
            .find_map(|(dot, _)| theme["fileExtensions"][&name[dot + 1..]].as_str())
    })
}

fn mono(name: &str, folder: bool, expanded: bool) -> &'static str {
    if folder {
        return if expanded { "FolderOpen" } else { "Folder" };
    }
    let name = name.trim();
    if matches!(
        name,
        "cmakelists.txt" | "dockerfile" | "jenkinsfile" | "makefile" | "rakefile"
    ) {
        return "FileCode";
    }
    match name.rsplit_once('.').map_or("", |(_, ext)| ext) {
        "bash" | "bat" | "c" | "cc" | "cfg" | "cjs" | "cmd" | "command" | "conf" | "cpp" | "cs"
        | "css" | "cts" | "editorconfig" | "env" | "fish" | "gitattributes" | "gitignore"
        | "go" | "h" | "hpp" | "htm" | "html" | "ini" | "java" | "js" | "json" | "jsx" | "kt"
        | "less" | "lock" | "log" | "lua" | "mjs" | "mts" | "npmrc" | "php" | "pl"
        | "properties" | "ps1" | "py" | "rb" | "rs" | "sass" | "scss" | "sh" | "sql" | "swift"
        | "toml" | "ts" | "tsx" | "vue" | "xml" | "yaml" | "yml" | "zsh" => "FileCode",
        "7z" | "bz2" | "cab" | "gz" | "lz" | "lz4" | "rar" | "tar" | "tgz" | "txz" | "xz"
        | "zip" | "zst" => "FileZip",
        "aac" | "aiff" | "alac" | "amr" | "ape" | "flac" | "m4a" | "mid" | "midi" | "mp3"
        | "ogg" | "opus" | "wav" | "wma" => "FileAudio",
        "avi" | "flv" | "m4v" | "mkv" | "mov" | "mp4" | "mpeg" | "mpg" | "rm" | "rmvb" | "webm"
        | "wmv" => "FileVideo",
        "azw" | "azw3" | "doc" | "docm" | "docx" | "epub" | "md" | "mdx" | "mobi" | "odt"
        | "pages" | "pdf" | "rtf" | "txt" => "FileDocument",
        "avif" | "bmp" | "gif" | "heic" | "ico" | "jpeg" | "jpg" | "png" | "psd" | "svg"
        | "tif" | "tiff" | "webp" => "FileImage",
        "key" | "odp" | "potx" | "pps" | "ppsx" | "ppt" | "pptm" | "pptx" => "FilePresentation",
        "csv" | "numbers" | "ods" | "tsv" | "xls" | "xlsb" | "xlsm" | "xlsx" => "FileSpreadsheet",
        _ => "File",
    }
}

impl Palette {
    // Only FileTable's .file-name-cell applies --folder-accent, and only for
    // the FileTerm scope. A missing JetBrains asset keeps --text-secondary.
    pub(crate) fn table_file_icon(self, name: &str, folder: bool) -> AnyElement {
        let tint = if self.jetbrains_icons {
            self.muted
        } else {
            self.folder
        };
        self.render_file_icon(name, folder, false, 14., tint)
    }

    pub fn file_icon(self, path: &str, folder: bool, expanded: bool, size: f32) -> AnyElement {
        self.render_file_icon(path, folder, expanded, size, self.muted)
    }

    fn render_file_icon(
        self,
        path: &str,
        folder: bool,
        expanded: bool,
        size: f32,
        tint: Hsla,
    ) -> AnyElement {
        let name = path
            .rsplit(['/', '\\'])
            .next()
            .unwrap_or_default()
            .to_lowercase();
        if self.jetbrains_icons
            && let Some(icon) = colored(&name, folder, self.dark).and_then(image)
        {
            return img(icon)
                .size(unit(size))
                .flex_shrink_0()
                .into_any_element();
        }
        let data = asset(mono(&name, folder, expanded)).unwrap();
        svg()
            .data(data.as_bytes())
            .text_color(tint)
            .size(unit(size))
            .flex_shrink_0()
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::{THEMES, asset, colored, image, mono};
    #[test]
    fn both_palettes_resolve_every_mapped_asset() {
        for theme in THEMES.as_object().unwrap().values() {
            assert!(image(theme["folder"].as_str().unwrap()).is_some());
            for map in ["fileNames", "fileExtensions", "folderNames"] {
                for key in theme[map].as_object().unwrap().values() {
                    assert!(image(key.as_str().unwrap()).is_some(), "{key}");
                }
            }
        }
        for (dark, suffix) in [(true, "dark"), (false, "light")] {
            assert_eq!(
                colored(".git", true, dark).unwrap(),
                format!("folder/folder_git_{suffix}.svg")
            );
            assert_eq!(
                colored("unknown", true, dark).unwrap(),
                format!("folder/folder_{suffix}.svg")
            );
            assert!(
                colored("a.test.ts", false, dark)
                    .unwrap()
                    .contains("tsTest")
            );
            assert!(
                colored("vite.config.ts", false, dark)
                    .unwrap()
                    .contains("vite")
            );
            assert!(colored("readme.unknownext", false, dark).is_none());
        }
        for name in [
            "Folder",
            "FolderOpen",
            "File",
            "FileAudio",
            "FileCode",
            "FileDocument",
            "FileImage",
            "FilePresentation",
            "FileSpreadsheet",
            "FileVideo",
            "FileZip",
        ] {
            assert!(asset(name).unwrap().contains("<path"));
        }
        assert_eq!(mono("project.tar.gz", false, false), "FileZip");
        assert_eq!(mono("cmakelists.txt", false, false), "FileCode");
        assert_eq!(mono("disk.iso", false, false), "File");
        assert_eq!(mono("a.ps1", false, false), "FileCode");
        assert_eq!(mono("a", true, true), "FolderOpen");
        for path in [
            "dockerfile",
            ".gitignore",
            "app.ts",
            "app.cts",
            "app.mts",
            "app.cjs",
        ] {
            assert_eq!(mono(path, false, false), "FileCode", "{path}");
        }
        assert_eq!(mono("a.7z", false, false), "FileZip");
        assert_eq!(mono("file.ts", true, false), "Folder");
    }
}
