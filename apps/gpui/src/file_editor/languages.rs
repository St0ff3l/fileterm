//! Metadata from monaco-editor 0.58.0 definitions and JSON registration,
//! in file-editor-config.ts alias order. Last two fields are suffixes and basenames.
pub(super) const LANGUAGES: &[(&str, &str, &str, &str)] = &[
    ("abap", "abap", ".abap", ""),
    ("aes", "aes", ".aes", ""),
    ("apex", "Apex", ".cls", ""),
    ("postiats", "ATS", ".dats .sats .hats", ""),
    ("azcli", "Azure CLI", ".azcli", ""),
    ("bat", "Batch", ".bat .cmd", ""),
    ("bicep", "Bicep", ".bicep", ""),
    ("c", "C", ".c .h", ""),
    ("csharp", "C#", ".cs .csx .cake", ""),
    ("cpp", "C++", ".cpp .cc .cxx .hpp .hh .hxx", ""),
    ("cameligo", "Cameligo", ".mligo", ""),
    ("clojure", "clojure", ".clj .cljs .cljc .edn", ""),
    ("coffeescript", "CoffeeScript", ".coffee", ""),
    ("csp", "CSP", ".csp", ""),
    ("css", "CSS", ".css", ""),
    ("cypher", "Cypher", ".cypher .cyp", ""),
    ("dart", "Dart", ".dart", ""),
    ("msdax", "DAX", ".dax .msdax", ""),
    ("dockerfile", "Dockerfile", ".dockerfile", "dockerfile"),
    ("ecl", "ECL", ".ecl", ""),
    ("elixir", "Elixir", ".ex .exs", ""),
    ("fsharp", "F#", ".fs .fsi .ml .mli .fsx .fsscript", ""),
    ("flow9", "Flow9", ".flow", ""),
    ("freemarker2", "FreeMarker2", ".ftl .ftlh .ftlx", ""),
    (
        "freemarker2.tag-angle.interpolation-bracket",
        "FreeMarker2 (Angle/Bracket)",
        "",
        "",
    ),
    (
        "freemarker2.tag-angle.interpolation-dollar",
        "FreeMarker2 (Angle/Dollar)",
        "",
        "",
    ),
    (
        "freemarker2.tag-auto.interpolation-bracket",
        "FreeMarker2 (Auto/Bracket)",
        "",
        "",
    ),
    (
        "freemarker2.tag-auto.interpolation-dollar",
        "FreeMarker2 (Auto/Dollar)",
        "",
        "",
    ),
    (
        "freemarker2.tag-bracket.interpolation-bracket",
        "FreeMarker2 (Bracket/Bracket)",
        "",
        "",
    ),
    (
        "freemarker2.tag-bracket.interpolation-dollar",
        "FreeMarker2 (Bracket/Dollar)",
        "",
        "",
    ),
    ("go", "Go", ".go", ""),
    ("graphql", "GraphQL", ".graphql .gql", ""),
    ("handlebars", "Handlebars", ".handlebars .hbs", ""),
    (
        "html",
        "HTML",
        ".html .htm .shtml .xhtml .mdoc .jsp .asp .aspx .jshtm",
        "",
    ),
    (
        "ini",
        "Ini",
        ".ini .properties .gitconfig",
        "config .gitattributes .gitconfig .editorconfig",
    ),
    ("java", "Java", ".java .jav", ""),
    (
        "javascript",
        "JavaScript",
        ".js .es6 .jsx .mjs .cjs",
        "jakefile",
    ),
    (
        "json",
        "JSON",
        ".json .bowerrc .jshintrc .jscsrc .eslintrc .babelrc .har",
        "",
    ),
    ("julia", "julia", ".jl", ""),
    ("kotlin", "Kotlin", ".kt .kts", ""),
    ("less", "Less", ".less", ""),
    ("lexon", "Lexon", ".lex", ""),
    ("liquid", "Liquid", ".liquid .html.liquid", ""),
    ("lua", "Lua", ".lua", ""),
    (
        "markdown",
        "Markdown",
        ".md .markdown .mdown .mkdn .mkd .mdwn .mdtxt .mdtext",
        "",
    ),
    ("mdx", "MDX", ".mdx", ""),
    ("mips", "MIPS", ".s", ""),
    ("m3", "Modula-3", ".m3 .i3 .mg .ig", ""),
    ("mysql", "MySQL", "", ""),
    ("objective-c", "Objective-C", ".m", ""),
    ("pascal", "Pascal", ".pas .p .pp", ""),
    ("pascaligo", "Pascaligo", ".ligo", ""),
    ("perl", "Perl", ".pl .pm", ""),
    ("php", "PHP", ".php .php4 .php5 .phtml .ctp", ""),
    ("pla", "pla", ".pla", ""),
    ("plaintext", "Plain Text", ".txt", ""),
    ("pgsql", "PostgreSQL", "", ""),
    ("powershell", "PowerShell", ".ps1 .psm1 .psd1", ""),
    ("powerquery", "PQ", ".pq .pqm", ""),
    ("proto", "protobuf", ".proto", ""),
    ("pug", "Pug", ".jade .pug", ""),
    ("python", "Python", ".py .rpy .pyw .cpy .gyp .gypi", ""),
    ("qsharp", "Q#", ".qs", ""),
    ("r", "R", ".r .rhistory .rmd .rprofile .rt", ""),
    ("razor", "Razor", ".cshtml", ""),
    ("redis", "redis", ".redis", ""),
    ("redshift", "Redshift", "", ""),
    ("restructuredtext", "reStructuredText", ".rst", ""),
    (
        "ruby",
        "Ruby",
        ".rb .rbx .rjs .gemspec .pp",
        "rakefile gemfile",
    ),
    ("rust", "Rust", ".rs .rlib", ""),
    ("scss", "Sass", ".scss", ""),
    ("scala", "Scala", ".scala .sc .sbt", ""),
    ("scheme", "scheme", ".scm .ss .sch .rkt", ""),
    ("shell", "Shell", ".sh .bash", ""),
    ("sb", "Small Basic", ".sb", ""),
    ("sol", "sol", ".sol", ""),
    ("sparql", "sparql", ".rq", ""),
    ("sql", "SQL", ".sql", ""),
    (
        "st",
        "StructuredText",
        ".st .iecst .iecplc .lc3lib .tcpou .tcdut .tcgvl .tcio",
        "",
    ),
    ("systemverilog", "SV", ".sv .svh", ""),
    ("swift", "Swift", ".swift", ""),
    ("tcl", "tcl", ".tcl", ""),
    ("hcl", "Terraform", ".tf .tfvars .hcl", ""),
    ("twig", "Twig", ".twig", ""),
    ("typescript", "TypeScript", ".ts .tsx .cts .mts", ""),
    ("typespec", "TypeSpec", ".tsp", ""),
    ("verilog", "V", ".v .vh", ""),
    ("vb", "Visual Basic", ".vb", ""),
    ("wgsl", "WebGPU Shading Language", ".wgsl", ""),
    (
        "xml",
        "XML",
        ".xml .xsd .dtd .ascx .csproj .config .props .targets .wxi .wxl .wxs .xaml .svg .svgz .opf .xslt .xsl",
        "",
    ),
    ("yaml", "YAML", ".yaml .yml", ""),
];

