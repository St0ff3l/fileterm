use super::{input::paste_bytes, nonzero, parser};

const STREAM: &[u8] = "\x1b[31m界e\u{301}\x1b[0m\r\n$ \x1b[?1h\x1b[?2004h".as_bytes();

#[test]
fn replay_split_utf8_ansi_and_alternate_screen() {
    for split in 0..=STREAM.len() {
        let mut term = parser(32);
        term.resize(nonzero(5), nonzero(18));
        term.process(&STREAM[..split]);
        term.process(&STREAM[split..]);
        let screen = term.screen();
        assert_eq!(screen.cursor_position(), (1, 2));
        assert!(screen.cell(0, 0).unwrap().is_wide());
        assert_eq!(screen.cell(0, 2).unwrap().contents(), "e\u{301}");
        assert!(screen.application_cursor());
        assert_eq!(
            paste_bytes("demo", screen.bracketed_paste()),
            "\x1b[200~demo\x1b[201~"
        );
        term.process(b"\x1b[?1049h\x1b[Halt");
        assert!(term.screen().alternate_screen());
        assert_eq!(term.screen().cursor_line(), "alt");
        term.process(b"\x1b[?1049l");
        term.resize(nonzero(8), nonzero(24));
        assert_eq!(term.screen().cell(0, 0).unwrap().contents(), "界");
        assert_eq!(term.screen().cursor_line(), "$ ");
    }
}

#[test]
#[ignore = "manual same-build throughput comparison"]
fn replay_throughput() {
    let chunk = "\x1b[32muser@host\x1b[0m 界 e\u{301} 0123456789\r\n".repeat(100);
    let mut term = parser(6000);
    term.resize(nonzero(36), nonzero(120));
    let start = std::time::Instant::now();
    for _ in 0..300 {
        term.process(chunk.as_bytes());
    }
    eprintln!("{} bytes, {:?}", chunk.len() * 300, start.elapsed());
    assert_eq!(term.screen().scrollback_len(), 6000);
}
