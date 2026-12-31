//! Connection test feedback follows i18n.ts and app-error-utils.ts in the renderer.
use crate::tr;
use regex::Regex;
use std::sync::LazyLock;

macro_rules! pattern {
    ($expression:literal) => {{
        static RE: LazyLock<Regex> =
            LazyLock::new(|| Regex::new(concat!("(?i)", $expression)).unwrap());
        &*RE
    }};
}

pub(super) fn test_failure(raw: &str, zh: bool, svn: bool) -> String {
    if svn && pattern!(r"E170001:.*Password incorrect").is_match(raw) {
        return tr(
            zh,
            "请核对 SVN 用户名和密码（E170001）。",
            "SVN authentication failed (E170001). Check the username and re-enter the password.",
        )
        .to_owned();
    }
    let detail = localize(raw.trim(), zh);
    format!(
        "{}{detail}",
        tr(zh, "测试连接失败：", "Test connection failed: ")
    )
}

fn diagnostic(hint: &str, detail: &str, zh: bool) -> String {
    format!("{hint}{}{detail}", tr(zh, " 详细错误：", " Details: "))
}

pub(crate) fn localize(raw: &str, zh: bool) -> String {
    let value =
        pattern!(r"^(?:command|storage|serialization|window|clipboard) error:\s*").replace(raw, "");
    if let Some(reason) = protocol_error(&value, zh) {
        return reason;
    }
    let dh =
        pattern!(r"DH prime size \((\d+) bits\) not within requested range \((\d+)-(\d+) bits\)");
    let closed = pattern!(r"SSH connect failed:\s*Disconnected$");
    let mut text = dh.replace(&value, |c: &regex::Captures<'_>| {
        tr(zh, "服务器提供的 DH 素数为 {bits} 位，超出本连接请求的 {min}–{max} 位范围。请调整服务器 DH 参数，或对可信的旧服务器启用“兼容旧服务器算法”。", "The server offered a {bits}-bit DH prime, outside this connection’s requested {min}–{max}-bit range. Update the server DH parameters, or enable “Legacy server algorithms” for a trusted old server.").replace("{bits}",&c[1]).replace("{min}",&c[2]).replace("{max}",&c[3])
    }).into_owned();
    if closed.is_match(raw) {
        return closed.replace(&text, tr(zh, "SSH 服务器在握手阶段主动断开连接，请等待几秒后再试；若仍失败请检查服务器连接限制。", "The SSH server closed the connection during the handshake. Wait a few seconds and retry; if it persists, check the server connection limits.")).into_owned();
    }
    let auth = pattern!(r"SSH Authentication failed at (.+?)(?: \(configured method: ([^)]+)\))?$");
    text = auth
        .replace(&text, |c: &regex::Captures<'_>| {
            tr(
                zh,
                "SSH 身份验证被服务器拒绝（{endpoint}，认证方式：{method}）",
                "SSH authentication was rejected by the server ({endpoint}, method: {method})",
            )
            .replace("{endpoint}", &c[1])
            .replace("{method}", c.get(2).map_or("unknown", |m| m.as_str()))
        })
        .into_owned();
    for (rule, message) in [
        (
            pattern!(r"SSH connect failed:\s*"),
            tr(zh, "SSH 连接失败：", "SSH connection failed: "),
        ),
        (
            pattern!(r"FTP (?:connect|control handshake) failed:\s*"),
            tr(zh, "FTP 连接失败：", "FTP connection failed: "),
        ),
        (
            pattern!(
                r"FTPS (?:control stream setup|TLS handshake|implicit connect/handshake) failed:\s*"
            ),
            tr(zh, "FTP 连接失败：", "FTP connection failed: "),
        ),
        (
            pattern!(r"FTP login failed:\s*"),
            tr(zh, "FTP 登录失败：", "FTP login failed: "),
        ),
        (
            pattern!(r"Telnet connect failed:\s*"),
            tr(zh, "Telnet 连接失败：", "Telnet connection failed: "),
        ),
        (
            pattern!(r"^SSH Authentication failed(?: \(via jump host\))?$"),
            tr(zh, "SSH 认证失败", "SSH authentication failed"),
        ),
        (
            pattern!(r"SSH credentials request canceled"),
            tr(
                zh,
                "已取消输入 SSH 登录凭据",
                "SSH credentials request was canceled",
            ),
        ),
        (
            pattern!(r"SSH interaction channel closed"),
            tr(
                zh,
                "SSH 交互通道已关闭，请恢复 FileTerm 主窗口后重试",
                "SSH interaction channel closed. Restore the FileTerm main window and try again.",
            ),
        ),
        (
            pattern!(r"SSH connection canceled"),
            tr(zh, "SSH 连接操作已取消", "SSH connection was canceled"),
        ),
        (
            pattern!(r"SSH credentials request timed out"),
            tr(
                zh,
                "等待输入 SSH 登录凭据超时",
                "SSH credentials request timed out",
            ),
        ),
        (
            pattern!(r"^Connection test cooldown active; please wait before retrying$"),
            tr(
                zh,
                "测试连接过于频繁，请等待几秒后再试。",
                "Connection tests are cooling down. Wait a few seconds before retrying.",
            ),
        ),
        (
            pattern!(r"\bDisconnected\b"),
            tr(zh, "连接已断开", "Connection closed"),
        ),
    ] {
        if let std::borrow::Cow::Owned(replaced) = rule.replace_all(&text, message) {
            text = replaced;
        }
    }
    if !dh.is_match(raw)
        && let Some(hint) = hint(raw, zh)
    {
        return diagnostic(hint, &text, zh);
    }
    text
}

