import {
  DEFAULT_RESOURCE_MONITORING_METRICS,
  DEFAULT_RESOURCE_MONITORING_METRIC_ORDER,
  DEFAULT_SSH_CONNECTION_DEFAULTS
} from '@fileterm/core'
import type {
  ConnectionProfile,
  CreateProfileInput,
  LocalFileItem,
  SshConnectionDefaults,
  SshConnectionOverrides,
  SshProfile,
  SftpProfile,
  WorkspaceSnapshot
} from '@fileterm/core'
import { t } from '../i18n'

export const emptyState: WorkspaceSnapshot = {
  profiles: [],
  folders: [],
  commandFolders: [],
  commandTemplates: [],
  tabs: [],
  activeTabId: null,
  transfers: [],
  sessions: {}
}

export const localPreviewFiles: LocalFileItem[] = []

export const previewLocalPath = ''

export const previewState: WorkspaceSnapshot = emptyState

export const defaultForm: CreateProfileInput = {
  type: 'ssh',
  name: '',
  host: '',
  port: 22,
  username: '',
  group: t.defaultGroup,
  // SSH/SFTP sessions start in the server-provided home directory. The Rust
  // bridge resolves this to a canonical SFTP path after the subsystem opens;
  // FTP keeps its protocol root via the connection-type defaults.
  remotePath: '.',
  followShellCwd: true,
  deviceRole: 'server',
  note: '',
  filePaneMode: 'local',
  sessionLogEnabled: false,
  sessionLogDirectory: '',
  password: '',
  useEmptyPassword: false,
  privateKeyId: '',
  privateKeyPath: '',
  passphrase: '',
  trustedHostFingerprint: '',
  authType: 'password',
  deviceMode: 'server',
  networkDeviceVendor: 'auto',
  encoding: 'UTF-8',
  backspaceKey: 'ASCII',
  deleteKey: 'VT220',
  terminalCommandCompletion: true,
  enableExecChannel: true,
  enableResourceMonitoring: true,
  resourceMonitoringIntervalSeconds: 1,
  resourceMonitoringMetrics: DEFAULT_RESOURCE_MONITORING_METRICS,
  resourceMonitoringMetricOrder: DEFAULT_RESOURCE_MONITORING_METRIC_ORDER,
  reconnectMode: 'none',
  reconnectMaxAttempts: 0,
  reconnectInitialDelayMs: 2000,
  reconnectMaxDelayMs: 30000,
  keepaliveEnabled: true,
  keepaliveIntervalSeconds: 30,
  keepaliveMaxMisses: 3,
  connectTimeoutSeconds: 30,
  operationTimeoutSeconds: 60,
  sftpEnabled: true,
  legacyAlgorithms: false,
  secure: false,
  securityMode: 'none',
  transferMode: 'passive',
  certificateFingerprint: '',
  // Leave the auto-detect terminal unset so the backend can choose vt100 for
  // a detected network device and xterm-256color for an ordinary server.
  terminalType: undefined,
  crNul: true,
  loginScript: '',
  proxy: { type: 'none', host: '', port: 1080, username: '' },
  proxyPassword: '',
  proxyProfileId: undefined,
  tunnelProfileId: undefined,
  sudoPassword: '',
  suPassword: '',
  forwards: [],
  devicePath: '',
  deviceSerialNumber: '',
  deviceVendorId: undefined,
  deviceProductId: undefined,
  devicePortType: undefined,
  baudRate: 115200,
  dataBits: 8,
  stopBits: 1,
  parity: 'none',
  flowControl: 'none',
  newlineMode: 'none',
  inputMode: 'text',
  lineMode: false,
  outputMode: 'text',
  localEcho: false,
  dtrOnOpen: true,
  rtsOnOpen: false,
  dtrOnClose: undefined,
  rtsOnClose: undefined,
  serialCharDelayMs: 0,
  serialLineDelayMs: 0,
  serialReceiveIdleTimeoutMs: 5000,
  serialWriteTimeoutMs: 30000,
  serialTransferMaxFileBytes: 4 * 1024 * 1024 * 1024,
  serialTransferMaxBatchBytes: 16 * 1024 * 1024 * 1024,
  serialTransferMaxFiles: 128,
  rs485Mode: 'none',
  rs485RtsOnSend: true,
  rs485DelayRtsBeforeSendMs: 0,
  rs485DelayRtsAfterSendMs: 0,
  sessionLogIncludeInput: false,
  sessionLogTimestamps: false,
  sessionLogRaw: false
}

