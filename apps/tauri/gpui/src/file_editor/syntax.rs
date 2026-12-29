//! Native, visible-range token styles. The locked GPUI build exposes the
//! highlighter seam without bundling tree-sitter grammars.
use crate::Palette;
use gpui_kit::{
    Context, HighlightStyle, SharedString, Window,
    component::input::{
        EditorState, FoldRange, HighlightStyleResolver, InputEdit, InputHighlighter,
        InputHighlighterFactory, Rope, RopeExt,
    },
};
use regex::Regex;
use std::{ops::Range, rc::Rc, sync::LazyLock};

fn tokens(comments: &str, keywords: &str) -> Regex {
    Regex::new(&format!(r#"(?m)(?P<comment>{comments})|(?P<string>"(?:[^"\\\r\n]|\\.)*"|'(?:[^'\\\r\n]|\\.)*'|`[^`\r\n]*`)|(?P<number>\b(?:0x[\da-fA-F_]+|\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?)\b)|(?P<keyword>{keywords})|(?P<variable>\$(?:\w+|\{{[^}}\n]+\}}))|(?P<field>[\w.-]+[ \t]*[:=])"#)).unwrap()
}
fn rules(lang: &str) -> &'static Regex {
    static CODE: LazyLock<Regex> = LazyLock::new(|| {
        tokens(
            r"//[^\n]*|/\*[\s\S]*?\*/",
            r"\b(?:abstract|as|async|await|bool|break|case|catch|char|class|const|continue|crate|default|defer|do|double|else|enum|export|extern|false|final|float|fn|for|from|func|function|if|impl|import|in|int|interface|let|long|match|mod|mut|namespace|new|null|package|private|protected|pub|public|ref|return|self|static|str|string|struct|super|switch|this|throw|trait|true|try|type|typeof|undefined|unsafe|use|var|void|where|while|yield)\b|#\w+",
        )
    });
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| {
        tokens(
            r"#[^\n]*",
            r"(?i:\b(?:and|as|async|await|break|case|catch|class|continue|def|do|done|echo|elif|else|end|esac|except|exit|export|false|fi|finally|for|foreach|from|function|if|import|in|is|lambda|local|none|not|null|or|pass|print|raise|return|set|source|then|true|try|until|while|with|yield|add|arg|cmd|copy|env|entrypoint|run|user|workdir)\b)",
        )
    });
    static SQL: LazyLock<Regex> = LazyLock::new(|| {
        tokens(
            r"--[^\n]*|/\*[\s\S]*?\*/",
            r"(?i:\b(?:add|alter|and|as|asc|begin|by|case|create|database|delete|desc|distinct|drop|else|end|exists|false|from|group|having|if|in|index|insert|into|is|join|key|left|like|limit|local|not|null|on|or|order|primary|return|right|select|set|table|then|true|update|values|when|where)\b)",
        )
    });
    static CONFIG: LazyLock<Regex> = LazyLock::new(|| {
        tokens(
            r"(?:#|;)[^\n]*",
            r"(?i:\b(?:yes|no|on|off|true|false|null)\b)|^\[.*?\]",
        )
    });
    static JSON: LazyLock<Regex> =
        LazyLock::new(|| tokens(r"//[^\n]*|/\*[\s\S]*?\*/", r"\b(?:true|false|null)\b"));
    static MARKUP: LazyLock<Regex> =
        LazyLock::new(|| tokens(r"<!--[\s\S]*?-->", r"</?[\w:.-]+|/>|>|&[\w#]+;"));
    static DOC: LazyLock<Regex> = LazyLock::new(|| {
        tokens(
            r"<!--[\s\S]*?-->",
            r"^#{1,6}[ \t]+[^\n]*|\*\*[^*\n]+\*\*|\[[^\]\n]+\]\([^)]+\)",
        )
    });
    match lang {
        "python" | "shell" | "ruby" | "r" | "powershell" | "perl" | "dockerfile" | "julia"
        | "tcl" | "elixir" | "coffeescript" | "graphql" => &SCRIPT,
        "sql" | "mysql" | "pgsql" | "redshift" | "lua" => &SQL,
        "ini" | "yaml" | "hcl" => &CONFIG,
        "json" => &JSON,
        "html" | "xml" | "handlebars" | "twig" | "liquid" | "razor" | "pug" => &MARKUP,
        "markdown" | "mdx" | "restructuredtext" => &DOC,
        _ => &CODE,
    }
}

struct Syntax {
    name: SharedString,
    text: Rope,
    palette: Palette,
}

pub(super) fn factory(palette: Palette) -> InputHighlighterFactory {
    Rc::new(move |lang| {
        if lang == "plaintext" || lang.is_empty() {
            return None;
        }
        Some(Box::new(Syntax {
            name: lang.to_owned().into(),
            text: Rope::new(),
            palette,
        }))
    })
}

