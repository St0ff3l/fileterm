import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { FormDialogBody } from '../../components/common/dialog/form-dialog-body'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { useCallback, useEffect, useMemo, useRef, useState, type FormEvent } from 'react'
import type {
  ConnectionFormMode,
  CreateProfileInput,
  ResourceMonitoringMetric,
  SerialPortInfo,
  SshConnectionDefaults,
  SshProfile
} from '@fileterm/core'
import { t } from '../../i18n'
import { matchesTestedForm } from '../../hooks/connection-host-trust'
import { getSshRoutingMode, hasIncompleteSshJumpRoute, resolveSshJumpRoute } from '../../app/ssh-jump-route'
import { isUsedAsJumpHost } from '../../app/ssh-network-interface'
import './connection-modal.css'
import { useSelectionIndicator } from '../common/use-selection-indicator'
import { CloseButton } from '../common/close-button'
import { FeedbackBubbleItem } from '../../components/common/feedback-bubble/feedback-bubble'
import { FeedbackText } from '../common/feedback-text'
import { StableButtonContent } from '../common/stable-button-content'
import { waitForMinimumBusyDuration } from '../common/operation-timing'
import { ConnectionNetworkSection } from './connection-network-section'
import { ConnectionFilePaneSection } from './connection-file-pane-section'
import { ConnectionReliabilitySection } from './connection-reliability-section'
import { ConnectionSessionLogSection } from './connection-session-log-section'
import { collectKnownConnectionTags } from '../../app/device-role'
import { ConnectionSshAdvancedSection } from './connection-ssh-advanced-section'
import { ConnectionTransferAdvancedSection } from './connection-transfer-advanced-section'
import { ConnectionSshSection } from './connection-ssh-section'
import { ConnectionRdpAdvancedSection } from './connection-desktop-section'
import { ConnectionTerminalSection } from './connection-terminal-section'
import {
  isValidFtpCertificateFingerprint,
  svnProfileInput,
  type SshConnectionSettingKey
} from './connection-modal-utils'

const CONNECTION_TEST_RETRY_COOLDOWN_MS = 5000

