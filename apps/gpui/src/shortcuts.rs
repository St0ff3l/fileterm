use crate::{Store, Workspace};
use fileterm_lib::commands;
use gpui_kit::{Context, FocusHandle, KeyDownEvent, Window};
use std::collections::BTreeMap;

// GPUI can report "+" on key-down and "=" on key-up if Shift is released first.
const SHIFTED: &str = r#"~!@#$%^&*()_+{}|:"<>?"#;
const BASE: &str = r#"`1234567890-=[]\;',./"#;
const _: () = assert!(SHIFTED.len() == BASE.len());
pub(crate) fn physical_key(name: &str) -> &str {
    if name.len() == 1
        && let Some(i) = SHIFTED.find(name)
    {
        &BASE[i..i + 1]
    } else {
        name
    }
}

// GPUI on Windows folds Shift into printable punctuation. Restore it for
// shortcut matching only, leaving text input and remote key delivery intact.
pub(crate) fn shortcut_event(
    event: &KeyDownEvent,
    shift_down: bool,
) -> std::borrow::Cow<'_, KeyDownEvent> {
    let k = &event.keystroke;
    let base = physical_key(&k.key);
    if base == k.key || !(k.modifiers.shift || shift_down) {
        return std::borrow::Cow::Borrowed(event);
    }
    let mut normalized = event.clone();
    normalized.keystroke.key = base.to_owned();
    normalized.keystroke.modifiers.shift = true;
    std::borrow::Cow::Owned(normalized)
}

pub(crate) fn shifted_ascii(key: u8) -> u8 {
    BASE.find(char::from(key))
        .map_or_else(|| key.to_ascii_uppercase(), |i| SHIFTED.as_bytes()[i])
}

const KEY: &str = "fileterm.shortcuts";
const RANGE: &str = "1–9";
const MAC: bool = cfg!(target_os = "macos");
const WIN: bool = cfg!(windows);
const ACTIONS: [(&str, &str, &str); 18] = [
    ("newTab", "Meta+T", "Ctrl+Shift+T"),
    (
        "numbers",
        "Meta+1–9",
        if WIN { "Alt+1–9" } else { "Ctrl+1–9" },
    ),
    ("anglePrevious", "Shift+Meta+Comma", ""),
    ("angleNext", "Shift+Meta+Period", ""),
    ("previous", "Alt+Meta+ArrowLeft", "Ctrl+PageUp"),
    ("next", "Alt+Meta+ArrowRight", "Ctrl+PageDown"),
    ("cycleNext", "Ctrl+Tab", "Ctrl+Tab"),
    ("cyclePrevious", "Ctrl+Shift+Tab", "Ctrl+Shift+Tab"),
    ("close", "Meta+W", "Ctrl+Shift+W"),
    ("quit", "Meta+Q", "Alt+F4"),
    ("copy", "Meta+C", "Ctrl+Shift+C"),
    ("paste", "Meta+V", "Ctrl+Shift+V"),
    (
        "find",
        "Meta+F",
        if WIN { "Ctrl+Alt+F" } else { "Ctrl+Shift+F" },
    ),
    ("splitVertical", "Meta+D", "Alt+Shift+Equal"),
    ("splitHorizontal", "Shift+Meta+D", "Alt+Shift+Minus"),
    ("zoomIn", "Meta+Equal", "Ctrl+Shift+Equal"),
    ("zoomOut", "Meta+Minus", "Ctrl+Shift+Minus"),
    ("zoomReset", "Meta+0", "Ctrl+0"),
];
const SPECIAL: &[(&str, &str)] = &[
    ("Equal", "+"),
    ("Minus", "-"),
    ("Comma", ","),
    ("Period", "."),
    ("Slash", "/"),
    ("Backslash", "\\"),
    ("Semicolon", ";"),
    ("Quote", "'"),
    ("Backquote", "~"),
    ("BracketLeft", "["),
    ("BracketRight", "]"),
    ("ArrowLeft", "←"),
    ("ArrowRight", "→"),
    ("ArrowUp", "↑"),
    ("ArrowDown", "↓"),
];

