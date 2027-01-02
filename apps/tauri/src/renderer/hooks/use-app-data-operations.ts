import { useRef, type Dispatch, type FormEvent, type SetStateAction } from 'react'
import type {
  CommandExecutionOptions,
  ConnectionProfile,
  CreateProfileInput,
  FilePaneMode,
  FileTermDesktopApi,
  WorkspaceSnapshot,
  WorkspaceTab
} from '@fileterm/core'
import { normalizeConnectionHost, validateConnectionHost } from '@fileterm/shared'
import { settledResultsError } from '../app/app-utils'
import type { ErrorDetails } from '../app/app-error-utils'
import { t } from '../i18n'
import { svnProfileInput } from '../features/connections/connection-modal-utils'
import { resolveSelectedTabIds, type SendScope, type SessionSendTarget } from '../features/common/session-send-targets'
import { useWorkspaceDataOps } from './use-workspace-data-ops'

type ErrorFormatter = (scope: string, error: unknown, details?: ErrorDetails) => string
type ErrorReporter = (scope: string, error: unknown, details?: ErrorDetails) => void

export type AppDataOperationsOptions = {
  desktopApi?: FileTermDesktopApi
  isCommandFormWindow: boolean
  form: CreateProfileInput
  setFormError: Dispatch<SetStateAction<string | null>>
  editingProfileId: string | null
  isBusy: boolean
  setIsBusy(value: boolean): void
  applySnapshot(snapshot: WorkspaceSnapshot): void
  closeCurrentWindow(): void
  onProfileSaved(profile: ConnectionProfile): void
  setError: Dispatch<SetStateAction<string | null>>
  formatError: ErrorFormatter
  onError: ErrorReporter
  waitForSshInteractionListener(): Promise<void>
  beginConnectionTest(): string
  endConnectionTest(testId: string): Promise<boolean>
  activePaneTab: WorkspaceTab | null
  sessions: WorkspaceSnapshot['sessions']
  sessionSendTargets: SessionSendTarget[]
}

function reportFormError(
  setter: Dispatch<SetStateAction<string | null>>,
  formatError: ErrorFormatter,
  scope: string,
  error: unknown
) {
  console.error(`[FileTerm] ${scope}`, error)
  setter(formatError(scope, error))
}

