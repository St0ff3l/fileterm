# FileTerm Privacy Policy

Last updated December 23, 2026

This policy covers the FileTerm desktop application, including version 2.2.31. Features vary by version and platform.

FileTerm stores your workspace on your device. You can use it without a FileTerm account. The desktop app does not send usage analytics, advertising identifiers, automatic crash reports, or session recordings to the FileTerm maintainers. It checks GitHub for updates by default. Other data leaves your device when you use features such as remote connections, AI assistance, or online backups.

## What FileTerm keeps on your device

- **Connections and settings.** To reopen sessions and remember preferences, FileTerm saves information such as hostnames, IP addresses, ports, usernames, file and private-key paths, proxy settings, and trusted host keys. It can also save passwords, imported SSH keys, key passphrases, AI provider settings and API keys, and backup credentials.
- **AI conversations.** To let you resume a conversation, FileTerm stores chat history locally. Messages and tool results can contain commands, terminal output, file contents, and personal information.
- **Activity and diagnostics.** FileTerm keeps local application logs to help diagnose errors. These may include timestamps, paths, and connection details. File transfers can leave local files and progress records. If you enable session logging, the resulting files may contain sensitive terminal output.

FileTerm encrypts saved credential fields such as connection passwords, SSH key passphrases, AI API keys, and WebDAV or S3 credentials with AES-256-GCM. It derives the key locally from a random installation secret and a device identifier. Someone who can run software as your user may still be able to access these secrets.

This encryption covers specific fields. Connection metadata, chat history, and logs can be readable on disk. FileTerm stores imported SSH private keys in their original key format, so a key imported without a passphrase may be readable by anyone with access to the file. Exported configuration files can contain readable credentials. Protect these files and your device backups accordingly.

## When FileTerm sends data

Network services can see connection details such as your IP address, request time, and request headers. Each operator controls how it processes and retains the data it receives.

- **Remote sessions and transfers.** FileTerm communicates with the hosts, proxies, and other endpoints you configure. Depending on the protocol, they receive authentication information, commands, file names and contents, or forwarded traffic. SSH public-key authentication signs data locally. Plain FTP and Telnet can expose credentials and session content in transit. Use encrypted protocols where available.
- **AI assistance.** When you use AI features, FileTerm sends requests to the provider endpoint you select, which may be local or operated by a third party such as OpenAI or Anthropic. Requests can include an API key for authentication, prompts, prior messages, workspace context, terminal output, and tool results such as file contents. Context can include information you did not type into the chat. Review the endpoint and its data-use policy before using AI with sensitive sessions. You can leave AI unconfigured or remove the provider.
- **WebDAV and S3-compatible backups.** Testing a connection contacts the configured server or storage provider with authentication and request information. When you upload a backup, FileTerm encrypts the configuration bundle locally with a backup password. Version 2.2.31 backs up connection profiles, which can include credentials. Versions that support key-library backup can also include private keys and passphrases. The provider can see the remote path or object name, size, and timing. Use a trusted HTTPS endpoint. You can keep configurations local by skipping online backup.
- **Updates.** By default FileTerm contacts only GitHub and its download infrastructure for updates. In Settings, you can switch checks to manual, enable automatic route selection, or select an HTTPS proxy. Automatic selection tests GitHub, the built-in proxy (gh-proxy.com) if retained, and all saved custom routes. Removed proxies are excluded from future checks and downloads. A fixed proxy is used alongside GitHub for checks and alone for downloads. Checks, route tests and downloads can reveal your IP address, requested paths, version and platform to the services used. Custom prefixes are stored in local preferences. Do not include credentials in them.
- **External tools.** If you connect an external client through the Model Context Protocol (MCP) or the command line, it can receive information returned by the operations it runs, including session details, command output, and file contents. Only grant access to clients you trust. Those clients may forward results to their own services.

## Retention and deletion

Saved profiles, keys, settings, and conversations generally remain on your device until you edit or delete them or remove the application data. Diagnostic logs rotate by size. Session logs, downloads, and exports can remain in their chosen folders after you close or uninstall FileTerm.

1. Use FileTerm's connection, key, provider, and conversation controls to remove saved items. Delete imported keys separately from profiles that reference them. Stop session logging to prevent new recordings.
2. To remove the local workspace, quit FileTerm and delete its application data directory. On installed Windows builds this is normally `%APPDATA%\com.fileterm.desktop`. Windows portable builds use `config` beside the executable. On macOS and Linux, look for `com.fileterm.desktop` under `~/Library/Application Support` or `$XDG_DATA_HOME` (normally `~/.local/share`), respectively. **Removing this directory can permanently erase keys and saved credentials.**
3. Remove any separate logs, exports, downloads, older installations' data, and remote backup objects you no longer need. Check for retained versions or snapshots at your storage provider. Deleting local history does not erase copies held by remote hosts, AI providers, or external clients. Use their deletion controls or contact their operators. Revoke credentials at the issuing service if needed.

## Questions

For general privacy questions, open an issue in the [FileTerm repository](https://github.com/St0ff3l/fileterm/issues). Issues are public. Do not post credentials, private keys, connection details, unredacted logs, or chat transcripts.
