//! Interpret the data-only Fig specification without running shell commands.
use super::{INDEX, add, names, spec};
use serde_json::Value;
use std::collections::HashSet;

fn args(value: &Value) -> Vec<Value> {
    if let Some(values) = value.as_array() {
        values.clone()
    } else if value.is_object() {
        vec![value.clone()]
    } else {
        vec![]
    }
}

fn expand(mut node: Value, load: &impl Fn(&str) -> Option<Value>) -> Value {
    for _ in 0..8 {
        let loaded = match &node["loadSpec"] {
            Value::String(name) => load(name),
            Value::Object(_) => Some(node["loadSpec"].clone()),
            _ => None,
        };
        let Some(Value::Object(mut base)) = loaded else {
            break;
        };
        let next = base.remove("loadSpec").unwrap_or(Value::Null);
        if let Some(overrides) = node.as_object() {
            for (key, value) in overrides {
                if key != "loadSpec"
                    && !(value.is_null()
                        && matches!(key.as_str(), "subcommands" | "options" | "args"))
                {
                    base.insert(key.clone(), value.clone());
                }
            }
        }
        base.insert("loadSpec".into(), next);
        node = Value::Object(base);
    }
    node
}

fn options(node: &Value, inherited: &[Value]) -> Vec<Value> {
    inherited
        .iter()
        .cloned()
        .chain(node["options"].as_array().into_iter().flatten().cloned())
        .collect()
}

pub(super) fn matching(
    root: Value,
    words: &[String],
    token: &str,
    quote: Option<char>,
    load: &impl Fn(&str) -> Option<Value>,
) -> (Vec<(String, String)>, Option<bool>, bool) {
    let mut node = expand(root, load);
    let mut inherited = vec![];
    let mut used = HashSet::<String>::new();
    let mut position = 0;
    let mut pending: Vec<Value> = vec![];
    let mut end_options = false;
    let mut positional_started = false;
    for word in words {
        if let Some(arg) = pending.first()
            && (arg["isOptional"] != true || !word.starts_with('-'))
        {
            if arg["isVariadic"] != true {
                pending.remove(0);
            }
            continue;
        }
        pending.clear();
        if !end_options && word == "--" {
            end_options = true;
            continue;
        }
        if !end_options && word.starts_with('-') {
            let name = word.split('=').next().unwrap_or(word);
            let available = options(&node, &inherited);
            let mut matched = available
                .iter()
                .find(|v| names(&v["name"]).any(|n| n == name));
            if matched.is_none()
                && name.starts_with('-')
                && !name.starts_with("--")
                && name.len() > 2
            {
                for short in name[1..].chars() {
                    let short = format!("-{short}");
                    if let Some(option) = available
                        .iter()
                        .find(|v| names(&v["name"]).any(|n| n == short))
                    {
                        used.extend(names(&option["name"]).map(str::to_owned));
                        matched = Some(option);
                    }
                }
            }
            if let Some(option) = matched {
                used.extend(names(&option["name"]).map(str::to_owned));
                if !word.contains('=') {
                    pending = args(&option["args"]);
                }
            }
            continue;
        }
        let child = (!positional_started)
            .then(|| {
                node["subcommands"]
                    .as_array()
                    .and_then(|v| v.iter().find(|v| names(&v["name"]).any(|n| n == word)))
            })
            .flatten()
            .cloned();
        if let Some(child) = child {
            inherited.extend(
                node["options"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter(|v| v["isPersistent"] == true)
                    .cloned(),
            );
            node = expand(child, load);
            position = 0;
            used.clear();
        } else {
            positional_started = true;
            if args(&node["args"])
                .get(position)
                .is_none_or(|v| v["isVariadic"] != true)
            {
                position += 1;
            }
        }
    }
    if !token.is_empty()
        && quote.is_none()
        && pending.is_empty()
        && !positional_started
        && node["subcommands"]
            .as_array()
            .into_iter()
            .flatten()
            .any(|v| names(&v["name"]).any(|n| n == token))
    {
        return (vec![], None, true);
    }
    let available = options(&node, &inherited);
    let mut argument = pending
        .first()
        .cloned()
        .or_else(|| args(&node["args"]).get(position).cloned());
    let prefix = if !end_options && token.starts_with("--") {
        token.split_once('=').map(|(name, _)| {
            argument = available
                .iter()
                .find(|v| names(&v["name"]).any(|n| n == name))
                .and_then(|v| args(&v["args"]).first().cloned());
            format!("{name}=")
        })
    } else {
        None
    };
    let mut items = vec![];
    if pending.is_empty() && prefix.is_none() {
        if !positional_started {
            for row in node["subcommands"]
                .as_array()
                .into_iter()
                .flatten()
                .filter(|v| v["hidden"] != true)
            {
                for name in names(&row["name"]) {
                    add(
                        &mut items,
                        token,
                        name,
                        row["description"].as_str().unwrap_or_default(),
                        quote,
                    );
                }
            }
        }
        if !end_options && (token.is_empty() || token.starts_with('-')) {
            for row in available.iter().filter(|v| {
                v["hidden"] != true
                    && (v["isRepeatable"] == true
                        || v["isRepeatable"].as_f64().is_some_and(|n| n != 0.0)
                        || !names(&v["name"]).any(|n| used.contains(n)))
                    && !names(&v["exclusiveOn"]).any(|n| used.contains(n))
                    && !names(&v["dependsOn"]).any(|n| !used.contains(n))
            }) {
                for name in names(&row["name"]) {
                    add(
                        &mut items,
                        token,
                        name,
                        row["description"].as_str().unwrap_or_default(),
                        quote,
                    );
                }
            }
        }
    }
    let mut paths = token.contains('/').then_some(false);
    if let Some(arg) = argument {
        for row in arg["suggestions"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|v| v["hidden"] != true)
        {
            let value = row
                .get("insertValue")
                .unwrap_or_else(|| row.get("name").unwrap_or(row));
            for name in names(value) {
                let value = prefix
                    .as_ref()
                    .map_or_else(|| name.to_owned(), |p| format!("{p}{name}"));
                add(
                    &mut items,
                    token,
                    &value,
                    row["description"]
                        .as_str()
                        .or_else(|| arg["description"].as_str())
                        .unwrap_or_default(),
                    quote,
                );
            }
        }
        if arg["isCommand"] == true {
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
                    quote,
                );
            }
        }
        let name = names(&arg["name"])
            .collect::<Vec<_>>()
            .join(" ")
            .to_lowercase();
        if name.contains("folder") || name.contains("directory") {
            paths = Some(true);
        } else if name.contains("file")
            || name.contains("path")
            || names(&arg["template"]).any(|t| t == "filepaths")
        {
            paths = Some(false);
        } else if names(&arg["template"]).any(|t| t == "folders") {
            paths = Some(true);
        }
    }
    (items, paths, false)
}