// Keep more specific causes (e.g. proxy authentication) before transport fallbacks.
fn hint(raw: &str, zh: bool) -> Option<&'static str> {
    if pattern!(
        r"socks5 proxy authentication failed|proxy authentication (?:failed|required)|\b407\b"
    )
    .is_match(raw)
    {
        return Some(tr(
            zh,
            "代理拒绝了身份验证。请检查代理用户名、密码和代理支持的认证方式。",
            "The proxy rejected authentication. Check its username, password, and supported authentication methods.",
        ));
    }
    if pattern!(r"ssh authentication failed at|ftp login failed|\b530\b.*(?:login|user|password)|login incorrect|authentication rejected").is_match(raw) {return Some(tr(zh, "服务器拒绝了身份验证。请检查用户名、密码/密钥/口令，以及服务器允许的认证方式。", "The server rejected authentication. Check the username, password/key/passphrase, and authentication methods allowed by the server."));}
    if pattern!(r"no common (?:kex|key|cipher|compression|mac) algorithm").is_match(raw) {
        return Some(tr(
            zh,
            "SSH 客户端与服务器没有共同支持的算法。请检查服务端 SSH 算法配置；旧服务器可在确认信任后启用兼容旧算法。",
            "The SSH client and server have no common algorithms. Check the server SSH algorithm configuration; for a trusted old server, enable legacy algorithms.",
        ));
    }
    if pattern!(r"^(?:command error:\s*)?rdp (?:tls failed:|server did not provide a certificate|certificate fingerprint must be)").is_match(raw) {return Some(tr(zh, "RDP 的 TLS 握手未完成。请检查目标证书、主机名及系统信任设置。", "The RDP TLS handshake did not complete. Check the server certificate, host name, and system trust settings."));}
    if pattern!(r"certificate|unknown ca|certificate verify|bad certificate|证书").is_match(raw) {
        return Some(tr(
            zh,
            "TLS/证书协商失败。请核对 FTP/FTPS 安全模式（无、显式或隐式）、证书有效期/主机名/信任链及服务端 TLS 配置。",
            "TLS or certificate negotiation failed. Check the FTP/FTPS mode (plain, explicit, or implicit), certificate validity/host name/trust chain, and server TLS settings.",
        ));
    }
    if pattern!(r"(?:connection refused|actively refused|refused to connect|econnrefused|wsaeconnrefused|os error 10061|积极拒绝|拒绝连接)").is_match(raw) {return Some(tr(zh, "目标服务器或代理拒绝了 TCP 连接。请核对主机/IP 和端口、确认对应服务正在监听；若使用代理，也请检查代理到目标的转发规则。", "The target server or proxy refused the TCP connection. Check the host/IP, port, and whether the service is listening; if using a proxy, check its route to the target."));}
    if pattern!(r"timed out|timeout|etimedout|os error (?:10060|110)\b|超时").is_match(raw) {
        return Some(tr(
            zh,
            "连接等待响应超时。请检查目标地址和端口、网络/VPN/路由、防火墙，以及服务器是否繁忙。",
            "The connection timed out waiting for a response. Check the target address and port, network/VPN/routes, firewall, and server load.",
        ));
    }
    if pattern!(r"failed to lookup|name or service not known|no such host|nodename nor servname|temporary failure in name resolution|eai_noname|os error (?:11001|11002|11004)|无法解析主机|找不到主机|名称解析失败").is_match(raw) {return Some(tr(zh, "无法解析目标或代理的主机名。请检查拼写和本机 DNS 配置，或尝试使用 IP 地址。", "The target or proxy host name could not be resolved. Check its spelling and local DNS, or try the IP address."));}
    if pattern!(r"network is unreachable|no route to host|host is unreachable|wsae(?:net|host)unreach|os error (?:10051|10065|65|101|113)|网络不可达|无法到达目标网络").is_match(raw) {return Some(tr(zh, "本机或代理无法到达目标网络。请检查网络连接、VPN、路由和防火墙规则。", "This computer or proxy cannot reach the target network. Check the network, VPN, routes, and firewall rules."));}
    if pattern!(r"connection reset|reset by peer|connection aborted|broken pipe|unexpected eof|connection closed|disconnected|远程主机强迫关闭|连接被重置|对端关闭").is_match(raw) {return Some(tr(zh, "服务器或代理在连接过程中关闭/重置了连接。请确认目标端口运行的是所选协议，并查看服务器或代理日志。", "The server or proxy closed/reset the connection. Confirm the target port serves the selected protocol and check server or proxy logs."));}
    if pattern!(r"\b(?:tls|ssl)\b|secure error").is_match(raw) {
        return Some(tr(
            zh,
            "TLS/证书协商失败。请核对 FTP/FTPS 安全模式（无、显式或隐式）、证书有效期/主机名/信任链及服务端 TLS 配置。",
            "TLS or certificate negotiation failed. Check the FTP/FTPS mode (plain, explicit, or implicit), certificate validity/host name/trust chain, and server TLS settings.",
        ));
    }
    if pattern!(r"key exchange init failed|key exchange failed").is_match(raw) {
        return Some(tr(
            zh,
            "TCP 已连接，但 SSH 握手未完成。请确认目标端口提供的是 SSH 服务，并检查服务端日志及算法兼容性。",
            "TCP connected, but the SSH handshake did not complete. Confirm the target port runs SSH and check the server logs and algorithm compatibility.",
        ));
    }
    if pattern!(r"ftp .*control handshake failed|ftp .*invalid response|ftp .*malformed response")
        .is_match(raw)
    {
        return Some(tr(
            zh,
            "FTP 服务器返回了无法解析的响应。请核对端口和安全模式是否匹配（FTP、显式 FTPS 或隐式 FTPS）。",
            "The FTP server returned an unreadable response. Check that the port and security mode match (FTP, explicit FTPS, or implicit FTPS).",
        ));
    }
    if pattern!(r"connect(?:ion)? failed|connect timed out|failed to connect|(?:ssh|ftp|ftps).*(?:handshake|control stream setup).*failed|握手失败|连接失败").is_match(raw) {return Some(tr(zh, "请核对所选协议、主机/IP、端口、服务端状态和代理设置。", "Check the selected protocol, host/IP, port, server status, and proxy settings."));}
    None
}

