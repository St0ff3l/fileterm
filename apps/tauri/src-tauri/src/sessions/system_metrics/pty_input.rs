use std::borrow::Cow;

#[derive(Clone, Debug)]
pub enum ExecPty {
    None,
    Standard,
    Sudo(String),
}

impl From<bool> for ExecPty {
    fn from(requested: bool) -> Self {
        if requested {
            Self::Standard
        } else {
            Self::None
        }
    }
}

pub(crate) struct PtyInput {
    mode: ExecPty,
    pending: Option<Vec<u8>>,
    window: Vec<u8>,
}

impl PtyInput {
    pub(super) fn new(mode: ExecPty, stdin: Option<&[u8]>) -> Self {
        let pending = if matches!(mode, ExecPty::None) {
            None
        } else {
            stdin.map(<[u8]>::to_vec)
        };
        Self {
            mode,
            pending,
            window: Vec::new(),
        }
    }

    // Only the per-exec sudo prompt may release a password. A cached or NOPASSWD
    // command can print arbitrary text, including a generic password prompt.
    pub(crate) fn receive<'a>(&mut self, chunk: &'a [u8]) -> (Cow<'a, [u8]>, Option<Vec<u8>>) {
        let ExecPty::Sudo(marker) = &self.mode else {
            if self.pending.is_none() {
                return (Cow::Borrowed(chunk), None);
            }
            super::append_pty_prompt_window(&mut self.window, chunk);
            let input = if super::pty_password_prompt_detected(&self.window) {
                // A terminal needs VEOF after the password for su -c.
                self.pending.take().map(|mut input| {
                    input.push(0x04);
                    input
                })
            } else {
                None
            };
            return (Cow::Borrowed(chunk), input);
        };
        let marker = marker.as_bytes();
        if self.window.is_empty() && !chunk.contains(&marker[0]) {
            return (Cow::Borrowed(chunk), None);
        }
        let mut bytes = std::mem::take(&mut self.window);
        bytes.extend_from_slice(chunk);
        if bytes.ends_with(marker) {
            bytes.truncate(bytes.len() - marker.len());
            // A second prompt gets only VEOF, never another password attempt.
            let input = self.pending.take().unwrap_or_else(|| vec![0x04]);
            return (Cow::Owned(bytes), Some(input));
        }
        // Keep a split prompt out of both the output and incremental background reads.
        let prefix = (1..marker.len().min(bytes.len() + 1))
            .rev()
            .find(|&n| bytes.ends_with(&marker[..n]))
            .unwrap_or(0);
        self.window = bytes.split_off(bytes.len() - prefix);
        (Cow::Owned(bytes), None)
    }

    pub(crate) fn remaining_output(&self) -> &[u8] {
        if matches!(self.mode, ExecPty::Sudo(_)) {
            &self.window
        } else {
            &[]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sudo_releases_input_once_only_for_its_own_fragmented_prompt() {
        let marker = "__FILETERM_SUDO_test__";
        let mut gate = PtyInput::new(ExecPty::Sudo(marker.into()), Some(b"dummy\n"));
        for text in ["Password: ", "密码：", "__FILETERM_SUDO_other__\n"] {
            let (output, secret) = gate.receive(text.as_bytes());
            assert!(secret.is_none());
            assert_eq!(&*output, text.as_bytes());
        }
        let (first, secret) = gate.receive(b"banner\n__FILETERM_SU");
        assert_eq!(&*first, b"banner\n");
        assert!(secret.is_none());
        let (last, secret) = gate.receive(b"DO_test__");
        assert!(last.is_empty());
        assert_eq!(secret.unwrap(), b"dummy\n");
        let (retry, input) = gate.receive(marker.as_bytes());
        assert!(retry.is_empty());
        assert_eq!(input.unwrap(), [0x04]);
    }
}
