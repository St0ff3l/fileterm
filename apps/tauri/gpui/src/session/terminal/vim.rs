use vt100::{Color, MouseProtocolMode, Screen};

// Match the localized labels in renderer/xterm-adapters/terminal-vim-selection.ts.
// Character and line modes both span the full intervening rows.
fn block_mode(line: &str) -> Option<bool> {
    let (_, tail) = line.split_once("--")?;
    let (label, _) = tail.split_once("--")?;
    if !label.starts_with(char::is_whitespace)
        || !label.ends_with(char::is_whitespace)
        || label.trim().encode_utf16().count() > 64
    {
        return None;
    }
    match label
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .as_str()
    {
        "VISUAL"
        | "VISUELE"
        | "VIZUÁLNÍ"
        | "VISUEL"
        | "VISUELL"
        | "VIDUMA"
        | "VALINTA"
        | "RADHARCACH"
        | "VIZUÁLIS"
        | "ԶՆՆԱԿԱՆ ՌԵԺԻՄ"
        | "VISUALE"
        | "ビジュアル"
        | "비주얼"
        | "VISUEEL"
        | "WIZUALNY"
        | "РЕЖИМ ВИЗУАЛЬНЫЙ ПОСИМВОЛЬНЫЙ"
        | "VIZUÁLNE"
        | "ВИЗУЕЛНО"
        | "காட்சி"
        | "GÖRSEL"
        | "ВИБІР"
        | "CHẾ ĐỘ VISUAL"
        | "可视"
        | "選取" => Some(false),
        "VISUAL LINE"
        | "VISUELE REËL"
        | "VIZUÁLNÍ ŘÁDEK"
        | "VISUAL LÍNIA"
        | "VISUEL LINJE"
        | "VISUELL ZEILE"
        | "VIDUMA LINIO"
        | "LÍNEA VISUAL"
        | "VALINTARIVI"
        | "VISUEL LIGNE"
        | "LÍNE RADHARCACH"
        | "VIZUÁLIS SOR"
        | "ԶՆՆԱԿԱՆ ՏՈՂ"
        | "VISUALE RIGA"
        | "ビジュアル 行"
        | "비주얼 라인"
        | "VISUELL LINJE"
        | "VISUELE REGEL"
        | "WIZUALNY LINIOWY"
        | "VISUAL/LINHA"
        | "РЕЖИМ ВИЗУАЛЬНЫЙ ПОСТРОЧНЫЙ"
        | "VIZUÁLNE RIADKY"
        | "ВИЗУЕЛНА ЛИНИЈА"
        | "VISUELL RAD"
        | "காட்சி வரி"
        | "GÖRSEL SATIR"
        | "ВИБІР РЯДКІВ"
        | "DÒNG VISUAL"
        | "可视 行"
        | "[行]" => Some(false),
        "VISUAL BLOCK"
        | "VISUELE BLOK"
        | "VIZUÁLNÍ BLOK"
        | "VISUAL BLOC"
        | "VISUEL BLOK"
        | "VISUELL BLOCK"
        | "VIDUMA BLOKO"
        | "BLOQUE VISUAL"
        | "VALINTALOHKO"
        | "VISUEL BLOC"
        | "BLOC RADHARCACH"
        | "VIZUÁLIS BLOKK"
        | "ԶՆՆԱԿԱՆ ԲԼՈԿ"
        | "VISUALE BLOCCO"
        | "ビジュアル 矩形"
        | "비주얼 블록"
        | "VISUELL BLOKK"
        | "VISUEEL BLOK"
        | "WIZUALNY BLOKOWY"
        | "VISUAL/BLOCO"
        | "РЕЖИМ ВИЗУАЛЬНЫЙ БЛОЧНЫЙ"
        | "VIZUÁLNY BLOK"
        | "ВИЗУЕЛНИ БЛОК"
        | "VISUELLT BLOCK"
        | "விசுவல் பிளாக்"
        | "GÖRSEL BLOK"
        | "ВИБІР БЛОКУ"
        | "KHỐI VISUAL"
        | "可视 块"
        | "[區塊]" => Some(true),
        _ => None,
    }
}

