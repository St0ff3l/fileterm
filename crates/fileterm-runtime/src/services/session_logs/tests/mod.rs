use super::{local_filename_timestamp, sanitize_filename, short_tab_id, timestamp_rfc3339};

#[test]
fn sanitizes_cross_platform_filename_characters() {
    assert_eq!(sanitize_filename("设备:/测试?"), "设备__测试_");
    assert_eq!(sanitize_filename("..."), "session");
    assert!(sanitize_filename(&"x".repeat(100)).len() <= 80);
}

#[test]
fn keeps_a_short_tab_suffix() {
    assert_eq!(short_tab_id("tab-1234567890abcdef"), "1234567890ab");
    assert_eq!(short_tab_id("local"), "local");
}

#[test]
fn formats_local_timestamp_with_an_explicit_offset() {
    let timestamp = timestamp_rfc3339();
    assert!(chrono::DateTime::parse_from_rfc3339(&timestamp).is_ok());
    assert!(timestamp.contains('T'));
    assert!(local_filename_timestamp().contains('-'));
}

#[test]
fn serial_logs_respect_input_consent_for_both_wire_and_decoded_records() {
    use super::*;
    for raw in [false, true] {
        let (sender, mut records) = mpsc::channel(8);
        let mut sink = SerialLogSink {
            handle: SessionLogHandle {
                sender,
                options: SessionLogOptions {
                    serial: true,
                    include_input: false,
                    timestamps: false,
                    raw,
                },
                path: PathBuf::new(),
                dropped_chunks: Arc::new(AtomicU64::new(0)),
            },
        };
        sink.append_wire(SerialLogDirection::Tx, b"secret");
        sink.append(SerialLogDirection::Tx, b"secret", None, "utf-8");
        assert!(records.try_recv().is_err());
        sink.append(SerialLogDirection::Rx, &[0xe4], Some(""), "utf-8");
        if !raw {
            assert!(records.try_recv().is_err());
        } else {
            assert!(
                matches!(records.try_recv(), Ok(SessionLogMessage::Chunk(line)) if line == "RX: E4\r\n")
            );
        }
        sink.handle.options.include_input = true;
        sink.append_wire(SerialLogDirection::Tx, &[0xc1]);
        sink.append(SerialLogDirection::Tx, b"A", None, "utf-8");
        if raw {
            assert!(
                matches!(records.try_recv(), Ok(SessionLogMessage::Chunk(line)) if line == "WIRE TX: C1\r\n")
            );
        }
        let expected = if raw { "TX: 41\r\n" } else { "TX: A\r\n" };
        assert!(
            matches!(records.try_recv(), Ok(SessionLogMessage::Chunk(line)) if line == expected)
        );
        assert!(records.try_recv().is_err());
    }
}