pub fn default_key(action: &str) -> &'static str {
    ACTIONS
        .iter()
        .find(|a| a.0 == action)
        .map(|a| if MAC { a.1 } else { a.2 })
        .unwrap_or("")
}
pub fn native(action: &str) -> bool {
    action == "quit" || MAC && matches!(action, "close" | "copy" | "paste")
}

fn supported(key: &str) -> bool {
    key.len() == 1 && (key.as_bytes()[0].is_ascii_uppercase() || key.as_bytes()[0].is_ascii_digit())
        || matches!(
            key,
            "Tab" | "PageUp" | "PageDown" | "Home" | "End" | "Insert" | "Space" | "Enter"
        )
        || SPECIAL.iter().any(|a| a.0 == key)
        || (1..=12).any(|i| key == format!("F{i}"))
}
fn valid(action: &str, binding: &str) -> bool {
    if default_key(action).is_empty() {
        return false;
    }
    if binding.is_empty() {
        return !native(action);
    }
    let mut parts: Vec<_> = binding.split('+').collect();
    let key = parts.pop().unwrap();
    if !(if action == "numbers" {
        key == RANGE
    } else {
        supported(key)
    }) {
        return false;
    }
    if !parts.iter().any(|&p| p != "Shift") && !(key.starts_with('F') && key.len() > 1) {
        return false;
    }
    if !MAC && parts.contains(&"Meta") {
        return false;
    }
    if !["Ctrl", "Alt", "Shift", "Meta"]
        .into_iter()
        .filter(|p| parts.contains(p))
        .eq(parts.iter().copied())
    {
        return false;
    }
    !matches!(
        binding,
        "Ctrl+W"
            | "Ctrl+C"
            | "Ctrl+V"
            | "Ctrl+X"
            | "Ctrl+A"
            | "Ctrl+Z"
            | "Ctrl+Y"
            | "Ctrl+F"
            | "Meta+X"
            | "Meta+A"
            | "Meta+Z"
            | "Shift+Meta+Z"
            | "Meta+Tab"
            | "Meta+Space"
            | "Alt+Tab"
            | "Alt+Shift+Tab"
            | "Ctrl+Alt+Tab"
            | "Ctrl+Alt+Shift+Tab"
            | "F12"
    )
}
fn expand(binding: &str) -> Vec<String> {
    if binding.is_empty() {
        return vec![];
    }
    if binding.ends_with(RANGE) {
        return (1..=9)
            .map(|i| binding.replace(RANGE, &i.to_string()))
            .collect();
    }
    let mut keys = vec![binding.to_owned()];
    match binding {
        "Meta+Equal" | "Meta+Minus" | "Meta+0" => keys.push(format!("Shift+{binding}")),
        "Ctrl+0" => keys.push("Ctrl+Shift+0".into()),
        _ => {}
    }
    keys
}
pub fn format_key(binding: &str) -> String {
    match binding {
        "Shift+Meta+Comma" => return "⌘<".into(),
        "Shift+Meta+Period" => return "⌘>".into(),
        _ => {}
    }
    let mut parts: Vec<_> = binding.split('+').collect();
    let last = parts.pop().unwrap();
    let suffix = SPECIAL.iter().find(|a| a.0 == last).map_or(last, |a| a.1);
    if parts.contains(&"Meta") {
        let mut s = String::new();
        for part in parts {
            s.push_str(match part {
                "Ctrl" => "⌃",
                "Alt" => "⌥",
                "Shift" => "⇧",
                "Meta" => "⌘",
                _ => "",
            });
        }
        s + suffix
    } else {
        parts.push(suffix);
        parts.join("+")
    }
}
pub fn chord(e: &KeyDownEvent, numbers: bool) -> Option<String> {
    let k = &e.keystroke;
    let m = k.modifiers;
    if e.prefer_character_input
        || !(m.control || m.alt || m.platform || k.key.starts_with('f') && k.key.len() > 1)
    {
        return None;
    }
    let raw = k.key.as_str();
    let upper = raw.to_ascii_uppercase();
    let key = match raw {
        "=" | "+" => "Equal",
        "-" | "_" => "Minus",
        "<" => "Comma",
        ">" => "Period",
        ")" => "0",
        "`" => "Backquote",
        "left" => "ArrowLeft",
        "right" => "ArrowRight",
        "up" => "ArrowUp",
        "down" => "ArrowDown",
        "pageup" => "PageUp",
        "pagedown" => "PageDown",
        "home" => "Home",
        "end" => "End",
        "insert" => "Insert",
        "space" => "Space",
        "enter" | "return" => "Enter",
        "tab" => "Tab",
        _ => SPECIAL
            .iter()
            .find(|a| a.1 == raw)
            .map_or(upper.as_str(), |a| a.0),
    };
    if !supported(key) || numbers && !matches!(key.parse::<u8>(), Ok(1..=9)) {
        return None;
    }
    let mut parts = Vec::new();
    if m.control {
        parts.push("Ctrl");
    }
    if m.alt {
        parts.push("Alt");
    }
    if m.shift || matches!(raw, "<" | ">") {
        parts.push("Shift");
    }
    if m.platform {
        parts.push("Meta");
    }
    parts.push(if numbers { RANGE } else { key });
    Some(parts.join("+"))
}

