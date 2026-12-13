use crate::sessions::terminal::TextDecoder;
use crate::sessions::terminal_input::TerminalInputMode;

#[derive(Clone, Copy)]
struct SshInteractiveInputOptions {
    backspace_sends_ctrl_h: bool,
    delete_sends_del: bool,
    character_input: bool,
    encoding: &'static str,
}

impl SshInteractiveInputOptions {
    fn from_profile(profile: &Value) -> Self {
        Self {
            backspace_sends_ctrl_h: profile.get("backspaceKey").and_then(Value::as_str)
                == Some("Ctrl-H"),
            delete_sends_del: profile.get("deleteKey").and_then(Value::as_str) == Some("ASCII"),
            character_input: profile
                .get("sshInputCompatibility")
                .and_then(Value::as_bool)
                == Some(true),
            encoding: match normalize_encoding(
                profile
                    .get("encoding")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ) {
                encoding @ ("gbk" | "gb18030") => encoding,
                _ => "utf-8",
            },
        }
    }

    fn prepare(self, input: &mut TerminalInput<String>) {
        let replacement = match input.as_str() {
            "\x7f" if self.backspace_sends_ctrl_h => "\x08",
            "\x1b[3~" if self.delete_sends_del => "\x7f",
            _ => "",
        };
        if !replacement.is_empty() {
            input.data.clear();
            input.data.push_str(replacement);
        }

        if !self.character_input || input.len() <= 1 || !input.write_receipts.is_empty() {
            return;
        }
        let character_count = input.chars().count();
        if character_count > 1
            && (input.mode == TerminalInputMode::Ime || character_count <= 32)
            && !input.chars().any(char::is_control)
        {
            input.mode = TerminalInputMode::Character;
        }
    }
}

enum SshInteractiveDecoder {
    Utf8(SshUtf8Decoder),
    Legacy(TextDecoder),
}

impl SshInteractiveDecoder {
    fn new(encoding: &str) -> Self {
        if encoding == "utf-8" {
            Self::Utf8(SshUtf8Decoder::default())
        } else {
            Self::Legacy(TextDecoder::new(encoding))
        }
    }

    fn decode(&mut self, bytes: &[u8]) -> String {
        match self {
            Self::Utf8(decoder) => decoder.decode(bytes),
            Self::Legacy(decoder) => decoder.decode(bytes),
        }
    }

    fn finish(&mut self) -> String {
        match self {
            Self::Utf8(decoder) => decoder.finish(),
            Self::Legacy(decoder) => decoder.finish(),
        }
    }
}

async fn write_ssh_interactive_input(
    writer: &SshShellWriteHalf,
    mut input: TerminalInput<Vec<u8>>,
    encoding: &str,
    cancellation: &CancellationToken,
) -> Result<(), String> {
    if input.mode != TerminalInputMode::Character {
        if encoding != "utf-8" {
            let text = std::str::from_utf8(&input).map_err(|error| error.to_string())?;
            input.data = encode_text(text, encoding)?;
        }
        return write_shell_data(writer, input).await;
    }

    let text = std::str::from_utf8(&input).map_err(|error| error.to_string())?;
    if encoding != "utf-8" {
        // Validate the whole input before sending any part of an unencodable command.
        encode_text(text, encoding)?;
    }
    for character in text.chars() {
        let mut buffer = [0; 4];
        let bytes = encode_text(character.encode_utf8(&mut buffer), encoding)?;
        tokio::select! {
            biased;
            _ = cancellation.cancelled() => return Err("SSH terminal write canceled".to_string()),
            result = write_shell_data(writer, bytes) => result?,
        }
    }
    Ok(())
}