fn protocol_error(value: &str, zh: bool) -> Option<String> {
    if pattern!(r"^svn\.exe not found\.").is_match(value) {
        return Some(tr(zh, "未找到 svn.exe。请在 TortoiseSVN 安装程序中勾选命令行工具，或将 svn.exe 所在目录加入 PATH。", "Install the TortoiseSVN command line tools or add the folder containing svn.exe to PATH.").into());
    }
    if pattern!(r"^svn not found\.").is_match(value) {
        return Some(
            tr(
                zh,
                "未找到 svn 命令。请安装 Subversion 命令行客户端并加入 PATH。",
                "Install the Subversion command-line client and add svn to PATH.",
            )
            .into(),
        );
    }
    if !value
        .get(..4)
        .is_some_and(|s| s.eq_ignore_ascii_case("RDP "))
    {
        return None;
    }
    if let Some(c) = pattern!(
        r"^RDP server certificate SHA-256: ([0-9a-f]{64})\. Verify it before adding a pin\.$"
    )
    .captures(value)
    {
        return Some(tr(zh, "已读取 RDP 服务器的 SHA-256 指纹：{fingerprint}。本次测试未验证账号密码。请在服务器端核对指纹，确认一致后再继续。", "Read the RDP server’s SHA-256 fingerprint: {fingerprint}. This test did not verify your credentials. Check the fingerprint on the server before continuing.").replace("{fingerprint}",&c[1]));
    }
    if let Some(c) =
        pattern!(r"^RDP certificate changed\. Presented SHA-256: ([0-9a-f]{64})$").captures(value)
    {
        return Some(tr(zh, "RDP 服务器证书与已配置的指纹不一致，连接已停止。服务器当前的 SHA-256 指纹：{fingerprint}。请核实证书是否更换后再更新配置。", "The RDP server certificate did not match the configured fingerprint, so the connection stopped. Presented SHA-256 fingerprint: {fingerprint}. Verify the certificate change before updating the connection.").replace("{fingerprint}",&c[1]));
    }
    if let Some(c) = pattern!(r"^RDP NLA failed: (.+)$").captures(value) {
        let template = if pattern!(
            r"^(?:access denied|Windows status 0x(?:C000015B|D000015B|80070005))$"
        )
        .is_match(&c[1])
        {
            tr(
                zh,
                "Windows 拒绝了远程登录。请检查该账户的远程桌面登录权限。诊断：{detail}",
                "Windows denied remote logon. Check the account’s Remote Desktop logon rights. Diagnostic: {detail}",
            )
        } else {
            tr(
                zh,
                "RDP 网络级别身份验证（NLA）失败。请核对 Windows 登录账户、账户密码和域。诊断：{detail}",
                "RDP Network Level Authentication (NLA) failed. Check the Windows account, password, and domain. Diagnostic: {detail}",
            )
        };
        return Some(template.replace("{detail}", &c[1]));
    }
    for (rule, message) in [
        (
            pattern!(r"^RDP certificate was not trusted$"),
            tr(
                zh,
                "未信任 RDP 服务器证书，连接已取消。",
                "The RDP server certificate was declined. The connection was canceled.",
            ),
        ),
        (
            pattern!(r"^RDP certificate confirmation timed out$"),
            tr(
                zh,
                "等待确认 RDP 服务器证书超时。",
                "Timed out waiting for RDP server certificate confirmation.",
            ),
        ),
        (
            pattern!(r"RDP standard security conflicts"),
            tr(
                zh,
                "已固定 TLS 证书的连接无法使用传统 RDP。请为旧服务器单独新建连接。",
                "A pinned TLS certificate prevents Standard RDP. Create a separate connection for the legacy server.",
            ),
        ),
        (
            pattern!(r"RDP standard security requires"),
            tr(
                zh,
                "此服务器的传统 RDP 配置不受支持。需要双向 128 位加密和 RDP 专有证书。",
                "This server requires an unsupported Standard RDP configuration. Bidirectional 128-bit encryption and a proprietary RDP certificate are required.",
            ),
        ),
    ] {
        if rule.is_match(value) {
            return Some(message.into());
        }
    }
    if pattern!(r"RDP negotiation failed:").is_match(value) {
        let hint = if pattern!(
            r"selected STANDARD_RDP_SECURITY|only supports Standard RDP Security"
        )
        .is_match(value)
        {
            tr(
                zh,
                "服务器选择了传统 RDP，自动模式不会降级。如果确认是可信的旧服务器，可在「高级 → 安全模式」选择「传统 RDP」。",
                "The server selected Standard RDP. Auto mode will not downgrade. For a trusted legacy server, choose Standard RDP under Advanced → Security mode.",
            )
        } else {
            tr(
                zh,
                "RDP 安全协商失败，请核对连接的安全模式和远端桌面服务配置。",
                "RDP negotiation failed. Check the security mode and the Remote Desktop service configuration.",
            )
        };
        return Some(diagnostic(hint, value, zh));
    }
    None
}

#[test]
fn connection_test_errors_preserve_the_hop_and_explain_the_cause() {
    let reason = "command error: SSH hop 1 (Production): SSH connect failed: ";
    let refused = test_failure(&format!("{reason}Connection refused"), true, false);
    assert!(refused.starts_with("测试连接失败：目标服务器或代理拒绝了 TCP 连接。"));
    assert!(
        refused.ends_with("详细错误：SSH hop 1 (Production): SSH 连接失败：Connection refused")
    );
    let missing = test_failure(
        &format!("{reason}SSH config has no writable known_hosts destination"),
        false,
        false,
    );
    assert!(missing.starts_with("Test connection failed: Check the selected protocol"));
    assert!(
        missing
            .ends_with("SSH connection failed: SSH config has no writable known_hosts destination")
    );
    assert!(!missing.contains("command error:"));
    assert!(
        test_failure(
            "SSH Authentication failed at example (configured method: password)",
            true,
            false
        )
        .contains("认证方式：password")
    );
    assert!(test_failure("E170001: Password incorrect", true, true).contains("SVN 用户名"));
}