#[derive(Default)]
pub struct Bindings {
    overrides: BTreeMap<String, String>,
    owners: BTreeMap<String, &'static str>,
}
impl Bindings {
    pub(crate) fn load(store: &Store) -> Result<Self, String> {
        let data = commands::app_get_ui_state_item(store.app.clone(), KEY.into())
            .map_err(|e| e.to_string())?
            .map(|s| serde_json::from_str(&s))
            .transpose()
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        Ok(Self::new(data))
    }

    fn new(mut overrides: BTreeMap<String, String>) -> Self {
        overrides.retain(|a, b| valid(a, b) && b != default_key(a));
        let mut model = Self {
            overrides,
            owners: BTreeMap::new(),
        };
        for (action, _, _) in ACTIONS {
            for key in expand(model.binding(action)) {
                model.owners.insert(key, action);
            }
        }
        for (action, _, _) in ACTIONS {
            if native(action) {
                model.owners.insert(default_key(action).into(), action);
            }
        }
        model
    }
    pub fn label(&self, action: &str) -> String {
        format_key(self.binding(action))
    }
    pub fn binding(&self, action: &str) -> &str {
        self.overrides
            .get(action)
            .map_or(default_key(action), String::as_str)
    }
    pub fn action(&self, e: &KeyDownEvent) -> Option<&'static str> {
        self.owners.get(&chord(e, false)?).copied()
    }
    pub fn change(&self, action: &str, key: String) -> Result<Self, &'static str> {
        if !valid(action, &key) {
            return Err("invalid");
        }
        for k in expand(&key) {
            if let Some(&owner) = self.owners.get(&k)
                && owner != action
            {
                return Err(owner);
            }
        }
        let mut next = self.overrides.clone();
        next.insert(action.into(), key);
        Ok(Self::new(next))
    }
    pub fn save(&self, store: &Store) -> Result<(), fileterm_lib::AppError> {
        commands::app_set_ui_state_item(
            store.app.clone(),
            KEY.into(),
            serde_json::json!(self.overrides).to_string(),
        )
    }
}
pub struct Shortcuts {
    pub model: Bindings,
    pub recording: Option<&'static str>,
    pub focus: FocusHandle,
}
impl Shortcuts {
    pub fn new(store: &Store, w: &mut Window, cx: &mut Context<Workspace>) -> Self {
        let focus = cx.focus_handle();
        cx.on_blur(&focus, w, |ws, _, cx| {
            ws.shortcuts.recording = None;
            cx.notify();
        })
        .detach();
        Self {
            model: Bindings::load(store).unwrap_or_else(|_| Bindings::new(BTreeMap::new())),
            recording: None,
            focus,
        }
    }
}

