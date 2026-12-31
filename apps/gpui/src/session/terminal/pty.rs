use super::{nonzero, parser};
use crate::visual::fixture;
use fileterm_lib::{
    commands,
    runtime::{StreamChannel, TerminalOutputDelivery},
    sessions::local_terminal::LocalTerminalLaunchOptions,
};
use tokio::{
    sync::mpsc,
    time::{Duration, sleep, timeout},
};

#[test]
#[ignore = "starts an isolated local console session"]
fn local_pty_roundtrip() {
    #[cfg(windows)]
    {
        roundtrip("cmd.exe", &["/D", "/Q"]);
        roundtrip("powershell.exe", &["-NoLogo", "-NoProfile"]);
    }
    #[cfg(target_os = "linux")]
    // FileTerm prepends -l for bash, but Bash requires long options before -l.
    roundtrip(
        "/usr/bin/env",
        &["/bin/bash", "--noprofile", "--norc", "-i"],
    );
}

#[cfg(target_os = "linux")]
#[test]
#[ignore = "requires tmux and Vim on Linux"]
fn local_pty_returns_from_tmux_and_vim() {
    // Use the fixture's private working directory for the tmux socket.
    run_pty(
        "/usr/bin/env",
        &[
            "TERM=xterm-256color",
            "/bin/bash",
            "--noprofile",
            "--norc",
            "-i",
        ],
        "tmux -S ./test.sock -f /dev/null new-session vim -Nu NONE -i NONE -n -c 'call setline(1, \"FILETERM_TUI_42\")' -c redraw -c 'sleep 500m' -c 'q!' && echo FILETERM_PTY_42\r",
        true,
    );
}

fn roundtrip(shell: &str, args: &[&str]) {
    run_pty(shell, args, "echo FILETERM_PTY_42\r", false);
}

fn run_pty(shell: &str, args: &[&str], command: &str, expect_tui: bool) {
    let (store, root) = fixture();
    let app = store.app.clone();
    store.runtime.block_on(async {
        let (tx, mut rx) = mpsc::unbounded_channel::<TerminalOutputDelivery>();
        let stream = StreamChannel::from_new_callback(move |item| {
            tx.send(item).map_err(|_| "closed".to_string())
        });
        let channel = commands::app_subscribe_terminal_data(app.clone(), "main".into(), stream);
        let options = LocalTerminalLaunchOptions {
            cwd: Some(root.to_string_lossy().into_owned()),
            shell: Some(shell.into()),
            args: Some(args.iter().map(|s| s.to_string()).collect()),
            ..Default::default()
        };
        let snapshot = commands::app_open_local_terminal(app.clone(), Some(options))
            .await
            .unwrap();
        let id = snapshot["activeTabId"].as_str().unwrap().to_string();
        let result = timeout(Duration::from_secs(15), async {
            let write = loop {
                let snapshot = commands::app_get_snapshot(app.clone()).await.unwrap();
                let session = &snapshot["sessions"][&id];
                let tab = &snapshot["tabs"][0];
                if let Some(input) = super::Write::new(tab, session, command.into(), false) {
                    break input;
                }
                sleep(Duration::from_millis(25)).await;
            };
            commands::app_resize_terminal(app.clone(), id.clone(), 100, 32, 800, 512)
                .await
                .unwrap();
            write.send(app.clone()).await.unwrap();
            let mut terminal = parser(100);
            terminal.resize(nonzero(32), nonzero(100));
            let mut saw_tui = false;
            while let Some(packet) = rx.recv().await {
                commands::app_ack_terminal_data(
                    app.clone(),
                    "main".into(),
                    channel,
                    packet.delivery_id,
                );
                if packet.tab_id != id {
                    continue;
                }
                terminal.process(packet.chunk.as_bytes());
                if terminal.screen().alternate_screen() {
                    saw_tui |= terminal.screen().contents().contains("FILETERM_TUI_42");
                    continue;
                }
                if terminal
                    .screen()
                    .contents()
                    .lines()
                    .any(|s| s.trim() == "FILETERM_PTY_42")
                {
                    let current = commands::app_get_snapshot(app.clone()).await.unwrap();
                    let exit = super::Write::new(
                        &current["tabs"][0],
                        &current["sessions"][&id],
                        "exit\r".into(),
                        false,
                    )
                    .unwrap();
                    exit.send(app.clone()).await.unwrap();
                    // Observe the worker's final state before explicitly closing the tab.
                    loop {
                        let next = commands::app_get_snapshot(app.clone()).await.unwrap();
                        if next["sessions"][&id]["connected"] == false {
                            return !expect_tui || saw_tui;
                        }
                        sleep(Duration::from_millis(25)).await;
                    }
                }
            }
            false
        })
        .await;
        let closed = commands::app_close_tab(app.clone(), id.clone())
            .await
            .unwrap();
        assert!(closed["sessions"][&id].is_null());
        commands::shutdown_session_workers(&app).await;
        assert!(result.unwrap_or_else(|_| panic!("No local PTY response from {shell}")));
    });
    drop(store);
    std::fs::remove_dir_all(root).unwrap();
}
