use std::fmt::Write as _;

use crate::sessions::file_encoding::{encode_text, normalize_encoding};
use crate::sessions::terminal::decode_terminal;
pub(super) use crate::sessions::terminal::TextDecoder;

pub(super) fn validate_modes(
    newline_mode: &str,
    input_mode: &str,
    output_mode: &str,
) -> Result<(), String> {
    if !matches!(newline_mode, "none" | "lf" | "cr" | "crlf") {
        return Err("串口换行模式无效".to_string());
    }
    if !matches!(input_mode, "text" | "hex") {
        return Err("串口输入模式无效".to_string());
    }
    if !matches!(output_mode, "text" | "hex") {
        return Err("串口输出模式无效".to_string());
    }
    Ok(())
}

pub(super) fn baud_rate(profile: &serde_json::Value) -> Result<u32, String> {
    let Some(value) = profile.get("baudRate") else {
        return Ok(115_200);
    };
    let value = value
        .as_u64()
        .ok_or_else(|| "串口波特率超出支持范围".to_string())?;
    let baud_rate = u32::try_from(value).map_err(|_| "串口波特率超出支持范围".to_string())?;
    if baud_rate == 0 {
        return Err("串口波特率必须大于 0".to_string());
    }
    Ok(baud_rate)
}

pub(super) fn normalize_newlines(value: &str, mode: &str) -> Result<String, String> {
    let replacement = match mode {
        "none" => return Ok(value.to_string()),
        "lf" => "\n",
        "cr" => "\r",
        "crlf" => "\r\n",
        _ => return Err("串口换行模式无效".to_string()),
    };
    let normalized = value.replace("\r\n", "\n").replace('\r', "\n");
    Ok(normalized.replace('\n', replacement))
}

fn newline_bytes(mode: &str) -> &'static [u8] {
    match mode {
        "lf" => b"\n",
        "cr" => b"\r",
        "crlf" => b"\r\n",
        _ => b"",
    }
}

// A split CRLF in immediate text mode is still a single logical Enter.
pub(super) fn immediate_text<'a>(data: &'a str, mode: &str, pending_cr: &mut bool) -> &'a str {
    if mode == "none" || data.is_empty() {
        return data;
    }
    let previous_cr = *pending_cr;
    *pending_cr = data.ends_with('\r');
    if previous_cr {
        data.strip_prefix('\n').unwrap_or(data)
    } else {
        data
    }
}