fn runs(lang: &str, source: &str) -> Vec<(Range<usize>, &'static str)> {
    let mut out = Vec::new();
    for caps in rules(lang).captures_iter(source) {
        let hit = caps.get(0).unwrap();
        let mut name = [
            "comment", "string", "number", "keyword", "variable", "field",
        ]
        .into_iter()
        .find(|name| caps.name(name).is_some())
        .unwrap();
        if name == "string"
            && source[hit.end()..]
                .trim_start_matches([' ', '\t'])
                .starts_with(':')
        {
            name = "field";
        }
        out.push((hit.range(), name));
    }
    out
}

impl InputHighlighter for Syntax {
    fn language(&self) -> SharedString {
        self.name.clone()
    }
    fn update(
        &mut self,
        _: Option<InputEdit>,
        text: &Rope,
        _: bool,
        _: &mut Window,
        cx: &mut Context<EditorState>,
    ) {
        self.text = text.clone();
        self.palette = *cx.global::<Palette>();
    }
    fn styles(
        &self,
        range: &Range<usize>,
        resolver: &dyn HighlightStyleResolver,
    ) -> Vec<(Range<usize>, HighlightStyle)> {
        if range.is_empty() {
            return vec![];
        }
        if range.end > self.text.len() {
            return vec![(range.clone(), HighlightStyle::default())];
        }
        let start = self
            .text
            .line_start_offset(self.text.offset_to_point(range.start).row);
        let end = self
            .text
            .line_end_offset(self.text.offset_to_point(range.end).row)
            .max(range.end);
        let source = self.text.slice(start..end).to_string();
        let mut last = range.start;
        let mut styled = Vec::new();
        let p = self.palette;
        for (span, name) in runs(&self.name, &source) {
            let a = (start + span.start).max(range.start);
            let b = (start + span.end).min(range.end);
            if b <= a {
                continue;
            }
            if last < a {
                styled.push((last..a, HighlightStyle::default()));
            }
            let color = match name {
                "string" => p.success,
                "comment" => p.faint,
                "number" => p.warning,
                "field" => p.info,
                "variable" => p.skill,
                _ => p.accent,
            };
            styled.push((
                a..b,
                resolver.style(name).unwrap_or(HighlightStyle {
                    color: Some(color),
                    ..Default::default()
                }),
            ));
            last = b;
        }
        if last < range.end {
            styled.push((last..range.end, HighlightStyle::default()));
        }
        styled
    }
    fn fold_ranges(&self, text: &Rope) -> Vec<FoldRange> {
        // Limit synchronous folding work. Token styling above is viewport-only.
        if text.len() > 512 * 1024 {
            return vec![];
        }
        let source = text.to_string();
        let mut tokens = runs(&self.name, &source).into_iter().peekable();
        let mut result = Vec::new();
        let mut stack = Vec::new();
        let mut line = 0;
        for (index, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                line += 1;
                continue;
            }
            if !matches!(byte, b'{' | b'[' | b'}' | b']') {
                continue;
            }
            while tokens.peek().is_some_and(|(r, _)| r.end <= index) {
                tokens.next();
            }
            if tokens.peek().is_some_and(|(r, _)| r.contains(&index)) {
                continue;
            }
            match byte {
                b'{' | b'[' => stack.push((line, byte)),
                _ => {
                    if let Some((start, open)) = stack.pop()
                        && line > start
                        && matches!((open, byte), (b'{', b'}') | (b'[', b']'))
                    {
                        result.push(FoldRange::new(start, line));
                    }
                }
            }
        }
        result.sort_by_key(|r| r.start_line);
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn language_specific_tokens_have_utf8_ranges() {
        for (language, code, word, kind) in [
            ("rust", "// fn 注释\npub fn 名字()", "pub", "keyword"),
            ("python", r##"s = "# 中文" # 注释"##, "# 注释", "comment"),
            ("shell", "echo $USER", "$USER", "variable"),
            ("json", r#"{"名": true}"#, "\"名\"", "field"),
            ("html", "<p id='a'>文</p>", "<p", "keyword"),
            ("sql", "SELECT 1 -- 说明", "SELECT", "keyword"),
            ("yaml", "名字: 10", "名字:", "field"),
            ("markdown", "# 标题\n正文", "# 标题", "keyword"),
        ] {
            let items = runs(language, code);
            assert!(
                items
                    .iter()
                    .any(|(range, name)| &code[range.clone()] == word && *name == kind),
                "{language}: {items:?}"
            );
            assert!(items.windows(2).all(|w| w[0].0.end <= w[1].0.start));
        }
    }
}
