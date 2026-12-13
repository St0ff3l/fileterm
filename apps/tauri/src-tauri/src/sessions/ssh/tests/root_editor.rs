struct RootEditorPtyFixture {
    path: String,
    limit: usize,
}

impl server::Handler for RootEditorPtyFixture {
    type Error = russh::Error;

    async fn auth_password(
        &mut self,
        _user: &str,
        _password: &str,
    ) -> Result<server::Auth, Self::Error> {
        Ok(server::Auth::Accept)
    }

    async fn channel_open_session(
        &mut self,
        _channel: russh::Channel<server::Msg>,
        reply: server::ChannelOpenHandle,
        _session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        reply.accept().await;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    async fn pty_request(
        &mut self,
        channel: russh::ChannelId,
        _term: &str,
        _col_width: u32,
        _row_height: u32,
        _pix_width: u32,
        _pix_height: u32,
        _modes: &[(russh::Pty, u32)],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        session.channel_success(channel)
    }

    async fn exec_request(
        &mut self,
        channel: russh::ChannelId,
        payload: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        let script = root_read_shell_command(&self.path, self.limit);
        let (expected, _) = root_file_command(
            RootFileAccessMethod::Su,
            &None,
            &None,
            &su_exec_command(&script),
        );
        assert_eq!(payload, expected.as_bytes());
        session.channel_success(channel)?;
        session.data(channel, b"Pass".to_vec())?;
        session.data(channel, b"word: ".to_vec())
    }

    async fn data(
        &mut self,
        channel: russh::ChannelId,
        input: &[u8],
        session: &mut server::Session,
    ) -> Result<(), Self::Error> {
        assert_eq!(input, b"fixture-password\n");

        // Emulate su's authenticated exec by running the generated command on
        // our fixture file, then send the output through the SSH data channel.
        let script = su_exec_command(&root_read_shell_command(&self.path, self.limit));
        let output = tokio::process::Command::new("sh")
            .arg("-c")
            .arg(script)
            .output()
            .await
            .unwrap();
        let stdout = String::from_utf8(output.stdout)
            .unwrap()
            .replace('\n', "\r\n");
        if output.status.code() == Some(super::ROOT_READ_LIMIT_EXIT as i32) {
            assert_eq!(stdout.trim(), SU_EXEC_OUTPUT_MARKER);
        }
        for chunk in stdout.as_bytes().chunks(997) {
            session.data(channel, chunk.to_vec())?;
        }
        session.exit_status_request(channel, output.status.code().unwrap() as u32)?;
        session.eof(channel)?;
        session.close(channel)
    }
}

#[tokio::test]
async fn root_editor_reads_small_and_large_files_over_ssh_pty_and_rejects_oversize() {
    let directory =
        std::env::temp_dir().join(format!("fileterm-root-editor-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    let path = directory.join("file 'fixture'.txt");
    let path = path.to_str().unwrap();
    let limit = 300 * 1024;
    let (remote, local) = tokio::io::duplex(64 * 1024);
    let config = Arc::new(server::Config {
        keys: vec![
            PrivateKey::random(&mut rand::rng(), russh::keys::ssh_key::Algorithm::Ed25519).unwrap(),
        ],
        ..Default::default()
    });
    let fixture = RootEditorPtyFixture {
        path: path.to_string(),
        limit,
    };
    let server = tokio::spawn(async move {
        let _ = server::run_stream(config, remote, fixture)
            .await
            .unwrap()
            .await;
    });
    let mut handle = client::connect_stream(
        Arc::new(client::Config::default()),
        local,
        AcceptTestServerKey,
    )
    .await
    .unwrap();
    assert!(handle
        .authenticate_password("fixture", "ssh-login")
        .await
        .unwrap()
        .success());
    for size in [1024, limit, limit + 1] {
        let contents = "x".repeat(size);
        std::fs::write(path, &contents).unwrap();
        let result = super::exec_read_file_via_shell(
            &handle,
            path,
            "UTF-8",
            limit,
            RootFileAccessMethod::Su,
            &None,
            &Some("fixture-password".into()),
            Duration::from_secs(5),
        )
        .await;
        if size > limit {
            assert!(result.unwrap_err().contains("text read limit"));
        } else {
            assert_eq!(result.unwrap(), contents);
        }
    }
    server.abort();
    std::fs::remove_dir_all(directory).unwrap();
}