pub(super) fn encode_input(
    value: &str,
    encoding: &str,
    input_mode: &str,
    newline_mode: &str,
) -> Result<Vec<u8>, String> {
    let has_line_break = value.contains('\r') || value.contains('\n');
    let transformed = normalize_newlines(value, newline_mode)?;
    match input_mode {
        "text" => match normalize_encoding(encoding) {
            "gbk" | "gb18030" | "big5" | "shift_jis" | "euc-jp" | "euc-kr" | "windows-1252"
            | "iso-8859-1" => encode_text(&transformed, encoding),
            _ => Ok(transformed.into_bytes()),
        },
        "hex" => {
            // In hex mode Enter terminates the editor. Keep the actual line
            // ending when newlineMode is `none`; dropping it made Hex line
            // mode silently send no terminator at all.
            let content = transformed.replace(['\r', '\n'], "");
            let mut bytes = parse_hex(&content)?;
            if has_line_break {
                let line_ending = if newline_mode == "none" {
                    if value.contains("\r\n") {
                        b"\r\n".as_slice()
                    } else if value.contains('\r') {
                        b"\r".as_slice()
                    } else {
                        b"\n".as_slice()
                    }
                } else {
                    newline_bytes(newline_mode)
                };
                bytes.extend_from_slice(line_ending);
            }
            Ok(bytes)
        }
        _ => Err("串口输入模式无效".to_string()),
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum SerialInputChunk {
    Line { value: String, terminator: String },
    LineContinuation(String),
    Immediate(u8),
}

fn consume_input(
    buffer: &mut String,
    data: &str,
    pending_lf_after_cr: &mut bool,
) -> Vec<SerialInputChunk> {
    let mut ready_lines = Vec::new();
    for character in data.chars() {
        if *pending_lf_after_cr {
            *pending_lf_after_cr = false;
            if character == '\n' {
                if let Some(SerialInputChunk::Line { terminator, .. }) = ready_lines.last_mut() {
                    *terminator = "\r\n".to_string();
                } else {
                    // CR and LF can arrive in separate renderer input events.
                    // Keep the second byte instead of dropping it; the worker
                    // decides whether newline normalization should apply.
                    ready_lines.push(SerialInputChunk::LineContinuation("\n".to_string()));
                }
                continue;
            }
        }
        match character {
            '\r' => {
                ready_lines.push(SerialInputChunk::Line {
                    value: std::mem::take(buffer),
                    terminator: "\r".to_string(),
                });
                *pending_lf_after_cr = true;
            }
            '\n' => ready_lines.push(SerialInputChunk::Line {
                value: std::mem::take(buffer),
                terminator: "\n".to_string(),
            }),
            '\u{8}' | '\u{7f}' => {
                buffer.pop();
            }
            character if character.is_ascii_control() && character != '\t' => {
                // Ctrl+C is the conventional line-cancel key. Send the byte
                // immediately, but do not leave the canceled command in the
                // local line editor for the next Enter press.
                if character == '\u{3}' {
                    buffer.clear();
                }
                ready_lines.push(SerialInputChunk::Immediate(character as u8));
            }
            _ => buffer.push(character),
        }
    }
    ready_lines
}

pub(super) fn consume_hex_input(
    buffer: &mut String,
    data: &str,
    pending_lf_after_cr: &mut bool,
) -> Vec<SerialInputChunk> {
    consume_input(buffer, data, pending_lf_after_cr)
}

pub(super) fn consume_line_input(
    buffer: &mut String,
    data: &str,
    pending_lf_after_cr: &mut bool,
) -> Vec<SerialInputChunk> {
    consume_input(buffer, data, pending_lf_after_cr)
}

pub(super) fn parse_hex(value: &str) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    for token in value.split(|character: char| {
        character.is_ascii_whitespace() || matches!(character, ':' | ',' | '_')
    }) {
        if token.is_empty() {
            continue;
        }
        let digits = token
            .strip_prefix("0x")
            .or_else(|| token.strip_prefix("0X"))
            .unwrap_or(token);
        if digits.is_empty() || digits.len() % 2 != 0 {
            return Err("Hex 输入必须按两个字符表示一个字节".to_string());
        }
        if !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
            return Err("Hex 输入包含无效字节，请使用 00 到 FF".to_string());
        }
        for index in (0..digits.len()).step_by(2) {
            let byte = u8::from_str_radix(&digits[index..index + 2], 16)
                .map_err(|_| "Hex 输入包含无效字节".to_string())?;
            bytes.push(byte);
        }
    }
    Ok(bytes)
}

pub(super) fn stream_display(
    decoder: &mut TextDecoder,
    bytes: &[u8],
    output_mode: &str,
) -> Result<String, String> {
    match output_mode {
        "text" => Ok(decoder.decode(bytes)),
        "hex" => Ok(format_hex(bytes)),
        _ => Err("串口输出模式无效".to_string()),
    }
}

pub(super) fn display(bytes: &[u8], encoding: &str, output_mode: &str) -> Result<String, String> {
    match output_mode {
        "text" => Ok(decode_terminal(bytes, encoding)),
        "hex" => Ok(format_hex(bytes)),
        _ => Err("串口输出模式无效".to_string()),
    }
}

pub(super) fn format_hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len().saturating_mul(3));
    // Consecutive reads and local echo share the same terminal stream.
    for byte in bytes {
        let _ = write!(output, "{byte:02X} ");
    }
    output
}

#[cfg(test)]
mod tests;
