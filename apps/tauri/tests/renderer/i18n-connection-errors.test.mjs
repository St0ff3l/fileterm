import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const exports = {}
const source = readFileSync(new URL('../../src/renderer/i18n.ts', import.meta.url), 'utf8')
vm.runInNewContext(
  ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
  }).outputText,
  { exports, URLSearchParams }
)

test('localizes detailed SSH handshake errors inside hop failures', () => {
  const raw =
    'SSH hop 1 (Windows xlight ssh): SSH connect failed: DH prime size (1024 bits) not within requested range (3072-8192 bits)'

  exports.setLocale('zhCN')
  assert.equal(
    exports.localizeConnectionErrorText(raw),
    'SSH hop 1 (Windows xlight ssh): SSH 连接失败：服务器提供的 DH 素数为 1024 位，超出本连接请求的 3072–8192 位范围。请调整服务器 DH 参数，或对可信的旧服务器启用“兼容旧服务器算法”。'
  )

  exports.setLocale('enUS')
  assert.equal(
    exports.localizeConnectionErrorText(raw),
    'SSH hop 1 (Windows xlight ssh): SSH connection failed: The server offered a 1024-bit DH prime, outside this connection’s requested 3072–8192-bit range. Update the server DH parameters, or enable “Legacy server algorithms” for a trusted old server.'
  )
})

test('localizes disconnects inside SSH hop failures', () => {
  exports.setLocale('zhCN')
  assert.equal(
    exports.localizeConnectionErrorText('SSH hop 1 (Windows xlight ssh): SSH connect failed: Disconnected'),
    'SSH hop 1 (Windows xlight ssh): SSH 服务器在握手阶段主动断开连接，请等待几秒后再试；若仍失败请检查服务器连接限制。'
  )
})

test('adds actionable diagnostics for common connection failures and keeps raw details', () => {
  exports.setLocale('zhCN')

  const refused = exports.localizeConnectionErrorText(
    'FTP connect failed: host="192.0.2.4" port=21: Connection refused (os error 10061)'
  )
  assert.match(refused, /目标服务器或代理拒绝了 TCP 连接/)
  assert.match(refused, /192\.0\.2\.4.*10061/)

  const dns = exports.localizeConnectionErrorText(
    'Telnet connect failed: host="bad.example" port=23: failed to lookup address information: No such host is known (os error 11001)'
  )
  assert.match(dns, /无法解析目标或代理的主机名/)
  assert.match(dns, /bad\.example.*11001/)

  const timeout = exports.localizeConnectionErrorText(
    'FTP connect/login timed out: host="192.0.2.4" port=21 after 30 seconds'
  )
  assert.match(timeout, /连接等待响应超时/)
  assert.match(timeout, /30 seconds/)

  const authentication = exports.localizeConnectionErrorText(
    'SSH Authentication failed at 192.0.2.4:2222 (configured method: password)'
  )
  assert.match(authentication, /身份验证被服务器拒绝/)
  assert.match(authentication, /认证方式：password/)

  assert.match(
    exports.localizeConnectionErrorText('FTP login failed: Invalid response: [530] Login incorrect'),
    /服务器拒绝了身份验证/
  )
  assert.match(
    exports.localizeConnectionErrorText('FTPS TLS handshake failed: certificate verify failed'),
    /TLS\/证书协商失败/
  )
  assert.match(exports.localizeConnectionErrorText('SSH connect failed: Key exchange init failed'), /SSH 握手未完成/)
  const algorithmMismatch = exports.localizeConnectionErrorText(
    'SSH connect failed: No common Kex algorithm - ours: ["curve25519-sha256"], theirs: ["diffie-hellman-group1-sha1"]'
  )
  assert.match(algorithmMismatch, /没有共同支持的算法/)
  assert.match(algorithmMismatch, /curve25519-sha256.*diffie-hellman-group1-sha1/)
  assert.match(
    exports.localizeConnectionErrorText('FTP control handshake failed: unexpected frame'),
    /FTP、显式 FTPS 或隐式 FTPS/
  )
  assert.match(
    exports.localizeConnectionErrorText('FTP connect failed: an unfamiliar transport error'),
    /请核对所选协议、主机\/IP、端口/
  )

  exports.setLocale('enUS')
  assert.match(
    exports.localizeConnectionErrorText('Telnet connect failed: Connection refused (os error 10061)'),
    /target server or proxy refused the TCP connection/i
  )
})

test('reports RDP certificate discovery and mismatch without FTP diagnostics', () => {
  const fingerprint = 'a1'.repeat(32)
  const probe = `command error: RDP server certificate SHA-256: ${fingerprint}. Verify it before adding a pin.`
  const mismatch = `RDP certificate changed. Presented SHA-256: ${fingerprint}`

  exports.setLocale('zhCN')
  assert.match(exports.localizeConnectionErrorText(probe), /已读取 RDP.*本次测试未验证账号密码/)
  assert.ok(exports.localizeConnectionErrorText(probe).includes(fingerprint))
  assert.match(exports.localizeConnectionErrorText(mismatch), /指纹不一致，连接已停止/)
  assert.match(
    exports.localizeConnectionErrorText('RDP TLS failed: certificate verify failed'),
    /RDP 的 TLS 握手未完成/
  )
  assert.doesNotMatch(exports.localizeConnectionErrorText(probe), /FTP/)
  assert.equal(
    exports.localizeConnectionErrorText('RDP certificate was not trusted'),
    '未信任 RDP 服务器证书，连接已取消。'
  )

  exports.setLocale('enUS')
  assert.match(exports.localizeConnectionErrorText(probe), /This test did not verify your credentials/)
  assert.match(exports.localizeConnectionErrorText(mismatch), /did not match the configured fingerprint/)
})

