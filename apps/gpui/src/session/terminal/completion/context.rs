//! Parse only shell input whose completion can be appended without evaluation.

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Context {
    pub tokens: Vec<String>,
    pub command_index: usize,
    pub quote: Option<char>,
}

fn assignment(token: &str) -> bool {
    let Some((name, _)) = token.split_once('=') else {
        return false;
    };
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

pub(super) fn parse(input: &str) -> Option<Context> {
    if input.is_empty() || input.chars().any(char::is_control) {
        return None;
    }
    let mut chars = input.chars().peekable();
    let mut tokens = Vec::new();
    let mut value = String::new();
    let mut quote = None;
    let mut started = false;
    while let Some(c) = chars.next() {
        if c != ' ' {
            started = true;
        }
        if c == '\\' && quote != Some('\'') {
            let escaped = chars.next()?;
            if quote == Some('"') && !"$`\"\\".contains(escaped) {
                value.push('\\');
            }
            value.push(escaped);
        } else if Some(c) == quote {
            quote = None;
        } else if matches!(c, '\'' | '"') && quote.is_none() {
            quote = Some(c);
        } else if c == ' ' && quote.is_none() {
            if started {
                tokens.push(std::mem::take(&mut value));
            }
            started = false;
        } else if quote.is_none() && ";|&".contains(c) {
            if c != ';' && chars.peek() == Some(&c) {
                chars.next();
            }
            tokens.clear();
            value.clear();
            started = false;
        } else if (quote != Some('\'') && "$`".contains(c))
            || (quote.is_none() && "<>(){}*?[]".contains(c))
        {
            return None;
        } else {
            value.push(c);
        }
    }
    tokens.push(value);
    let last = tokens.len() - 1;
    let mut command_index = 0;
    while command_index < last && assignment(&tokens[command_index]) {
        command_index += 1;
    }
    'wrappers: while matches!(
        tokens[command_index].as_str(),
        "sudo" | "doas" | "env" | "command" | "nohup"
    ) {
        let wrapper_index = command_index;
        let wrapper = tokens[command_index].as_str();
        command_index += 1;
        while command_index < last {
            let token = &tokens[command_index];
            if wrapper == "env" && assignment(token) {
                command_index += 1;
                continue;
            }
            if !token.starts_with('-') {
                break;
            }
            command_index += 1;
            if matches!(
                token.as_str(),
                "-u" | "-g"
                    | "-h"
                    | "-p"
                    | "-C"
                    | "-T"
                    | "--user"
                    | "--group"
                    | "--host"
                    | "--prompt"
                    | "--chdir"
            ) {
                if command_index >= last {
                    command_index = wrapper_index;
                    break 'wrappers;
                }
                command_index += 1;
            }
            if token == "--" {
                break;
            }
        }
        if command_index >= tokens.len() {
            break;
        }
    }
    Some(Context {
        tokens,
        command_index: command_index.min(last),
        quote,
    })
}

pub(super) fn suffix(prefix: &str, value: &str, quote: Option<char>) -> Option<String> {
    if value.chars().any(char::is_control) {
        return None;
    }
    let rest = value.strip_prefix(prefix)?;
    if rest.is_empty() && (quote.is_none() || value.ends_with('/')) {
        return None;
    }
    let mut result = String::new();
    for c in rest.chars() {
        match quote {
            Some('\'') if c == '\'' => result.push_str("'\\''"),
            Some('"') if "$`\"\\".contains(c) => {
                result.push('\\');
                result.push(c);
            }
            Some(_) => result.push(c),
            None if !c.is_alphanumeric() && !"_.,+/@%:=~-".contains(c) => {
                result.push('\\');
                result.push(c);
            }
            None => result.push(c),
        }
    }
    if let Some(q) = quote
        && !value.ends_with('/')
    {
        result.push(q);
    }
    Some(result)
}

pub(super) fn path_request(context: &Context, cwd: &str) -> Option<(String, String)> {
    if context.tokens.len() < 2 || !cwd.starts_with('/') {
        return None;
    }
    let mut token = context.tokens.last()?.as_str();
    if token.starts_with("--")
        && let Some((_, value)) = token.split_once('=')
    {
        token = value;
    }
    if token.starts_with(['-', '~']) {
        return None;
    }
    let (parent, name) = token
        .rsplit_once('/')
        .map_or(("", token), |(path, name)| (&token[..path.len() + 1], name));
    let absolute = if parent.starts_with('/') {
        parent.to_owned()
    } else {
        format!("{cwd}/{parent}")
    };
    let mut parts = Vec::new();
    for part in absolute.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            _ => parts.push(part),
        }
    }
    Some((format!("/{}", parts.join("/")), name.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::{parse, path_request, suffix};

    #[test]
    fn parses_quotes_escaping_wrappers_and_rejects_expansion() {
        for (input, expected, index, quote) in [
            ("cd 'my dir/fi", vec!["cd", "my dir/fi"], 0, Some('\'')),
            (
                "sudo -u root env A=1 git che",
                vec!["sudo", "-u", "root", "env", "A=1", "git", "che"],
                5,
                None,
            ),
            (
                "echo x && nohup git st",
                vec!["nohup", "git", "st"],
                1,
                None,
            ),
            ("cd my\\ dir/fi", vec!["cd", "my dir/fi"], 0, None),
            ("cat \"a\\q", vec!["cat", "a\\q"], 0, Some('"')),
            ("sudo -u ro", vec!["sudo", "-u", "ro"], 0, None),
        ] {
            let context = parse(input).unwrap();
            assert_eq!(context.tokens, expected, "{input}");
            assert_eq!(context.command_index, index, "{input}");
            assert_eq!(context.quote, quote, "{input}");
        }
        for input in ["echo $HOME", "cat a*", "cd trailing\\", "echo `id`", "x\n"] {
            assert!(parse(input).is_none(), "{input:?}");
        }
    }

    #[test]
    fn suffix_is_literal_for_each_quote_mode() {
        assert_eq!(suffix("my", "my file", None).as_deref(), Some("\\ file"));
        assert_eq!(
            suffix("fi", "file's", Some('\'')).as_deref(),
            Some("le'\\''s'")
        );
        assert_eq!(
            suffix("fi", "file$`\"\\", Some('"')).as_deref(),
            Some("le\\$\\`\\\"\\\\\"")
        );
        assert_eq!(
            suffix("fo", "folder/", Some('\'')).as_deref(),
            Some("lder/")
        );
        assert_eq!(suffix("file", "file", Some('\'')).as_deref(), Some("'"));
        assert!(suffix("x", "x\n", None).is_none());
    }

    #[test]
    fn path_requests_respect_quotes_options_and_parent_directories() {
        for (input, expected) in [
            ("cat \"my dir/fi", ("/fixt/home/my dir", "fi")),
            ("cd ../fi", ("/fixt", "fi")),
            ("docker compose --file=/etc/co", ("/etc", "co")),
        ] {
            let result = path_request(&parse(input).unwrap(), "/fixt/home").unwrap();
            assert_eq!((result.0.as_str(), result.1.as_str()), expected);
        }
        assert!(path_request(&parse("cd ~/x").unwrap(), "/home").is_none());
        assert!(path_request(&parse("git --flag").unwrap(), "/home").is_none());
    }
}