pub(super) fn detect(path: &str, text: &str) -> &'static str {
    let name = path
        .rsplit(['/', '\\'])
        .next()
        .unwrap_or("")
        .to_ascii_lowercase();
    let mut best = None;
    for &(id, _, extensions, filenames) in LANGUAGES {
        if filenames.split_whitespace().any(|f| f == name) {
            return id;
        }
        for ext in extensions.split_whitespace() {
            if name.ends_with(ext) && best.is_none_or(|(_, size)| ext.len() > size) {
                best = Some((id, ext.len()));
            }
        }
    }
    if let Some((id, _)) = best {
        return id;
    }
    let first = text
        .trim_start_matches('\u{feff}')
        .lines()
        .next()
        .unwrap_or_default();
    if first.starts_with("#!") {
        for part in first.split([' ', '/', '\t']) {
            match part {
                "sh" | "bash" | "dash" | "zsh" | "ksh" | "fish" => return "shell",
                "node" | "nodejs" => return "javascript",
                "ruby" => return "ruby",
                "perl" => return "perl",
                "pwsh" => return "powershell",
                s if s.starts_with("python") => return "python",
                _ => {}
            }
        }
    }
    if first.starts_with("<?xml") {
        "xml"
    } else {
        "plaintext"
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn monaco_aliases_extensions_and_unnamed_scripts() {
        let ids: std::collections::HashSet<_> = LANGUAGES.iter().map(|l| l.0).collect();
        assert_eq!(ids.len(), 91);
        for (file, first, want) in [
            (r"C:\www\app.TSX", "", "typescript"),
            ("/src/Dockerfile", "", "dockerfile"),
            ("/.eslintrc", "", "json"),
            ("project/.editorconfig", "", "ini"),
            ("run", "#!/usr/bin/env bash", "shell"),
            ("a", "#!/usr/bin/python3", "python"),
            ("data", "<?xml version=\"1.0\"?>", "xml"),
            ("file.abc", "", "plaintext"),
        ] {
            assert_eq!(detect(file, first), want);
        }
    }
}
