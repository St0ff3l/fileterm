//! Tokenize with non-overlapping UTF-8 byte ranges. Longer language-specific
//! strings precede the ordinary quote rules so delimiters inside stay opaque.
use super::Span;
use regex::Regex;
use std::sync::LazyLock;

const CODE_WORDS: &str = r"\b(?:abstract|as|async|await|bool|break|case|catch|char|class|const|continue|crate|default|defer|do|double|else|enum|export|extern|false|final|float|fn|for|from|func|function|if|impl|import|in|int|interface|let|long|match|mod|mut|namespace|new|null|package|private|protected|pub|public|ref|return|self|static|str|string|struct|super|switch|this|throw|trait|true|try|type|typeof|undefined|unsafe|use|var|void|where|while|yield)\b|#\w+";
const SCRIPT_WORDS: &str = r"(?i:\b(?:and|as|async|await|break|case|catch|class|continue|def|do|done|echo|elif|else|end|esac|except|exit|export|false|fi|finally|for|foreach|from|function|if|import|in|is|lambda|local|none|not|null|or|pass|print|raise|return|set|source|then|true|try|until|while|with|yield|add|arg|cmd|copy|env|entrypoint|run|user|workdir)\b)";
const C_COMMENTS: &str = r"//[^\n]*|/\*(?s:.*?)(?:\*/|\z)";

fn tokens(comments: &str, keywords: &str) -> Regex {
    grammar(comments, keywords, "")
}

fn grammar(comments: &str, keywords: &str, extra: &str) -> Regex {
    let strings = r#""(?:[^"\\\r\n]|\\.)*"|'(?:[^'\\\r\n]|\\.)*'|`[^`\r\n]*`"#;
    let strings = if extra.is_empty() {
        strings.to_owned()
    } else {
        format!("{extra}|{strings}")
    };
    let numbers = r"\b(?:0x[\da-fA-F_]+|\d[\d_]*(?:\.\d+)?(?:[eE][+-]?\d+)?)\b";
    let variables = r"\$(?:\w+|\{[^}\n]+\})";
    let fields = r"[\w.-]+[ \t]*[:=]";
    Regex::new(&format!(
        "(?m)(?P<comment>{comments})|(?P<string>{strings})|(?P<number>{numbers})|\
         (?P<keyword>{keywords})|(?P<variable>{variables})|(?P<field>{fields})"
    ))
    .unwrap()
}

fn rules(lang: &str) -> &'static Regex {
    static CODE: LazyLock<Regex> = LazyLock::new(|| tokens(C_COMMENTS, CODE_WORDS));
    static SCRIPT: LazyLock<Regex> = LazyLock::new(|| tokens(r"#[^\n]*", SCRIPT_WORDS));
    static RUST: LazyLock<Regex> = LazyLock::new(|| {
        grammar(
            C_COMMENTS,
            CODE_WORDS,
            r####"r###"(?s:.*?)(?:"###|\z)|r##"(?s:.*?)(?:"##|\z)|r#"(?s:.*?)(?:"#|\z)"####,
        )
    });
    static JS: LazyLock<Regex> =
        LazyLock::new(|| grammar(C_COMMENTS, CODE_WORDS, r"`(?:[^`\\]|\\(?s:.))*(?:`|\z)"));
    static PYTHON: LazyLock<Regex> = LazyLock::new(|| {
        grammar(
            r"#[^\n]*",
            SCRIPT_WORDS,
            r#""""(?s:.*?)(?:"""|\z)|'''(?s:.*?)(?:'''|\z)"#,
        )
    });
    static POWERSHELL: LazyLock<Regex> =
        LazyLock::new(|| tokens(r"<#(?s:.*?)(?:#>|\z)|#[^\n]*", SCRIPT_WORDS));
    static LUA: LazyLock<Regex> = LazyLock::new(|| {
        grammar(
            r"--\[\[(?s:.*?)(?:\]\]|\z)|--[^\n]*",
            r"\b(?:and|break|do|else|elseif|end|false|for|function|goto|if|in|local|nil|not|or|repeat|return|then|true|until|while)\b",
            r"\[\[(?s:.*?)(?:\]\]|\z)",
        )
    });
    static SQL: LazyLock<Regex> = LazyLock::new(|| {
        tokens(
            r"--[^\n]*|/\*(?s:.*?)(?:\*/|\z)",
            r"(?i:\b(?:add|alter|and|as|asc|begin|by|case|create|database|delete|desc|distinct|drop|else|end|exists|false|from|group|having|if|in|index|insert|into|is|join|key|left|like|limit|local|not|null|on|or|order|primary|return|right|select|set|table|then|true|update|values|when|where)\b)",
        )
    });
    static YAML: LazyLock<Regex> = LazyLock::new(|| {
        let rules = grammar(
            r"#[^\n]*",
            r"(?i:\b(?:yes|no|on|off|true|false|null)\b)",
            r"\b(?:\d+\.){2,}\d+\b",
        );
        // Bare YAML scalars are strings once the key and numeric rules have matched.
        Regex::new(&format!(r"{}|(?P<scalar>\w[\w.-]*)", rules.as_str())).unwrap()
    });
    static CONFIG: LazyLock<Regex> = LazyLock::new(|| {
        tokens(
            r"(?:#|;)[^\n]*",
            r"(?i:\b(?:yes|no|on|off|true|false|null)\b)|^\[.*?\]",
        )
    });
    static JSON: LazyLock<Regex> = LazyLock::new(|| tokens(C_COMMENTS, r"\b(?:true|false|null)\b"));
    static MARKUP: LazyLock<Regex> =
        LazyLock::new(|| tokens(r"<!--(?s:.*?)(?:-->|\z)", r"</?[\w:.-]+|/>|>|&[\w#]+;"));
    static DOC: LazyLock<Regex> = LazyLock::new(|| {
        grammar(
            r"<!--(?s:.*?)(?:-->|\z)",
            r"^#{1,6}[ \t]+[^\n]*|\*\*[^*\n]+\*\*|\[[^\]\n]+\]\([^)]+\)",
            r"^`{3}[^\n]*\n(?s:.*?)(?:^`{3}[ \t]*$|\z)|^~{3}[^\n]*\n(?s:.*?)(?:^~{3}[ \t]*$|\z)",
        )
    });
    match lang {
        "rust" => &RUST,
        "javascript" | "typescript" => &JS,
        "python" => &PYTHON,
        "powershell" => &POWERSHELL,
        "lua" => &LUA,
        "shell" | "ruby" | "r" | "perl" | "dockerfile" | "julia" | "tcl" | "elixir"
        | "coffeescript" | "graphql" => &SCRIPT,
        "sql" | "mysql" | "pgsql" | "redshift" => &SQL,
        "yaml" => &YAML,
        "ini" | "hcl" => &CONFIG,
        "json" => &JSON,
        "html" | "xml" | "handlebars" | "twig" | "liquid" | "razor" | "pug" => &MARKUP,
        "markdown" | "mdx" | "restructuredtext" => &DOC,
        _ => &CODE,
    }
}

pub(super) fn runs<'a>(lang: &str, source: &'a str) -> impl Iterator<Item = Span> + 'a {
    rules(lang).captures_iter(source).map(move |caps| {
        let hit = caps.get(0).unwrap();
        if caps.name("scalar").is_some() {
            return (hit.range(), "string");
        }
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
        (hit.range(), name)
    })
}