function connectionOverridesForProfile(profile: SshProfile | SftpProfile): SshConnectionOverrides {
  if (profile.connectionOverrides) {
    return { ...profile.connectionOverrides }
  }

  // Profiles written before global defaults existed stored these values
  // directly. Treat present legacy fields as explicit local overrides so
  // introducing global defaults does not silently change existing hosts.
  const overrides: SshConnectionOverrides = {}
  if (profile.useEmptyPassword !== undefined) overrides.useEmptyPassword = profile.useEmptyPassword
  if (profile.terminalCommandCompletion !== undefined)
    overrides.terminalCommandCompletion = profile.terminalCommandCompletion
  if (profile.enableExecChannel !== undefined) overrides.enableExecChannel = profile.enableExecChannel
  if (profile.enableResourceMonitoring !== undefined) {
    overrides.enableResourceMonitoring = profile.enableResourceMonitoring
  }
  if (profile.resourceMonitoringIntervalSeconds !== undefined) {
    overrides.resourceMonitoringIntervalSeconds = profile.resourceMonitoringIntervalSeconds
  }
  if (profile.reconnectMode !== undefined) overrides.reconnectMode = profile.reconnectMode
  if (profile.legacyAlgorithms !== undefined) overrides.legacyAlgorithms = profile.legacyAlgorithms
  return overrides
}

function connectionSettingsForProfile(
  profile: SshProfile | SftpProfile,
  defaults: SshConnectionDefaults
): SshConnectionDefaults {
  const overrides = connectionOverridesForProfile(profile)
  return {
    terminalCommandCompletion: overrides.terminalCommandCompletion ?? profile.terminalCommandCompletion ?? true,
    useEmptyPassword: overrides.useEmptyPassword ?? profile.useEmptyPassword ?? defaults.useEmptyPassword,
    enableExecChannel: overrides.enableExecChannel ?? profile.enableExecChannel ?? defaults.enableExecChannel,
    enableResourceMonitoring:
      overrides.enableResourceMonitoring ?? profile.enableResourceMonitoring ?? defaults.enableResourceMonitoring,
    resourceMonitoringIntervalSeconds:
      overrides.resourceMonitoringIntervalSeconds ??
      profile.resourceMonitoringIntervalSeconds ??
      defaults.resourceMonitoringIntervalSeconds,
    // Metrics are handled by direct pass-through in profileToForm; these
    // entries only satisfy the full-defaults shape for the form helper.
    resourceMonitoringMetrics: defaults.resourceMonitoringMetrics,
    resourceMonitoringMetricOrder: defaults.resourceMonitoringMetricOrder,
    reconnectMode: overrides.reconnectMode ?? profile.reconnectMode ?? defaults.reconnectMode,
    legacyAlgorithms: overrides.legacyAlgorithms ?? profile.legacyAlgorithms ?? defaults.legacyAlgorithms,
    sshAgentSocketPath: defaults.sshAgentSocketPath
  }
}

export function profileToCopyForm(profile: ConnectionProfile, defaults: SshConnectionDefaults): CreateProfileInput {
  const form = profileToForm(profile, defaults)
  return {
    ...form,
    name: `${profile.name} (${t.copy})`,
    copyPasswordFromProfileId: profile.hasSavedPassword ? profile.id : undefined,
    password: '',
    passphrase: '',
    sudoPassword: '',
    suPassword: '',
    otpSecret: '',
    proxyPassword: '',
    proxy: form.proxy && { ...form.proxy, password: undefined },
    trustedHostFingerprint: '',
    certificateFingerprint: '',
    rdpFingerprint: ''
  }
}