export function ConnectionModal({
  errorMessage,
  groupOptions,
  connectionDefaults,
  fallbackResourceMonitoringMetrics,
  fallbackResourceMonitoringMetricOrder,
  defaultTransferSidebarCollapsedByDefault,
  isSubmitting = false,
  mode,
  form,
  hasSavedPassword = false,
  hasSavedOtpSecret = false,
  hasSavedSudoPassword = false,
  hasSavedSuPassword = false,
  setForm,
  onClearHostFingerprint,
  onTestConnection,
  onSubmit,
  onClose,
  standalone = false,
  profiles = [],
  editingProfileId = null
}: {
  errorMessage: string | null
  groupOptions: string[]
  connectionDefaults: SshConnectionDefaults
  /** Values shown when the profile has no per-connection sidebar metrics yet. */
  fallbackResourceMonitoringMetrics?: ResourceMonitoringMetric[]
  fallbackResourceMonitoringMetricOrder?: ResourceMonitoringMetric[]
  defaultTransferSidebarCollapsedByDefault: boolean
  isSubmitting?: boolean
  mode: ConnectionFormMode
  form: CreateProfileInput
  hasSavedPassword?: boolean
  hasSavedOtpSecret?: boolean
  hasSavedSudoPassword?: boolean
  hasSavedSuPassword?: boolean
  setForm(value: CreateProfileInput | ((prev: CreateProfileInput) => CreateProfileInput)): void
  onClearHostFingerprint?(): void
  onTestConnection(omitSaved?: boolean): Promise<boolean>
  onSubmit(event: FormEvent<HTMLFormElement>, createAdditional?: boolean): void | Promise<boolean | void>
  onClose(): void
  standalone?: boolean
  profiles?: import('@fileterm/core').ConnectionProfile[]
  editingProfileId?: string | null
}) {
  const [section, setSection] = useState<
    'ssh' | 'files' | 'network' | 'terminal' | 'advanced' | 'reliability' | 'session-log'
  >('ssh')
  const [protocolDrafts] = useState(() => new Map<string, CreateProfileInput>())
  const tagSuggestions = useMemo(() => collectKnownConnectionTags(profiles), [profiles])
  const editingType = editingProfileId ? profiles.find((profile) => profile.id === editingProfileId)?.type : undefined
  const createAdditional = Boolean(editingType && form.type !== editingType)
  const svnCredentialsChanged =
    form.type === 'svn' &&
    profiles.some(
      (profile) =>
        profile.id === (editingProfileId ?? form.copyPasswordFromProfileId) &&
        profile.type === 'svn' &&
        profile.hasSavedPassword &&
        (profile.remotePath !== svnProfileInput(form)?.remotePath || profile.username !== form.username.trim())
    )
  const usesSavedCredentials = !createAdditional && !svnCredentialsChanged
  const hasCopiedPassword =
    Boolean(form.copyPasswordFromProfileId) &&
    profiles.some(
      (profile) =>
        profile.id === form.copyPasswordFromProfileId && profile.type === form.type && profile.hasSavedPassword
    )
  const [isSelectingSessionLogDirectory, setIsSelectingSessionLogDirectory] = useState(false)
  const [serialPorts, setSerialPorts] = useState<SerialPortInfo[]>([])
  const [isLoadingSerialPorts, setIsLoadingSerialPorts] = useState(false)
  const [serialPortLoadError, setSerialPortLoadError] = useState<string | null>(null)
  const [serialValidationError, setSerialValidationError] = useState<string | null>(null)
  const [dismissedError, setDismissedError] = useState<string | null>(null)
  const [isTestingConnection, setIsTestingConnection] = useState(false)
  const [isTestRetryCoolingDown, setIsTestRetryCoolingDown] = useState(false)
  const [saveConfirmation, setSaveConfirmation] = useState<number | null>(null)
  const [testedForm, setTestedForm] = useState<CreateProfileInput | null>(null)
  const routingMode = getSshRoutingMode(form)
  const serialPortRefreshInFlightRef = useRef<number | null>(null)
  const serialPortScanSequenceRef = useRef(0)
  const serialPortVersionRef = useRef(0)
  const graphical = form.type === 'rdp' || form.type === 'vnc'
  const supportsNetwork =
    graphical || form.type === 'ssh' || form.type === 'sftp' || form.type === 'telnet' || form.type === 'ftp'
  const supportsFilePaneMode =
    form.type === 'ftp' || form.type === 'sftp' || (form.type === 'ssh' && form.deviceMode !== 'network-device')
  const supportsTerminal = form.type === 'ssh' || form.type === 'telnet' || form.type === 'serial'
  const supportsSessionLogs = supportsTerminal
  const supportsAdvanced = form.type === 'ssh' || form.type === 'ftp' || form.type === 'sftp' || form.type === 'rdp'
  const supportsReliability =
    form.type === 'ssh' || form.type === 'sftp' || form.type === 'telnet' || form.type === 'ftp'
  const isNetworkDevice = form.type === 'ssh' && form.deviceMode === 'network-device'
  const showsNetworkDeviceVendor = form.type === 'ssh' && (isNetworkDevice || form.deviceMode === 'auto')
  const platform = window.fileterm?.platform
  const isMacOs = platform === 'darwin'
  const supportsBuiltInRs485 = ['linux', 'darwin'].includes(platform ?? '') && form.flowControl !== 'hardware'
  const supportsExtendedParity = ['linux', 'win32'].includes(platform ?? '') || (isMacOs && form.dataBits === 7)
  const jumpRoute = resolveSshJumpRoute({ ...form, id: editingProfileId ?? undefined }, profiles)
  const jumpHosts = useMemo(
    () =>
      profiles.filter((profile): profile is SshProfile => profile.type === 'ssh' && profile.id !== editingProfileId),
    [profiles, editingProfileId]
  )
  const jumpRouteErrors = {
    cycle: t.sshJumpRouteCycle,
    missing: t.sshJumpRouteMissing,
    type: t.sshJumpRouteType,
    'too-long': t.sshJumpRouteTooLong,
    'proxy-conflict': t.sshJumpRouteProxyConflict,
    'interface-conflict': t.sshInterfaceJumpConflict
  }
  const jumpHostSelectionIncomplete = routingMode === 'jump' && hasIncompleteSshJumpRoute(form)
  const jumpRouteError = jumpHostSelectionIncomplete
    ? t.jumpHostSelectionRequired
    : jumpRoute.error
      ? jumpRouteErrors[jumpRoute.error]
      : null
  const serialDevicePathPlaceholder =
    platform === 'darwin'
      ? '/dev/cu.usbserial / /dev/tty.usbserial'
      : platform === 'win32'
        ? 'COM3 / COM4'
        : platform === 'linux'
          ? '/dev/ttyUSB0 / /dev/ttyACM0'
          : 'COM3 / /dev/ttyUSB0 / /dev/cu.usbserial'

  const connectionTestSucceeded = matchesTestedForm(testedForm, form)
  useEffect(() => {
    if (testedForm && testedForm !== form) setTestedForm(connectionTestSucceeded ? form : null)
  }, [connectionTestSucceeded, form, testedForm])

  useEffect(() => {
    if (
      (section === 'network' && !supportsNetwork) ||
      (section === 'files' && !supportsFilePaneMode) ||
      (section === 'terminal' && !supportsTerminal) ||
      (section === 'advanced' && !supportsAdvanced) ||
      (section === 'reliability' && !supportsReliability) ||
      (section === 'session-log' && !supportsSessionLogs)
    ) {
      setSection('ssh')
    }
  }, [
    section,
    supportsFilePaneMode,
    supportsNetwork,
    supportsTerminal,
    supportsAdvanced,
    supportsReliability,
    supportsSessionLogs
  ])

  const connectionTabTitle =
    graphical || form.type === 'svn'
      ? form.type.toUpperCase()
      : form.type === 'sftp'
        ? 'SFTP'
        : form.type === 'ftp'
          ? t.ftpConnection
          : form.type === 'telnet'
            ? t.telnetConnection
            : form.type === 'serial'
              ? t.serialConnection
              : t.sshConnection

  const isFormBusy = isSubmitting || isTestingConnection
  const isTestBusy = isFormBusy || isTestRetryCoolingDown

  const connectionTestFeedback = serialValidationError
    ? {
        message: serialValidationError,
        tone: 'error' as const
      }
    : errorMessage
      ? {
          message:
            form.type === 'svn' && /E170001:.*Password incorrect/i.test(errorMessage)
              ? t.svnPasswordRejected
              : errorMessage,
          tone: 'error' as const
        }
      : connectionTestSucceeded
        ? {
            message: graphical
              ? t.desktopConnectionTestSuccess
              : form.type === 'ssh'
                ? t.sshAuthenticationTestSuccess
                : t.connectionTestSuccess,
            tone: 'success' as const
          }
        : null

  const handleTestConnection = async () => {
    setDismissedError(null)
    if (form.type === 'ssh' && (jumpRouteError || (routingMode === 'jump' && !jumpRoute.jumpHosts.length))) {
      setSection('network')
      setSerialValidationError(jumpRouteError ?? t.selectJumpHost)
      return
    }
    if (isTestBusy) {
      return
    }

    setIsTestingConnection(true)
    setTestedForm(null)
    setSerialValidationError(null)
    try {
      if (await onTestConnection(!usesSavedCredentials)) setTestedForm(form)
    } finally {
      setIsTestingConnection(false)
      setIsTestRetryCoolingDown(true)
    }
  }

  useEffect(() => {
    if (!isTestRetryCoolingDown) {
      return
    }

    const timeoutId = window.setTimeout(() => setIsTestRetryCoolingDown(false), CONNECTION_TEST_RETRY_COOLDOWN_MS)
    return () => window.clearTimeout(timeoutId)
  }, [isTestRetryCoolingDown])

  const setSshConnectionSetting = <K extends SshConnectionSettingKey>(key: K, value: SshConnectionDefaults[K]) => {
    setForm((previous) => ({ ...previous, [key]: value }))
  }

  const intervalSettingOptions = [
    { value: '1', label: t.resourceMonitoringEverySecond },
    { value: '5', label: t.resourceMonitoringEvery5Seconds },
    { value: '15', label: t.resourceMonitoringEvery15Seconds },
    { value: '30', label: t.resourceMonitoringEvery30Seconds },
    { value: '60', label: t.resourceMonitoringEvery60Seconds }
  ]

  const refreshSerialPorts = useCallback(async () => {
    const desktopApi = window.fileterm
    if (!desktopApi || form.type !== 'serial' || serialPortRefreshInFlightRef.current !== null) {
      return
    }

    const request = ++serialPortScanSequenceRef.current
    const version = serialPortVersionRef.current
    serialPortRefreshInFlightRef.current = request
    const refreshStartedAt = performance.now()
    setIsLoadingSerialPorts(true)
    setSerialPortLoadError(null)
    try {
      const ports = await desktopApi.listSerialPorts()
      if (serialPortVersionRef.current === version) {
        setSerialPorts(
          [...ports].sort((left, right) => left.portName.localeCompare(right.portName, undefined, { numeric: true }))
        )
      }
    } catch (error) {
      if (serialPortVersionRef.current === version) {
        setSerialPortLoadError(error instanceof Error ? error.message : String(error))
      }
    } finally {
      await waitForMinimumBusyDuration(refreshStartedAt)
      if (serialPortRefreshInFlightRef.current === request) {
        serialPortRefreshInFlightRef.current = null
        setIsLoadingSerialPorts(false)
      }
    }
  }, [form.type])

  useEffect(() => {
    if (form.type !== 'serial') {
      setSerialPorts([])
      setSerialPortLoadError(null)
      setIsLoadingSerialPorts(false)
      return
    }
    let active = true
    const stopWatching = window.fileterm?.onSerialPortsChanged((ports) => {
      if (!active) return
      serialPortVersionRef.current += 1
      setSerialPorts(
        [...ports].sort((left, right) => left.portName.localeCompare(right.portName, undefined, { numeric: true }))
      )
      setSerialPortLoadError(null)
    })
    void refreshSerialPorts()
    const timer = window.setInterval(() => void refreshSerialPorts(), 3000)
    return () => {
      active = false
      serialPortVersionRef.current += 1
      serialPortRefreshInFlightRef.current = null
      stopWatching?.()
      window.clearInterval(timer)
    }
  }, [form.type, refreshSerialPorts])

  const serialPortOptions = serialPorts.map((port) => {
    const identity = [port.product, port.manufacturer].filter(Boolean).join(' · ')
    return {
      value: port.portName,
      label: identity ? `${port.portName} — ${identity}` : port.portName
    }
  })

  useEffect(() => {
    if (saveConfirmation === null) return
    const timeout = window.setTimeout(() => setSaveConfirmation(null), 2500)
    return () => window.clearTimeout(timeout)
  }, [saveConfirmation])

  const handleSubmit = async (event: FormEvent<HTMLFormElement>) => {
    setDismissedError(null)
    if (isFormBusy) {
      event.preventDefault()
      return
    }
    if (form.type === 'ssh' && (jumpRouteError || (routingMode === 'jump' && !jumpRoute.jumpHosts.length))) {
      event.preventDefault()
      setSection('network')
      setSerialValidationError(jumpRouteError ?? t.selectJumpHost)
      return
    }
    if (form.type === 'ftp' && form.securityMode === 'implicit' && form.proxy?.type && form.proxy.type !== 'none') {
      event.preventDefault()
      setSection('network')
      setSerialValidationError(t.ftpImplicitProxyUnsupported)
      return
    }
    if (
      form.type === 'ftp' &&
      form.securityMode !== 'none' &&
      form.certificateFingerprint?.trim() &&
      !isValidFtpCertificateFingerprint(form.certificateFingerprint)
    ) {
      event.preventDefault()
      setSection('ssh')
      setSerialValidationError(t.ftpCertificateFingerprintInvalid)
      return
    }
    if (form.type === 'serial') {
      if (form.parity === 'mark' || form.parity === 'space') {
        if (!supportsExtendedParity) {
          event.preventDefault()
          setSection('ssh')
          setSerialValidationError(isMacOs ? t.serialParityMacRequirement : t.serialParityUnsupported)
          return
        }
      }
      if (form.rs485Mode === 'half-duplex' && form.flowControl === 'hardware') {
        event.preventDefault()
        setSection('ssh')
        setSerialValidationError(t.serialRs485FlowConflict)
        return
      }
      if (form.rs485Mode === 'half-duplex' && !supportsBuiltInRs485) {
        event.preventDefault()
        setSection('ssh')
        setSerialValidationError(t.serialRs485Unsupported)
        return
      }
    }
    setSerialValidationError(null)
    setSaveConfirmation(null)
    if (await onSubmit(event, createAdditional)) {
      protocolDrafts.clear()
      setSaveConfirmation(Date.now())
    }
  }

  const chooseSessionLogDirectory = async () => {
    const desktopApi = window.fileterm
    if (!desktopApi || isSelectingSessionLogDirectory) {
      return
    }

    setIsSelectingSessionLogDirectory(true)
    try {
      const directory = await desktopApi.selectLocalDirectory(form.sessionLogDirectory || undefined)
      if (directory) {
        setForm((previous) => ({ ...previous, sessionLogDirectory: directory }))
      }
    } finally {
      setIsSelectingSessionLogDirectory(false)
    }
  }

  const { rootRef: navigationRef, indicatorRef } = useSelectionIndicator<HTMLElement>(
    section,
    ':scope > button.active',
    `${form.type}:${form.deviceMode}`
  )

  const content = (
    <div className={`modal-card ssh-modal ${standalone ? 'standalone' : ''}`}>
      <div className="connection-manager-header" data-tauri-drag-region={standalone ? 'deep' : undefined}>
        <span className="connection-manager-title">
          <MaterialIcon name="settings_ethernet" className="material-symbols-outlined" />
          <span>{mode === 'edit' && !createAdditional ? t.editConnection : t.newConnection}</span>
        </span>
        <div className="connection-manager-header-actions">
          <CloseButton inert={isFormBusy} onClick={onClose} />
        </div>
      </div>
      <div className="ssh-modal-body">
        <aside ref={navigationRef} className="ssh-modal-nav">
          <span ref={indicatorRef} className="selection-indicator" aria-hidden="true" />
          <button className={section === 'ssh' ? 'active' : ''} type="button" onClick={() => setSection('ssh')}>
            <AlignedLabel alignTo="button">{connectionTabTitle}</AlignedLabel>
          </button>
          {supportsAdvanced ? (
            <button
              className={section === 'advanced' ? 'active' : ''}
              type="button"
              onClick={() => setSection('advanced')}
            >
              <AlignedLabel alignTo="button">{t.advancedSettings}</AlignedLabel>
            </button>
          ) : null}
          {supportsFilePaneMode ? (
            <button className={section === 'files' ? 'active' : ''} type="button" onClick={() => setSection('files')}>
              <AlignedLabel alignTo="button">{t.filePaneSettings}</AlignedLabel>
            </button>
          ) : null}
          {supportsNetwork ? (
            <button
              className={section === 'network' ? 'active' : ''}
              type="button"
              onClick={() => setSection('network')}
            >
              <AlignedLabel alignTo="button">{t.networkAndProxy}</AlignedLabel>
            </button>
          ) : null}
          {supportsTerminal ? (
            <button
              className={section === 'terminal' ? 'active' : ''}
              type="button"
              onClick={() => setSection('terminal')}
            >
              <AlignedLabel alignTo="button">{t.terminal}</AlignedLabel>
            </button>
          ) : null}
          {supportsReliability ? (
            <button
              className={section === 'reliability' ? 'active' : ''}
              type="button"
              onClick={() => setSection('reliability')}
            >
              <AlignedLabel alignTo="button">{t.reliability}</AlignedLabel>
            </button>
          ) : null}
          {supportsSessionLogs ? (
            <button
              className={section === 'session-log' ? 'active' : ''}
              type="button"
              onClick={() => setSection('session-log')}
            >
              <AlignedLabel alignTo="button">{t.sessionLogs}</AlignedLabel>
            </button>
          ) : null}
        </aside>
        <form aria-busy={isFormBusy} className="ssh-form-shell" onSubmit={handleSubmit}>
          <fieldset
            className="connection-form-submit-lock"
            style={{ border: 0, display: 'contents', margin: 0, padding: 0 }}
          >
            <FormDialogBody>
              <div key={section} className="connection-section-transition" inert={isFormBusy}>
                {section === 'ssh' ? (
                  <ConnectionSshSection
                    connectionDefaults={connectionDefaults}
                    form={form}
                    groupOptions={groupOptions}
                    tagSuggestions={tagSuggestions}
                    hasSavedPassword={usesSavedCredentials && (hasSavedPassword || hasCopiedPassword)}
                    hasSavedOtpSecret={usesSavedCredentials && hasSavedOtpSecret}
                    hasSavedSuPassword={usesSavedCredentials && hasSavedSuPassword}
                    hasSavedSudoPassword={usesSavedCredentials && hasSavedSudoPassword}
                    isMacOs={isMacOs}
                    isLoadingSerialPorts={isLoadingSerialPorts}
                    isNetworkDevice={isNetworkDevice}
                    mode={createAdditional ? 'create' : mode}
                    editingType={editingType}
                    protocolDrafts={protocolDrafts}
                    onClearHostFingerprint={onClearHostFingerprint}
                    refreshSerialPorts={refreshSerialPorts}
                    serialDevicePathPlaceholder={serialDevicePathPlaceholder}
                    serialPortLoadError={serialPortLoadError}
                    serialPortOptions={serialPortOptions}
                    serialPorts={serialPorts}
                    setForm={setForm}
                    showsNetworkDeviceVendor={showsNetworkDeviceVendor}
                    supportsBuiltInRs485={supportsBuiltInRs485}
                    supportsExtendedParity={supportsExtendedParity}
                  />
                ) : null}
                {section === 'ssh' && svnCredentialsChanged && !form.password && (
                  <p className="ssh-field-hint" role="status">
                    {t.svnCredentialsChanged}
                  </p>
                )}
                {section === 'files' && supportsFilePaneMode ? (
                  <ConnectionFilePaneSection form={form} setForm={setForm} />
                ) : null}
                {section === 'network' && supportsNetwork ? (
                  <ConnectionNetworkSection
                    form={form}
                    profileId={editingProfileId}
                    profiles={profiles}
                    jumpHosts={jumpHosts}
                    jumpRoute={jumpRoute.jumpHosts}
                    routeError={jumpRouteError}
                    routingMode={routingMode}
                    setForm={setForm}
                    usedAsJumpHost={isUsedAsJumpHost(editingProfileId ?? null, profiles)}
                  />
                ) : null}
                {section === 'terminal' && supportsTerminal ? (
                  <ConnectionTerminalSection form={form} setForm={setForm} />
                ) : null}
                {section === 'advanced' && form.type === 'rdp' ? (
                  <ConnectionRdpAdvancedSection form={form} setForm={setForm} />
                ) : null}
                {section === 'advanced' && form.type === 'ssh' ? (
                  <ConnectionSshAdvancedSection
                    connectionDefaults={connectionDefaults}
                    fallbackResourceMonitoringMetrics={fallbackResourceMonitoringMetrics}
                    fallbackResourceMonitoringMetricOrder={fallbackResourceMonitoringMetricOrder}
                    form={form}
                    intervalSettingOptions={intervalSettingOptions}
                    isNetworkDevice={isNetworkDevice}
                    setForm={setForm}
                    setSshConnectionSetting={setSshConnectionSetting}
                  />
                ) : null}
                {section === 'advanced' && (form.type === 'ftp' || form.type === 'sftp') ? (
                  <ConnectionTransferAdvancedSection
                    defaultTransferSidebarCollapsedByDefault={defaultTransferSidebarCollapsedByDefault}
                    form={form}
                    setForm={setForm}
                  />
                ) : null}
                {section === 'reliability' && supportsReliability ? (
                  <ConnectionReliabilitySection
                    connectionDefaults={connectionDefaults}
                    form={form}
                    setForm={setForm}
                    setSshConnectionSetting={setSshConnectionSetting}
                  />
                ) : null}
                {section === 'session-log' && supportsSessionLogs ? (
                  <ConnectionSessionLogSection
                    chooseSessionLogDirectory={chooseSessionLogDirectory}
                    form={form}
                    isSelectingSessionLogDirectory={isSelectingSessionLogDirectory}
                    setForm={setForm}
                  />
                ) : null}
              </div>
            </FormDialogBody>
            <div className="form-actions ssh-actions">
              {saveConfirmation !== null ? (
                <FeedbackText className="connection-test-feedback" message={t.connectionSaved} tone="success" />
              ) : connectionTestFeedback?.tone === 'error' ? (
                !isFormBusy &&
                dismissedError !== connectionTestFeedback.message && (
                  <div className="connection-error-bubble">
                    <FeedbackBubbleItem
                      key={connectionTestFeedback.message}
                      notice={{
                        ...connectionTestFeedback,
                        duration: 10000,
                        onClose: () => setDismissedError(connectionTestFeedback.message)
                      }}
                    />
                  </div>
                )
              ) : connectionTestFeedback ? (
                <FeedbackText
                  className="connection-test-feedback"
                  message={connectionTestFeedback.message}
                  tone={connectionTestFeedback.tone}
                />
              ) : null}
              <button className="flat-button" inert={isFormBusy} onClick={onClose} type="button">
                <AlignedLabel alignTo="button">{t.cancel}</AlignedLabel>
              </button>
              <button
                aria-busy={isTestingConnection}
                className="flat-button"
                disabled={isTestingConnection || isTestRetryCoolingDown}
                inert={isSubmitting}
                onClick={() => {
                  void handleTestConnection()
                }}
                type="button"
              >
                <StableButtonContent busy={isTestingConnection} label={t.test} />
              </button>
              <button
                aria-busy={isSubmitting}
                className="primary-button"
                disabled={isSubmitting}
                inert={isTestingConnection}
                type="submit"
              >
                <StableButtonContent busy={isSubmitting} label={createAdditional ? t.saveAsNewConnection : t.save} />
              </button>
            </div>
          </fieldset>
        </form>
      </div>
    </div>
  )

  if (standalone) {
    return <div className="connection-form-window">{content}</div>
  }

  return <div className="modal-backdrop">{content}</div>
}
