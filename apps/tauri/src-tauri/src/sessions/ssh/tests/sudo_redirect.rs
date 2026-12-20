#[cfg(unix)]
#[tokio::test]
async fn redirected_sudo_separates_authentication_from_script_on_both_exec_paths() {
    use crate::services::action_review::wrap_sudo_command;
    use crate::sessions::system_metrics::{
        exec_command_with_stdin_status_timeout_detailed_cancellable, open_background_exec_channel,
    };
    let fixture = start_openssh_fixture();
    wait_for_openssh(fixture.port).await;
    let handle =
        authenticate_openssh_fixture(&fixture, &serde_json::json!({"proxy":{"type":"none"}})).await;
    let limit = Duration::from_secs(5);
    let input = "test-only\n";
    for (background, retry) in [(false, false), (true, false), (false, true), (true, true)] {
        let (wrapped, mode) =
            wrap_sudo_command("sudo cat <<'PY'\nfrom pathlib import Path\nPY").unwrap();
        // A shell function models sudo's two input sources without running any privileged program.
        let cmd = format!(
            r#"sudo() {{
            [ "$1" = -p ] || exit 10
            stty -echo </dev/tty || exit 11
            printf '%s' "$2" >/dev/tty
            IFS= read -r auth </dev/tty || exit 12
            [ "$auth" = test-only ] || exit 13
            if [ "{retry}" = true ]; then
                printf 'Sorry, try again.\n%s' "$2" >/dev/tty
                if IFS= read -r auth </dev/tty; then exit 14; fi
                exit 1
            fi
            cat
        }}
        {wrapped}"#
        );
        let (exit, output) = if background {
            let channel =
                open_background_exec_channel(&handle, &cmd, Some(input), mode, limit, None)
                    .await
                    .unwrap();
            let registry = crate::services::mcp::BackgroundRemoteCommandRegistry::default();
            let start = registry
                .register(
                    "tab".into(),
                    1,
                    limit,
                    channel.reader,
                    channel.writer,
                    channel.pending_pty_stdin,
                    tokio_util::sync::CancellationToken::new(),
                )
                .await
                .unwrap();
            timeout(limit + Duration::from_secs(2), async {
                let mut output = String::new();
                let mut offset = 0;
                loop {
                    let page = registry
                        .read("tab", &start.command_id, offset, 4096, limit)
                        .await
                        .unwrap();
                    output.push_str(&page.output);
                    offset = page.next_offset;
                    if !page.running {
                        break (page.exit_code, output);
                    }
                }
            })
            .await
            .unwrap()
        } else {
            let result = exec_command_with_stdin_status_timeout_detailed_cancellable(
                &handle, &cmd, input, mode, limit, None,
            )
            .await
            .unwrap();
            (result.exit_code, result.output)
        };
        assert_eq!(
            exit,
            Some(u32::from(retry)),
            "background={background} output={output:?}"
        );
        assert_eq!(
            output.trim(),
            if retry {
                "Sorry, try again."
            } else {
                "from pathlib import Path"
            }
        );
    }
}