test('explains remote desktop connection failures with the target and system detail', () => {
  exports.setLocale('zhCN')
  const hostDown = exports.localizeRemoteDesktopErrorText(
    'Telnet connect failed: host="192.168.31.143" port=3389: Host is down (os error 64)',
    '192.168.31.143:3389'
  )
  assert.match(hostDown, /192\.168\.31\.143:3389/)
  assert.match(hostDown, /可能已关机/)
  assert.match(hostDown, /Host is down \(os error 64\)/)

  assert.match(
    exports.localizeRemoteDesktopErrorText('connect failed: Connection refused (os error 10061)', 'pc:3389'),
    /远程桌面服务已启用.*Connection refused/
  )
  assert.match(exports.localizeRemoteDesktopErrorText('connection timed out', 'pc:3389'), /连接远端电脑 pc:3389 超时/)

  exports.setLocale('enUS')
  assert.match(
    exports.localizeRemoteDesktopErrorText('Host is down (os error 64)', 'pc:3389'),
    /powered off.*Host is down/
  )
})

test('connection test errors keep their diagnosis when the peer closed the connection', () => {
  const appErrorExports = {}
  const appErrorSource = readFileSync(new URL('../../src/renderer/app/app-error-utils.ts', import.meta.url), 'utf8')
  vm.runInNewContext(
    ts.transpileModule(appErrorSource, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports: appErrorExports,
      require(name) {
        if (name === '../i18n') return exports
        if (name === './app-shell-utils') return { REMOTE_METHOD_ERROR_PREFIX: '' }
        throw new Error(`Unexpected import ${name}`)
      }
    }
  )

  exports.setLocale('zhCN')
  const message = appErrorExports.formatAppError('测试连接', 'FTP connect failed: connection closed by server', 'zhCN')
  assert.match(message, /服务器或代理在连接过程中关闭\/重置了连接/)
  assert.match(message, /FTP 连接失败/)

  const shareMessage = appErrorExports.formatAppError(
    '连接 SMB 网络共享',
    'SMB 连接失败（Windows 错误码 53），Connection closed by server',
    'zhCN'
  )
  assert.match(shareMessage, /服务器或代理在连接过程中关闭\/重置了连接/)
  assert.match(shareMessage, /Windows 错误码 53/)
})

test('terminal localization enriches FileTerm connection notices without changing remote output', () => {
  const terminalExports = {}
  const terminalSource = readFileSync(
    new URL('../../src/renderer/components/terminal-view-utils.ts', import.meta.url),
    'utf8'
  ).replaceAll('import.meta.env.DEV', 'false')
  vm.runInNewContext(
    ts.transpileModule(terminalSource, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports: terminalExports,
      require(name) {
        if (name === '../app/terminal-transcript') return { stripClinkAutosuggestPrompt: (value) => value }
        if (name === '../i18n') return exports
        throw new Error(`Unexpected import ${name}`)
      }
    }
  )

  exports.setLocale('zhCN')
  const internal = '连接失败: FTP connect failed: Connection refused (os error 10061)'
  assert.match(terminalExports.localizeTerminalText(internal), /目标服务器或代理拒绝了 TCP 连接/)

  const remoteOutput = 'curl: (7) Failed to connect: Connection refused'
  assert.equal(terminalExports.localizeTerminalText(remoteOutput), remoteOutput)
})

test('localizes standalone SSH tunnel and credential cancellation errors', () => {
  exports.setLocale('zhCN')
  assert.match(exports.localizeConnectionErrorText('SSH interaction channel closed'), /SSH 交互通道已关闭/)
  assert.equal(exports.localizeConnectionErrorText('SSH connection canceled'), 'SSH 连接操作已取消')
  assert.equal(
    exports.localizeConnectionErrorText('SSH hop 1 (群晖): SSH credentials request canceled'),
    'SSH hop 1 (群晖): 已取消输入 SSH 登录凭据'
  )
  assert.equal(
    exports.localizeConnectionErrorText(
      'SSH startup requires host-verification; start the tunnel manually to continue'
    ),
    '自启动需要手动交互确认（主机密钥验证），请点击启动以继续'
  )
  assert.equal(
    exports.localizeConnectionErrorText('Tunnel listen failed on 127.0.0.1:8080: Address already in use'),
    '端口转发监听失败（127.0.0.1:8080）：Address already in use'
  )
})

test('RDP authentication keeps the Windows status code and distinguishes denied logon rights', () => {
  exports.setLocale('zhCN')
  const logonFailure = exports.localizeConnectionErrorText('RDP NLA failed: Windows status 0xC000006D')
  assert.match(logonFailure, /NLA.*账户密码.*0xC000006D/)
  const logonDenied = exports.localizeConnectionErrorText('RDP NLA failed: Windows status 0xC000015B')
  assert.match(logonDenied, /远程桌面登录权限.*0xC000015B/)
})

test('RDP negotiation errors never suggest FTP settings or automatic downgrade', () => {
  for (const locale of ['zhCN', 'enUS']) {
    exports.setLocale(locale)
    const error =
      'command error: RDP negotiation failed: [Initiation] reason: client advertised SSL, but server selected STANDARD_RDP_SECURITY'
    const message = exports.localizeConnectionErrorText(error)
    assert.match(message, locale === 'zhCN' ? /传统 RDP.*安全模式/ : /Standard RDP.*Security mode/)
    assert.doesNotMatch(message, /FTP/)
    assert.doesNotMatch(
      exports.localizeConnectionErrorText('RDP negotiation failed: SSL required'),
      /FTP|传统 RDP|Standard RDP/
    )
    assert.match(
      exports.localizeConnectionErrorText('RDP standard security requires a proprietary RDP certificate'),
      /128/
    )
  }
})
