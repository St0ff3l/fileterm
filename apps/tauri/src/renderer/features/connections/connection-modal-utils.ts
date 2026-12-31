import { isDesktopOnlySession, type CreateProfileInput, type SshConnectionDefaults } from '@fileterm/core'
import { normalizeConnectionHost } from '@fileterm/shared'

export type SshConnectionSettingKey = keyof SshConnectionDefaults

export type ConnectionFormSetter = (
  value: CreateProfileInput | ((previous: CreateProfileInput) => CreateProfileInput)
) => void

export function effectiveConnectionSetting<K extends SshConnectionSettingKey>(
  form: CreateProfileInput,
  defaults: SshConnectionDefaults,
  key: K
): SshConnectionDefaults[K] {
  const value = (form as unknown as Record<string, unknown>)[key]
  return (value ?? defaults[key]) as SshConnectionDefaults[K]
}

export function isValidFtpCertificateFingerprint(value: string): boolean {
  const normalized = value
    .trim()
    .replace(/^sha256:/i, '')
    .replace(/[\s:]/g, '')
  if (/^[0-9a-f]{64}$/i.test(normalized)) {
    return true
  }
  // A SHA-256 digest encoded as Base64 is 43 characters without padding or
  // 44 characters with the usual trailing '='.
  return /^[A-Za-z0-9+/]{43}={0,1}$/.test(normalized)
}

export const SSH_CONFIG_CONNECTION_TYPE = 'ssh-config'