#[test]
fn preserves_reserved_keys_and_checks_expanded_conflicts() {
    let m = Bindings::new(BTreeMap::new());
    for (a, _, _) in ACTIONS {
        if !default_key(a).is_empty() {
            assert!(valid(a, default_key(a)), "{a}");
        }
    }
    for key in [
        "Ctrl+C",
        "Alt+Tab",
        "Shift+F",
        "F12",
        "Alt+Ctrl+E",
        "Ctrl+Ctrl+E",
    ] {
        assert!(!valid("find", key), "{key}");
    }
    assert!(!valid("quit", ""));
    let digit = default_key("numbers").replace(RANGE, "7");
    assert_eq!(m.change("find", digit).err(), Some("numbers"));
    let changed = m.change("find", "F7".into()).unwrap();
    assert_eq!(
        changed.change("splitVertical", "F7".into()).err(),
        Some("find")
    );
    let cleared = changed.change("find", "".into()).unwrap();
    assert!(!cleared.owners.contains_key("F7"));
    assert_eq!(format_key("Shift+Meta+Comma"), "⌘<");
    assert_eq!(format_key("Ctrl+Shift+Equal"), "Ctrl+Shift++");
}

#[test]
fn shifted_symbols_match_physical_shortcuts_without_changing_text_input() {
    let bindings = Bindings::new(BTreeMap::new());
    let event = |key: &str| {
        let mut keystroke = gpui_kit::Keystroke::parse("ctrl-a").unwrap();
        keystroke.key = key.to_owned();
        KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        }
    };
    for (symbol, key) in [
        ("+", "Equal"),
        ("_", "Minus"),
        ("?", "Slash"),
        ("{", "BracketLeft"),
        ("!", "1"),
        ("(", "9"),
    ] {
        let raw = event(symbol);
        let normalized = shortcut_event(&raw, true);
        assert_eq!(chord(&normalized, false), Some(format!("Ctrl+Shift+{key}")));
        assert_eq!(raw.keystroke.key, symbol);
        assert!(!raw.keystroke.modifiers.shift);
    }
    let raw = event("+");
    assert_eq!(
        chord(&shortcut_event(&raw, false), false).as_deref(),
        Some("Ctrl+Equal")
    );
    assert_eq!(
        chord(&shortcut_event(&event("("), true), true).as_deref(),
        Some("Ctrl+Shift+1–9")
    );
    if !MAC {
        assert_eq!(bindings.action(&shortcut_event(&raw, true)), Some("zoomIn"));
        let mut split = event("_");
        split.keystroke.modifiers = gpui_kit::Modifiers::alt();
        assert_eq!(
            bindings.action(&shortcut_event(&split, true)),
            Some("splitHorizontal")
        );
        split.prefer_character_input = true;
        assert_eq!(bindings.action(&shortcut_event(&split, true)), None);
    }
}

#[cfg(windows)]
#[gpui_kit::test]
fn folded_number_shortcuts_select_first_and_last_tab(cx: &mut gpui_kit::TestAppContext) {
    use gpui_kit::{Keystroke, Modifiers, test::TestWindowExt};
    let (view, cx, root) = crate::visual::open_workspace(cx);
    cx.update(|w, cx| {
        view.update(cx, |ws, cx| {
            ws.shortcuts.model = ws
                .shortcuts
                .model
                .change("numbers", format!("Ctrl+Shift+{RANGE}"))
                .unwrap();
            ws.new_home(cx);
            ws.new_home(cx);
            ws.focus.focus(w, cx);
        });
        w.render_frame(cx);
    });
    cx.simulate_modifiers_change(Modifiers::control_shift());
    for (symbol, expected) in [("!", 0), ("(", 2), ("@", 1)] {
        let mut keystroke = Keystroke::parse("ctrl-a").unwrap();
        keystroke.key = symbol.to_owned();
        cx.simulate_event(KeyDownEvent {
            keystroke,
            is_held: false,
            prefer_character_input: false,
        });
        cx.run_until_parked();
        cx.update(|_, cx| assert_eq!(view.read(cx).sessions.home, expected));
    }
    std::fs::remove_dir_all(root).unwrap();
}