fn highlight(s: &Screen, row: u16) -> Option<std::ops::Range<u16>> {
    let mut left = None;
    let mut right = 0;
    for col in 0..s.size().1.get() {
        let cell = s.cell(row, col)?;
        if !cell.is_wide_continuation() && (cell.inverse() || cell.bgcolor() != Color::Default) {
            left.get_or_insert(col);
            right = col + if cell.is_wide() { 2 } else { 1 };
        }
    }
    Some(left?..right)
}

// Vim owns the mouse. Only explicit Copy may use its visible highlighted range.
pub(super) fn selection(s: &Screen) -> Option<String> {
    if s.mouse_protocol_mode() == MouseProtocolMode::None {
        return None;
    }
    let (rows, cols) = s.size();
    let (cursor, col) = s.cursor_position();
    let cursor = u16::try_from(s.scrollback()).ok()?.checked_add(cursor)?;
    let cell = s.cell(cursor, col)?;
    let block = (0..rows.get())
        .rev()
        .find_map(|row| block_mode(&s.contents_between(row, 0, row, cols.get())))?;
    let end = col + if cell.is_wide() { 2 } else { 1 };
    let Some(mut middle) =
        highlight(s, cursor).filter(|r| col >= r.start.saturating_sub(1) && col <= r.end)
    else {
        let text = s.contents_between(cursor, col, cursor, end);
        return (!text.is_empty()).then_some(text);
    };
    if col < middle.start {
        middle.start = col;
        middle.end = middle.end.max(end);
    }
    let mut spans = vec![(cursor, middle)];
    for row in (0..cursor).rev() {
        let Some(range) = highlight(s, row) else {
            break;
        };
        spans.push((row, range));
    }
    spans.reverse();
    for row in cursor + 1..rows.get() {
        let Some(range) = highlight(s, row) else {
            break;
        };
        spans.push((row, range));
    }
    let mut text = String::new();
    for (i, (row, span)) in spans.iter().enumerate() {
        if i > 0 {
            text.push('\n');
        }
        let start = if block || i == 0 { span.start } else { 0 };
        let end = if block || i + 1 == spans.len() {
            span.end
        } else {
            cols.get()
        };
        text.push_str(s.contents_between(*row, start, *row, end).trim_end());
    }
    (!text.is_empty()).then_some(text)
}

#[cfg(test)]
mod tests {
    use super::selection;
    #[test]
    fn localized_block_and_linear_selection_keep_wide_characters() {
        let mut p = vt100::Parser::default();
        p.process(
            "a\x1b[7m中文\x1b[0mb\r\nc\x1b[44mxy\x1b[0mz\x1b[8;1H-- 可视 块 --\x1b[1;2H".as_bytes(),
        );
        assert_eq!(selection(p.screen()), None);
        p.process(b"\x1b[?1000h");
        assert_eq!(selection(p.screen()).as_deref(), Some("中文\nxy"));
        p.process(b"\x1b[8;1H\x1b[K-- VISUAL LINE -- 2\x1b[1;2H");
        assert_eq!(selection(p.screen()).as_deref(), Some("中文b\ncxy"));
        p.process(b"\x1b[8;1H\x1b[K-- INSERT --\x1b[1;2H");
        assert_eq!(selection(p.screen()), None);
    }
    #[test]
    fn cursor_only_does_not_copy_an_unrelated_panel() {
        let mut p = vt100::Parser::default();
        p.process(
            "\x1b[?1002h界\x1b[5;1H\x1b[7mpanel\x1b[0m\x1b[8;1H-- VISUAL --\x1b[H".as_bytes(),
        );
        assert_eq!(selection(p.screen()).as_deref(), Some("界"));
    }
}