export function profileToForm(
  profile: ConnectionProfile,
  connectionDefaults: SshConnectionDefaults = DEFAULT_SSH_CONNECTION_DEFAULTS
): CreateProfileInput {
  const isSshTransport = profile.type === 'ssh' || profile.type === 'sftp'
  const sshConnectionSettings = isSshTransport
    ? connectionSettingsForProfile(profile, connectionDefaults)
    : DEFAULT_SSH_CONNECTION_DEFAULTS
  return {
    type: profile.type,
    name: profile.name,
    host: profile.host,
    port: profile.port,
    username: profile.username,
    group: profile.group,
    remotePath: profile.remotePath,
    followShellCwd: profile.followShellCwd ?? ['', '.', '/'].includes(profile.remotePath.trim()),
    localPath: profile.localPath ?? '',
    filePaneMode: profile.filePaneMode ?? 'local',
    transferSidebarCollapsedByDefault: profile.transferSidebarCollapsedByDefault,
    sftpNoDelete: profile.sftpNoDelete ?? false,
    note: profile.note ?? '',
    deviceRole: profile.deviceRole ?? 'server',
    tags: profile.tags,
    sessionLogEnabled: profile.sessionLogEnabled ?? false,
    sessionLogDirectory: profile.sessionLogDirectory ?? '',
    otpSecret: '',
    otpPrompt: isSshTransport ? (profile.otpPrompt ?? '') : '',
    password:
      isSshTransport ||
      profile.type === 'ftp' ||
      profile.type === 'svn' ||
      profile.type === 'rdp' ||
      profile.type === 'vnc'
        ? (profile.password ?? '')
        : '',
    ...(profile.type === 'rdp' || profile.type === 'vnc'
      ? {
          rdpDomain: profile.rdpDomain,
          rdpFingerprint: profile.rdpFingerprint,
          rdpStandardSecurity: profile.rdpStandardSecurity,
          rdpTlsOnly: profile.rdpTlsOnly,
          rdpPromptForLogin: profile.rdpPromptForLogin,
          desktopClipboard: profile.desktopClipboard,
          desktopSshProfileId: profile.desktopSshProfileId
        }
      : {}),
    useEmptyPassword: isSshTransport ? sshConnectionSettings.useEmptyPassword : false,
    trustedHostFingerprint: isSshTransport ? (profile.trustedHostFingerprint ?? '') : '',
    authType: isSshTransport ? (profile.authType === 'system' ? 'password' : profile.authType) : 'password',
    deviceMode: profile.type === 'ssh' ? (profile.deviceMode ?? 'server') : undefined,
    networkDeviceVendor: profile.type === 'ssh' ? (profile.networkDeviceVendor ?? 'auto') : undefined,
    privateKeyId: isSshTransport ? (profile.privateKeyId ?? '') : '',
    privateKeyPath: isSshTransport ? (profile.privateKeyPath ?? '') : '',
    passphrase: isSshTransport ? (profile.passphrase ?? '') : '',
    encoding: profile.type === 'svn' ? undefined : (profile.encoding ?? 'UTF-8'),
    backspaceKey: profile.type === 'ssh' ? (profile.backspaceKey ?? 'ASCII') : 'ASCII',
    sshInputCompatibility: profile.type === 'ssh' && profile.sshInputCompatibility === true,
    deleteKey: profile.type === 'ssh' ? (profile.deleteKey ?? 'VT220') : 'VT220',
    terminalCommandCompletion: profile.type === 'ssh' ? sshConnectionSettings.terminalCommandCompletion : true,
    enableExecChannel:
      profile.type === 'sftp' ? false : profile.type === 'ssh' ? sshConnectionSettings.enableExecChannel : true,
    enableResourceMonitoring:
      profile.type === 'sftp' ? false : profile.type === 'ssh' ? sshConnectionSettings.enableResourceMonitoring : true,
    resourceMonitoringIntervalSeconds:
      profile.type === 'ssh' ? sshConnectionSettings.resourceMonitoringIntervalSeconds : 1,
    // Sidebar metrics stay pass-through: a profile without saved values keeps
    // its legacy fallback instead of being rewritten with current defaults.
    resourceMonitoringMetrics: profile.type === 'ssh' ? profile.resourceMonitoringMetrics : undefined,
    resourceMonitoringMetricOrder: profile.type === 'ssh' ? profile.resourceMonitoringMetricOrder : undefined,
    reconnectMode: isSshTransport ? sshConnectionSettings.reconnectMode : (profile.reconnectMode ?? 'none'),
    reconnectMaxAttempts: profile.reconnectMaxAttempts ?? 0,
    reconnectInitialDelayMs: profile.reconnectInitialDelayMs ?? 2000,
    reconnectMaxDelayMs: profile.reconnectMaxDelayMs ?? 30000,
    keepaliveEnabled: profile.keepaliveEnabled ?? true,
    keepaliveIntervalSeconds: profile.keepaliveIntervalSeconds ?? 30,
    keepaliveMaxMisses: profile.keepaliveMaxMisses ?? 3,
    connectTimeoutSeconds: profile.connectTimeoutSeconds ?? 30,
    operationTimeoutSeconds: profile.operationTimeoutSeconds ?? 60,
    disableChecksumTimeoutCap: isSshTransport ? (profile.disableChecksumTimeoutCap ?? false) : false,
    sftpEnabled: profile.type === 'sftp' ? true : profile.type === 'ssh' ? (profile.sftpEnabled ?? true) : false,
    legacyAlgorithms: isSshTransport ? sshConnectionSettings.legacyAlgorithms : false,
    secure: profile.type === 'ftp' ? profile.secure : false,
    securityMode: profile.type === 'ftp' ? (profile.securityMode ?? (profile.secure ? 'explicit' : 'none')) : 'none',
    transferMode: profile.type === 'ftp' ? (profile.transferMode ?? 'passive') : 'passive',
    certificateFingerprint: profile.type === 'ftp' ? (profile.certificateFingerprint ?? '') : '',
    terminalType:
      profile.type === 'ssh'
        ? profile.terminalType
        : profile.type === 'telnet'
          ? (profile.terminalType ?? 'xterm-256color')
          : 'xterm-256color',
    crNul: profile.type === 'telnet' ? (profile.crNul ?? true) : true,
    loginScript: profile.type === 'telnet' ? (profile.loginScript ?? '') : '',
    proxy:
      isSshTransport ||
      profile.type === 'telnet' ||
      profile.type === 'ftp' ||
      profile.type === 'rdp' ||
      profile.type === 'vnc'
        ? (profile.proxy ?? { type: 'none', host: '', port: 1080 })
        : { type: 'none', host: '', port: 1080 },
    proxyPassword:
      isSshTransport ||
      profile.type === 'telnet' ||
      profile.type === 'ftp' ||
      profile.type === 'rdp' ||
      profile.type === 'vnc'
        ? (profile.proxy?.password ?? '')
        : '',
    proxyProfileId:
      isSshTransport ||
      profile.type === 'telnet' ||
      profile.type === 'ftp' ||
      profile.type === 'rdp' ||
      profile.type === 'vnc'
        ? profile.proxyProfileId
        : undefined,
    tunnelProfileId: profile.type === 'ssh' ? profile.tunnelProfileId : undefined,
    sshNetworkInterface: profile.type === 'ssh' ? profile.sshNetworkInterface : undefined,
    sudoPassword: '',
    suPassword: '',
    jumpProfileId: profile.type === 'ssh' ? profile.jumpProfileId : undefined,
    jumpProfileIds:
      profile.type === 'ssh' && Array.isArray(profile.jumpProfileIds)
        ? profile.jumpProfileIds.filter((id) => typeof id === 'string')
        : undefined,
    forwards: profile.type === 'ssh' ? (profile.forwards ?? []) : [],
    disableShellIntegration: profile.type === 'ssh' ? profile.disableShellIntegration : false,
    devicePath: profile.type === 'serial' ? (profile.devicePath ?? '') : '',
    deviceSerialNumber: profile.type === 'serial' ? (profile.deviceSerialNumber ?? '') : '',
    deviceVendorId: profile.type === 'serial' ? profile.deviceVendorId : undefined,
    deviceProductId: profile.type === 'serial' ? profile.deviceProductId : undefined,
    devicePortType: profile.type === 'serial' ? profile.devicePortType : undefined,
    baudRate: profile.type === 'serial' ? (profile.baudRate ?? 115200) : 115200,
    dataBits: profile.type === 'serial' ? (profile.dataBits ?? 8) : 8,
    stopBits: profile.type === 'serial' ? (profile.stopBits ?? 1) : 1,
    parity: profile.type === 'serial' ? (profile.parity ?? 'none') : 'none',
    flowControl: profile.type === 'serial' ? (profile.flowControl ?? 'none') : 'none',
    newlineMode:
      profile.type === 'serial'
        ? (profile.newlineMode ?? 'none')
        : profile.type === 'telnet'
          ? (profile.newlineMode ?? 'crlf')
          : 'none',
    inputMode: profile.type === 'serial' ? (profile.inputMode ?? 'text') : 'text',
    lineMode: profile.type === 'serial' ? (profile.lineMode ?? false) : false,
    outputMode: profile.type === 'serial' ? (profile.outputMode ?? 'text') : 'text',
    localEcho: profile.type === 'serial' ? (profile.localEcho ?? false) : false,
    dtrOnOpen: profile.type === 'serial' ? (profile.dtrOnOpen ?? true) : true,
    rtsOnOpen: profile.type === 'serial' ? (profile.rtsOnOpen ?? false) : false,
    dtrOnClose: profile.type === 'serial' ? profile.dtrOnClose : undefined,
    rtsOnClose: profile.type === 'serial' ? profile.rtsOnClose : undefined,
    serialCharDelayMs: profile.type === 'serial' ? (profile.serialCharDelayMs ?? 0) : 0,
    serialLineDelayMs: profile.type === 'serial' ? (profile.serialLineDelayMs ?? 0) : 0,
    serialReceiveIdleTimeoutMs: profile.type === 'serial' ? (profile.serialReceiveIdleTimeoutMs ?? 5000) : 5000,
    serialWriteTimeoutMs: profile.type === 'serial' ? (profile.serialWriteTimeoutMs ?? 30000) : 30000,
    serialTransferMaxFileBytes:
      profile.type === 'serial'
        ? (profile.serialTransferMaxFileBytes ?? 4 * 1024 * 1024 * 1024)
        : 4 * 1024 * 1024 * 1024,
    serialTransferMaxBatchBytes:
      profile.type === 'serial'
        ? (profile.serialTransferMaxBatchBytes ?? 16 * 1024 * 1024 * 1024)
        : 16 * 1024 * 1024 * 1024,
    serialTransferMaxFiles: profile.type === 'serial' ? (profile.serialTransferMaxFiles ?? 128) : 128,
    rs485Mode: profile.type === 'serial' ? (profile.rs485Mode ?? 'none') : 'none',
    rs485RtsOnSend: profile.type === 'serial' ? (profile.rs485RtsOnSend ?? true) : true,
    rs485DelayRtsBeforeSendMs: profile.type === 'serial' ? (profile.rs485DelayRtsBeforeSendMs ?? 0) : 0,
    rs485DelayRtsAfterSendMs: profile.type === 'serial' ? (profile.rs485DelayRtsAfterSendMs ?? 0) : 0,
    sessionLogIncludeInput: profile.type === 'serial' ? (profile.sessionLogIncludeInput ?? false) : false,
    sessionLogTimestamps: profile.type === 'serial' ? (profile.sessionLogTimestamps ?? false) : false,
    sessionLogRaw: profile.type === 'serial' ? (profile.sessionLogRaw ?? false) : false
  }
}