pub(super) fn bundled(
    root: Value,
    words: &[String],
    token: &str,
    quote: Option<char>,
) -> (Vec<(String, String)>, Option<bool>, bool) {
    matching(root, words, token, quote, &|name| {
        spec(name).map(|v| v.as_ref().clone())
    })
}

#[cfg(test)]
mod tests {
    use super::matching;
    use serde_json::json;

    #[test]
    fn expands_data_specs_and_tracks_inherited_options_and_arguments() {
        let root = json!({"options":[{"name":["--global","-g"],"isPersistent":true}],"subcommands":[{"name":"child","loadSpec":"child-spec"}]});
        let load = |name: &str| {
            (name == "child-spec").then(|| {
                json!({
                    "options":[{"name":"--tail","args":{"name":"count"}},{"name":"--follow"}],
                    "args":[{"name":"first"},{"name":"file","template":"filepaths"}]
                })
            })
        };
        let run = |words: &[&str], token: &str| {
            matching(
                root.clone(),
                &words.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                token,
                None,
                &load,
            )
        };
        assert!(run(&["child"], "--g").0.iter().any(|v| v.0 == "lobal"));
        assert!(
            !run(&["child", "--global"], "--g")
                .0
                .iter()
                .any(|v| v.0 == "lobal")
        );
        assert!(
            !run(&["child", "--tail"], "--f")
                .0
                .iter()
                .any(|v| v.0 == "ollow")
        );
        assert!(
            run(&["child", "--tail", "10"], "--f")
                .0
                .iter()
                .any(|v| v.0 == "ollow")
        );
        assert_eq!(run(&["child", "one"], "two").1, Some(false));
    }

    #[test]
    fn optional_and_variadic_arguments_and_insert_values_follow_context() {
        let root = json!({"options":[{"name":"--maybe","args":{"name":"value","isOptional":true}},{"name":"--next"}],
            "args":[{"name":"many","isVariadic":true,"suggestions":[{"name":"label","insertValue":"literal"}]}]});
        let load = |_: &str| None;
        let run = |words: &[&str], token: &str| {
            matching(
                root.clone(),
                &words.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                token,
                None,
                &load,
            )
        };
        assert!(
            run(&["--maybe", "--next"], "l")
                .0
                .iter()
                .any(|v| v.0 == "iteral")
        );
        assert!(run(&["one", "two"], "l").0.iter().any(|v| v.0 == "iteral"));
    }
}