export function useAppDataOperations({
  desktopApi,
  isCommandFormWindow,
  form,
  setFormError,
  editingProfileId,
  isBusy,
  setIsBusy,
  applySnapshot,
  closeCurrentWindow,
  onProfileSaved,
  setError,
  formatError,
  onError,
  waitForSshInteractionListener,
  beginConnectionTest,
  endConnectionTest,
  activePaneTab,
  sessions,
  sessionSendTargets
}: AppDataOperationsOptions) {
  const profileSaveInFlightRef = useRef(false)
  const profileTestInFlightRef = useRef(false)

  const {
    saveCommandTemplate,
    createCommandFolder,
    updateCommandFolder,
    updateCommandOrder,
    deleteCommandFolder,
    deleteCommandTemplate,
    createConnectionFolder,
    updateConnectionFolder,
    deleteConnectionFolder,
    updateConnectionOrder
  } = useWorkspaceDataOps({
    desktopApi: desktopApi ?? null,
    isCommandFormWindow,
    onApplySnapshot: applySnapshot,
    onBusyChange: setIsBusy,
    onError,
    onCloseCurrentWindow: closeCurrentWindow
  })

  const buildProfilePayload = (requireSaveFields: boolean): CreateProfileInput | null => {
    const normalizedHost = normalizeConnectionHost(form.host)
    const requiresHost = form.type !== 'serial' && form.type !== 'svn'
    const requiresRemotePath =
      form.type === 'ftp' || form.type === 'sftp' || (form.type === 'ssh' && form.deviceMode !== 'network-device')

    if (requiresHost && !normalizedHost) {
      setFormError(t.connectionHostRequired)
      return null
    }
    if (form.type === 'serial' && !form.devicePath?.trim()) {
      setFormError(t.serialDevicePathRequired)
      return null
    }
    if (form.type === 'serial' && form.baudRate !== undefined) {
      if (!Number.isInteger(form.baudRate) || form.baudRate <= 0 || form.baudRate > 0xffffffff) {
        setFormError(form.baudRate <= 0 ? t.serialBaudInvalid : t.serialBaudOutOfRange)
        return null
      }
    }
    if (requireSaveFields && (!form.name || !form.group)) {
      setFormError(t.connectionNameAndGroupRequired)
      return null
    }
    if (form.type === 'svn') {
      const payload = svnProfileInput(form)
      if (!payload) setFormError(t.svnRepositoryUrlInvalid)
      return payload
    }
    if (requireSaveFields && requiresRemotePath && !form.remotePath) {
      setFormError(t.connectionRemotePathRequired)
      return null
    }
    if (requiresHost && !validateConnectionHost(normalizedHost).valid) {
      setFormError(t.invalidHost)
      return null
    }
    if (
      (form.type === 'ssh' || form.type === 'sftp') &&
      form.authType === 'privateKey' &&
      !form.privateKeyId &&
      !form.privateKeyPath
    ) {
      setFormError(t.missingPrivateKeyPath)
      return null
    }

    const defaultPort =
      form.type === 'ftp'
        ? 21
        : form.type === 'telnet'
          ? 23
          : form.type === 'serial'
            ? 0
            : form.type === 'rdp'
              ? 3389
              : form.type === 'vnc'
                ? 5900
                : 22
    const sshRouteRule =
      !editingProfileId &&
      form.type === 'ssh' &&
      form.authType !== 'sshConfig' &&
      !(form.jumpProfileIds?.length || form.jumpProfileId)
        ? form.sshRouteRule
        : undefined
    return {
      ...form,
      sshRouteRule,
      sshNetworkInterface: sshRouteRule ? null : (form.sshNetworkInterface ?? null),
      ...(sshRouteRule ? { proxy: undefined, proxyProfileId: undefined, proxyPassword: undefined } : {}),
      host: normalizedHost,
      port: Number(form.port) || defaultPort,
      ...(form.type === 'sftp'
        ? {
            enableExecChannel: false,
            enableResourceMonitoring: false,
            sftpEnabled: true,
            sessionLogEnabled: false,
            jumpProfileId: undefined,
            jumpProfileIds: [],
            tunnelProfileId: undefined,
            forwards: []
          }
        : {})
    }
  }

  const handleSaveProfile = async (event: FormEvent<HTMLFormElement>, createAdditional = false) => {
    event.preventDefault()
    if (isBusy || profileSaveInFlightRef.current) return
    const payload = buildProfilePayload(true)
    if (!payload) return
    if (!desktopApi) {
      setFormError(t.desktopOnlyCreate)
      return
    }

    try {
      profileSaveInFlightRef.current = true
      setIsBusy(true)
      const result =
        editingProfileId && !createAdditional
          ? await desktopApi.updateProfile(editingProfileId, payload)
          : await desktopApi.createProfile(payload)
      const savedId = 'createdProfileId' in result ? result.createdProfileId : editingProfileId
      applySnapshot(result)
      const profile = result.profiles.find((item) => item.id === savedId)
      if (profile) onProfileSaved(profile)
      setFormError(null)
      return true
    } catch (error) {
      reportFormError(setFormError, formatError, '保存连接', error)
      return false
    } finally {
      profileSaveInFlightRef.current = false
      setIsBusy(false)
    }
  }

  const handleTestConnection = async (omitSaved = false): Promise<boolean> => {
    if (isBusy || profileTestInFlightRef.current) return false
    const payload = buildProfilePayload(false)
    if (!payload) return false
    if (!desktopApi) {
      setFormError(t.desktopOnlyCreate)
      return false
    }

    let testId: string | undefined
    try {
      profileTestInFlightRef.current = true
      setIsBusy(true)
      // Wait until the standalone form has registered its SSH interaction
      // listener so a first-time host-key prompt cannot be emitted into void.
      await waitForSshInteractionListener()
      testId = beginConnectionTest()
      await desktopApi.testConnection(payload, omitSaved ? undefined : (editingProfileId ?? undefined), testId)
      const confirmed = await endConnectionTest(testId)
      testId = undefined
      if (!confirmed) throw new Error(t.connectionTestConfirmationTimeout)
      setFormError(null)
      return true
    } catch (error) {
      reportFormError(setFormError, formatError, '测试连接', error)
      return false
    } finally {
      if (testId) await endConnectionTest(testId)
      profileTestInFlightRef.current = false
      setIsBusy(false)
    }
  }

  const handleDeleteProfile = async (profileId: string) => {
    if (!desktopApi) {
      setError(t.desktopOnlyDelete)
      return false
    }
    try {
      setIsBusy(true)
      applySnapshot(await desktopApi.deleteProfile(profileId))
      return true
    } catch (error) {
      onError('删除连接', error)
      return false
    } finally {
      setIsBusy(false)
    }
  }

  const handleClearHostFingerprint = async (profile: ConnectionProfile) => {
    if (!desktopApi || profile.type !== 'ssh') return
    try {
      setIsBusy(true)
      applySnapshot(await desktopApi.clearTrustedHostFingerprint(profile.id))
      setError(null)
    } catch (error) {
      onError('清除主机指纹', error)
    } finally {
      setIsBusy(false)
    }
  }

  const setProfileFilePaneMode = async (profileId: string, mode: FilePaneMode) => {
    if (!desktopApi) throw new Error('Desktop API is unavailable')
    applySnapshot(await desktopApi.setProfileFilePaneMode(profileId, mode))
  }

  const executeCommandTemplate = async (
    commandId: string,
    args: string[],
    options: CommandExecutionOptions,
    scope: SendScope,
    selectedTabIds: string[]
  ) => {
    if (!desktopApi) return
    try {
      setIsBusy(true)
      const targetIds = resolveSelectedTabIds(scope, activePaneTab, selectedTabIds, sessionSendTargets)
      // Only broadcasts use visible tabs. The current pane can be a hidden split leaf.
      // Keep command dispatch independent: one slow or failed tab must not
      // prevent the remaining selected sessions from receiving the command.
      if (!targetIds.length) throw new Error(t.commandNoAvailableTargets)
      const results = await Promise.allSettled(
        Array.from(new Set(targetIds), (id) => {
          const session = sessions[id]
          if (!session?.connected || !session.aiSessionRevision) {
            return Promise.reject(new Error(t.commandNoAvailableTargets))
          }
          return desktopApi.executeCommandTemplate(id, commandId, args, {
            ...options,
            sessionRevision: session.aiSessionRevision
          })
        })
      )
      const failure = settledResultsError('执行命令模板', results)
      if (failure) throw failure
    } catch (error) {
      onError('执行命令模板', error)
    } finally {
      setIsBusy(false)
    }
  }

  const openLogsDirectory = () => {
    if (!desktopApi) {
      setError(t.desktopOnlyOpenLogs)
      return
    }
    void desktopApi.openLogsDirectory().catch((error) => onError(t.openLogsDirectory, error))
  }

  return {
    saveCommandTemplate,
    createCommandFolder,
    updateCommandFolder,
    updateCommandOrder,
    deleteCommandFolder,
    deleteCommandTemplate,
    createConnectionFolder,
    updateConnectionFolder,
    deleteConnectionFolder,
    updateConnectionOrder,
    handleSaveProfile,
    handleTestConnection,
    handleDeleteProfile,
    handleClearHostFingerprint,
    setProfileFilePaneMode,
    executeCommandTemplate,
    openLogsDirectory
  }
}
