use super::*;

fn send_text(
    text: String,
    typed: bool,
    zh: bool,
    mut send: impl FnMut(DesktopInput) -> Result<(), &'static str>,
) -> Result<(), &'static str> {
    if text.is_empty() {
        return Ok(());
    }
    if !typed {
        if text.len() > 16 * 1024 {
            return Err(tr(
                zh,
                "剪贴板文本超过 16 KB。",
                "Clipboard text exceeds 16 KB.",
            ));
        }
        return send(DesktopInput::Clipboard { text });
    }
    let mut remaining = text.as_str();
    while !remaining.is_empty() {
        let (head, tail) = remaining.split_at(remaining.floor_char_boundary(256));
        send(DesktopInput::Text {
            text: head.to_owned(),
        })?;
        remaining = tail;
    }
    Ok(())
}

pub(super) fn apply(
    d: &mut Desktop,
    action: Action,
    zh: bool,
    cx: &mut App,
) -> Result<(), &'static str> {
    let surface = d
        .surface
        .as_ref()
        .filter(|s| !s.closed())
        .ok_or("Remote desktop disconnected")?;
    if matches!(action, Action::Receive) {
        let (version, text) = surface.clipboard_snapshot()?;
        let text = text.ok_or(tr(
            zh,
            "远端剪贴板暂无文本。",
            "The remote clipboard has no text.",
        ))?;
        d.clipboard.remember(version, &text);
        cx.write_to_clipboard(ClipboardItem::new_string(text));
    } else if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
        send_text(text, matches!(action, Action::Type), zh, |event| {
            if let DesktopInput::Clipboard { text } = &event {
                let value = text.clone();
                surface.send(event)?;
                d.clipboard.last = value;
                Ok(())
            } else {
                surface.send(event)
            }
        })?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{DesktopInput, send_text};

    #[test]
    fn clipboard_limit_counts_utf8_bytes_and_skips_empty_text() {
        let text = "界".repeat(5461) + "a";
        send_text(text.clone(), false, true, |e| {
            assert!(matches!(e,DesktopInput::Clipboard{text} if text.len()==16384));
            Ok(())
        })
        .unwrap();
        assert_eq!(
            send_text(text + "a", false, true, |_| panic!()),
            Err("剪贴板文本超过 16 KB。")
        );
        send_text(String::new(), false, false, |_| panic!()).unwrap();
    }

    #[test]
    fn typing_keeps_unicode_intact_and_stops_at_first_queue_error() {
        let input = "a".repeat(255) + &"🦀中文".repeat(2000);
        let mut received = String::new();
        send_text(input.clone(), true, false, |event| {
            let DesktopInput::Text { text } = event else {
                panic!()
            };
            assert!((1..=256).contains(&text.len()));
            received.push_str(&text);
            Ok(())
        })
        .unwrap();
        assert_eq!(received, input);
        let mut count = 0;
        assert_eq!(
            send_text(input, true, false, |_| {
                count += 1;
                Err("full")
            }),
            Err("full")
        );
        assert_eq!(count, 1);
    }
}
