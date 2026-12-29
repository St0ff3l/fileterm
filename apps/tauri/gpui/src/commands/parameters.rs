//! Command-template placeholders are numeric. Sparse indexes must stay
//! sparse even for an imported template with a very large parameter number.
use regex::{Captures, Regex};
use serde_json::Value;
use std::{
    cmp::Ordering,
    collections::{BTreeMap, BTreeSet},
    sync::LazyLock,
};

static PLACEHOLDER: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[p#([0-9]+)\]").unwrap());

pub(crate) fn indices(command: &str) -> Vec<usize> {
    PLACEHOLDER
        .captures_iter(command)
        .filter_map(|m| m[1].parse::<usize>().ok())
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

pub(crate) fn render(command: &str, values: &BTreeMap<usize, String>, keep_empty: bool) -> String {
    PLACEHOLDER
        .replace_all(command, |cap: &Captures<'_>| {
            cap[1]
                .parse::<usize>()
                .ok()
                .filter(|n| *n > 0)
                .and_then(|n| values.get(&n))
                .filter(|v| !v.is_empty())
                .cloned()
                .unwrap_or_else(|| {
                    if keep_empty {
                        cap[0].to_owned()
                    } else {
                        String::new()
                    }
                })
        })
        .into_owned()
}

pub(crate) fn batch_preview(command: &str, values: &BTreeMap<usize, String>) -> String {
    PLACEHOLDER
        .replace_all(command, |cap: &Captures<'_>| {
            cap[1]
                .parse::<usize>()
                .ok()
                .and_then(|n| values.get(&n))
                .cloned()
                .unwrap_or_else(|| cap[0].to_owned())
        })
        .into_owned()
}

pub(crate) fn compare(a: &Value, b: &Value) -> Ordering {
    a["order"]
        .as_f64()
        .unwrap_or_default()
        .total_cmp(&b["order"].as_f64().unwrap_or_default())
        .then_with(|| {
            a["name"]
                .as_str()
                .unwrap_or_default()
                .to_lowercase()
                .cmp(&b["name"].as_str().unwrap_or_default().to_lowercase())
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn placeholders_keep_sparse_indexes_and_literal_values_without_a_second_expansion() {
        let text = "[p#10]|[p#02]|[p#2]|[p#0]|[p#3]|[p#x]|[P#1]|[p#１]";
        assert_eq!(indices(text), vec![0, 2, 3, 10]);
        let values = BTreeMap::from([
            (2, "$1 [p#10]".into()),
            (10, "十".into()),
            (0, "ignored".into()),
            (3, String::new()),
        ]);
        assert_eq!(
            render(text, &values, true),
            "十|$1 [p#10]|$1 [p#10]|[p#0]|[p#3]|[p#x]|[P#1]|[p#１]"
        );
        assert_eq!(
            render(text, &values, false),
            "十|$1 [p#10]|$1 [p#10]|||[p#x]|[P#1]|[p#１]"
        );
        assert_eq!(render("[p#999999999999999999999999]", &values, false), "");
        assert!(indices("").is_empty());
    }
    #[test]
    fn order_precedes_name_with_default_zero() {
        let mut list = [
            json!({"name":"z"}),
            json!({"name":"b","order":1}),
            json!({"name":"A"}),
        ];
        list.sort_by(compare);
        assert_eq!(
            list.map(|v| v["name"].as_str().unwrap().to_owned()),
            ["A", "z", "b"]
        );
    }
}