export function svnProfileInput(form: CreateProfileInput): CreateProfileInput | null {
  const remotePath = form.remotePath.trim()
  const match = /^(?:https?|svn|file):\/\/([^/]*)(.*)$/i.exec(remotePath)
  if (!match || match[1].includes('@') || /[\\?#\p{Cc}]/u.test(remotePath)) return null
  const [, authority, path] = match
  let url: URL
  try {
    url = new URL(remotePath)
    if (url.protocol === 'svn:') {
      // Non-special URL schemes skip DNS host normalization and default port handling.
      url.hostname = new URL('https://' + authority).hostname
      if (url.port === '3690') url.port = ''
    }
  } catch {
    return null
  }
  if (url.protocol === 'file:') {
    if (
      (authority && authority.toLowerCase() !== 'localhost') ||
      url.hostname ||
      !path ||
      path.startsWith('//') ||
      /%(?:2f|5c|00)/i.test(path)
    )
      return null
  } else if (!authority || !url.hostname || url.port === '0') return null

  const { name, group, tags, deviceRole, note, username, password, copyPasswordFromProfileId, localPath } = form
  const ports: Record<string, number> = { 'https:': 443, 'http:': 80, 'svn:': 3690, 'file:': 0 }
  return {
    type: 'svn',
    name,
    group,
    tags,
    deviceRole,
    note,
    host: normalizeConnectionHost(url.hostname) || 'localhost',
    port: url.port ? Number(url.port) : ports[url.protocol],
    remotePath: url.href,
    localPath: localPath?.trim(),
    username: username.trim(),
    password,
    copyPasswordFromProfileId
  }
}

export function editSvnIdentity(form: CreateProfileInput, change: { remotePath: string } | { username: string }) {
  const next = { ...form, ...change }
  if (!form.password) return next
  const before = svnProfileInput(form)
  const after = svnProfileInput(next)
  if (!before || !after || before.remotePath !== after.remotePath || before.username !== after.username) {
    next.password = ''
  }
  return next
}

export function changeConnectionProtocol(
  prev: CreateProfileInput,
  value: string,
  connectionDefaults: SshConnectionDefaults
): CreateProfileInput {
  const pickedSshConfig = value === SSH_CONFIG_CONNECTION_TYPE
  const nextType = (pickedSshConfig ? 'ssh' : value) as CreateProfileInput['type']
  const defaults: Record<CreateProfileInput['type'], number> = {
    ssh: 22,
    sftp: 22,
    ftp: 21,
    svn: 443,
    telnet: 23,
    serial: 0,
    rdp: 3389,
    vnc: 5900
  }
  const resetCredentials = prev.type !== nextType && (isDesktopOnlySession(prev.type) || isDesktopOnlySession(nextType))
  return {
    ...prev,
    type: nextType,
    ...(resetCredentials
      ? {
          password: null,
          passphrase: undefined,
          privateKeyPath: undefined,
          privateKeyId: undefined,
          sudoPassword: null,
          suPassword: null,
          otpSecret: null,
          username: '',
          jumpProfileId: undefined,
          jumpProfileIds: [],
          tunnelProfileId: undefined,
          forwards: [],
          trustedHostFingerprint: '',
          rdpDomain: undefined,
          rdpFingerprint: undefined,
          rdpStandardSecurity: undefined,
          rdpTlsOnly: undefined,
          rdpPromptForLogin: undefined,
          desktopClipboard: undefined,
          desktopSshProfileId: undefined,
          sshNetworkInterface: null,
          enableExecChannel: false,
          enableResourceMonitoring: false,
          sessionLogEnabled: false
        }
      : {}),
    port: prev.port === defaults[prev.type] || !prev.port || resetCredentials ? defaults[nextType] : prev.port,
    ...(prev.type !== nextType && (prev.type === 'svn' || nextType === 'svn')
      ? { host: '', localPath: '', proxy: undefined, proxyPassword: undefined, proxyProfileId: undefined }
      : {}),
    authType: pickedSshConfig
      ? 'sshConfig'
      : nextType === 'ssh' || nextType === 'sftp'
        ? prev.authType && prev.authType !== 'sshConfig'
          ? prev.authType
          : nextType === 'ssh'
            ? 'system'
            : 'password'
        : 'password',
    useEmptyPassword: nextType === 'ssh' || nextType === 'sftp' ? prev.useEmptyPassword : false,
    deviceMode: nextType === 'ssh' ? (prev.type === 'ssh' ? (prev.deviceMode ?? 'server') : 'server') : undefined,
    networkDeviceVendor:
      nextType === 'ssh' ? (prev.type === 'ssh' ? (prev.networkDeviceVendor ?? 'auto') : 'auto') : undefined,
    terminalType:
      nextType === 'ssh'
        ? prev.type === 'ssh'
          ? prev.terminalType
          : undefined
        : nextType === 'telnet'
          ? prev.type === 'telnet'
            ? (prev.terminalType ?? 'xterm-256color')
            : 'xterm-256color'
          : undefined,
    remotePath:
      nextType === 'ssh' || nextType === 'sftp'
        ? prev.type === 'ssh' || prev.type === 'sftp'
          ? prev.remotePath || '.'
          : '.'
        : nextType === 'ftp'
          ? prev.type === 'ftp'
            ? prev.remotePath || '/'
            : '/'
          : '',
    ...(nextType === 'sftp'
      ? {
          jumpProfileId: undefined,
          jumpProfileIds: [],
          tunnelProfileId: undefined,
          forwards: [],
          enableExecChannel: false,
          enableResourceMonitoring: false,
          sftpEnabled: true,
          sessionLogEnabled: false
        }
      : nextType === 'ssh' && prev.type === 'sftp'
        ? {
            enableExecChannel: connectionDefaults.enableExecChannel,
            enableResourceMonitoring: connectionDefaults.enableResourceMonitoring,
            sftpEnabled: true
          }
        : {})
  }
}

export function connectionProtocolKey(form: CreateProfileInput): string {
  return form.type === 'ssh' && form.authType === 'sshConfig' ? SSH_CONFIG_CONNECTION_TYPE : form.type
}

export function switchConnectionProtocolDraft(
  drafts: Map<string, CreateProfileInput>,
  current: CreateProfileInput,
  protocol: string,
  defaults: SshConnectionDefaults,
  editingType?: CreateProfileInput['type']
): CreateProfileInput {
  drafts.set(connectionProtocolKey(current), current)
  const saved = drafts.get(protocol)
  if (saved) {
    return saved.type === 'svn' || current.type === 'svn' || saved.host === current.host
      ? saved
      : { ...saved, host: current.host, rdpFingerprint: '', trustedHostFingerprint: '' }
  }

  const next = changeConnectionProtocol(current, protocol, defaults)
  if (current.type === next.type) return next
  const original = drafts.get(editingType ?? current.type) ?? drafts.get(SSH_CONFIG_CONNECTION_TYPE) ?? current
  return {
    ...next,
    name:
      editingType && editingType !== next.type && original.name
        ? `${original.name} · ${next.type.toUpperCase()}`
        : next.name,
    username: '',
    copyPasswordFromProfileId: undefined,
    password: null,
    privateKeyId: undefined,
    privateKeyPath: undefined,
    passphrase: undefined,
    sudoPassword: null,
    suPassword: null,
    otpSecret: null,
    trustedHostFingerprint: ''
  }
}
