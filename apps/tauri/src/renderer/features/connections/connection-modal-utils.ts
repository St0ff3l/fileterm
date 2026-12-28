import type { CreateProfileInput, SshConnectionDefaults } from '@fileterm/core'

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
    telnet: 23,
    serial: 0,
    rdp: 3389,
    vnc: 5900
  }
  return {
    ...prev,
    type: nextType,
    ...((['rdp', 'vnc'].includes(nextType) || ['rdp', 'vnc'].includes(prev.type)) && prev.type !== nextType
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
    port:
      prev.port === defaults[prev.type] ||
      !prev.port ||
      (prev.type !== nextType && (['rdp', 'vnc'].includes(nextType) || ['rdp', 'vnc'].includes(prev.type)))
        ? defaults[nextType]
        : prev.port,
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
    return saved.host === current.host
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
