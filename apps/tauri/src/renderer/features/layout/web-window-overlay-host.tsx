import './web-window-overlay-host.css'
import { lazy, Suspense, useCallback, useEffect, useRef, useState, type FormEvent, type RefObject } from 'react'
import type { ConnectionProfile, CreateProfileInput, RemoteSystemPlatform } from '@fileterm/core'
import { defaultForm, profileToCopyForm, profileToForm } from '../../app/app-data'
import { isDarkTheme } from '../../app/theme-config'
import { acceptConnectionTestHostTrust, invalidateChangedConnectionHostTrust } from '../../hooks/connection-host-trust'
import { useFileEditor } from '../../hooks/use-file-editor'
import { FileEditorReadError } from '../files/file-editor-read-error'
import { t } from '../../i18n'
import { APP_EVENT, onAppEvent, type WebWindowRequest } from '../../lib/app-events'
import { CloseButton } from '../common/close-button'
import { ConfirmActionDialog } from '../common/confirm-action-dialog'
import { emptyCommandForm } from '../commands/command-editor-modal'
import { CommandFormHost } from '../commands/command-form-host'
import { CommandManagerModal } from '../commands/command-manager-modal'
import { ConnectionFormHost } from '../connections/connection-form-host'
import { ConnectionImportPreviewModal } from '../connections/connection-import-preview-modal'
import { ConnectionManagerModal } from '../connections/connection-manager-modal'
import { ProxyFormHost } from '../proxies/proxy-form-host'
import { TunnelFormHost } from '../tunnels/tunnel-form-host'
import type { AppViewModel } from './app-view-model'

const FileEditorModal = lazy(() =>
  import('../files/file-editor-modal').then((module) => ({
    default: module.FileEditorModal
  }))
)

type OverlayStackEntry = {
  id: number
  request: WebWindowRequest
}

export function WebWindowOverlayHost({ model }: { model: AppViewModel }) {
  const [stack, setStack] = useState<OverlayStackEntry[]>([])
  const nextIdRef = useRef(1)
  const busyEntries = useRef(new Set<number>())
  const topEntry = stack.at(-1) ?? null

  const closeTop = useCallback(() => {
    setStack((current) => current.slice(0, -1))
  }, [])

  const closeAll = useCallback(() => {
    setStack([])
  }, [])

  const closeEntry = useCallback((id: number) => {
    setStack((current) => current.filter((entry) => entry.id !== id))
  }, [])

  useEffect(() => {
    const offOpen = onAppEvent(APP_EVENT.webOpenWindow, (request) => {
      setStack((current) => {
        const existingIndex = current.findIndex(
          (entry) => entry.request.kind === request.kind && request.kind !== 'file-editor'
        )
        if (request.kind === 'connection-manager' || request.kind === 'command-manager') {
          if (existingIndex >= 0) {
            return [
              ...current.slice(0, existingIndex),
              ...current.slice(existingIndex + 1),
              { id: nextIdRef.current++, request }
            ]
          }
        }
        return [...current, { id: nextIdRef.current++, request }]
      })
    })
    const offClose = onAppEvent(APP_EVENT.webCloseWindow, () => {
      closeTop()
    })
    return () => {
      offOpen()
      offClose()
    }
  }, [closeTop])

  useEffect(() => {
    if (!topEntry) return
    const handleKeyDown = (event: KeyboardEvent) => {
      if (event.key === 'Escape' && topEntry.request.kind !== 'file-editor' && !busyEntries.current.has(topEntry.id)) {
        closeTop()
      }
    }
    window.addEventListener('keydown', handleKeyDown)
    return () => window.removeEventListener('keydown', handleKeyDown)
  }, [closeTop, topEntry])

  if (!stack.length) {
    return null
  }

  return (
    <>
      {stack.map((entry, index) => (
        <div
          key={entry.id}
          className="web-overlay-backdrop"
          style={{ zIndex: 80 + index }}
          role="dialog"
          aria-modal="true"
        >
          <div
            className={`web-overlay-frame ${entry.request.kind === 'file-editor' ? 'web-overlay-frame--editor' : ''}`}
          >
            <WebOverlayContent
              model={model}
              request={entry.request}
              entryId={entry.id}
              busyEntries={busyEntries}
              onClose={() => closeEntry(entry.id)}
              onCloseAll={closeAll}
            />
          </div>
        </div>
      ))}
    </>
  )
}

function WebOverlayContent({
  model,
  request,
  entryId,
  busyEntries,
  onClose,
  onCloseAll
}: {
  model: AppViewModel
  request: WebWindowRequest
  entryId: number
  busyEntries: RefObject<Set<number>>
  onClose(): void
  onCloseAll(): void
}) {
  const { shell, workspace: workspaceState, data } = model
  const {
    workspace,
    desktopApi,
    isBusy,
    connectionImportPlan,
    setConnectionImportPlan,
    openConnectionImportPreview,
    commitConnectionJsonPreview,
    reportError,
    applySnapshot
  } = shell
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
    updateConnectionOrder,
    handleDeleteProfile
  } = data

  useEffect(
    () => () => {
      busyEntries.current.delete(entryId)
    },
    [busyEntries, entryId]
  )

  const setEntryBusy = (busy: boolean) => {
    if (busy) busyEntries.current.add(entryId)
    else busyEntries.current.delete(entryId)
  }

  if (request.kind === 'connection-manager') {
    return (
      <>
        <ConnectionManagerModal
          profiles={workspace.profiles}
          folders={workspace.folders || []}
          standalone
          onClose={onClose}
          onCreate={() => void desktopApi?.openConnectionFormWindow('create')}
          onDeleteProfile={handleDeleteProfile}
          onEditProfile={(profile, copy) => desktopApi?.openConnectionFormWindow(copy ? 'create' : 'edit', profile.id)}
          onOpenProfile={(profileId) => {
            onCloseAll()
            void workspaceState.openProfile(profileId)
          }}
          onCreateFolder={createConnectionFolder}
          onDeleteFolder={deleteConnectionFolder}
          onUpdateFolder={updateConnectionFolder}
          onUpdateOrder={updateConnectionOrder}
          onImportConnections={openConnectionImportPreview}
          onExportConnections={() => {
            const exportRequest = desktopApi?.exportConnections('fileterm')
            void exportRequest?.catch((error) => reportError('导出连接', error))
          }}
        />
        {connectionImportPlan ? (
          <ConnectionImportPreviewModal
            plan={connectionImportPlan}
            onClose={() => setConnectionImportPlan()}
            onCommit={commitConnectionJsonPreview}
          />
        ) : null}
      </>
    )
  }

  if (request.kind === 'command-manager') {
    return (
      <CommandManagerModal
        commandFolders={workspace.commandFolders || []}
        commandTemplates={workspace.commandTemplates || []}
        standalone
        onClose={onClose}
        onCreateFolder={createCommandFolder}
        onDeleteFolder={deleteCommandFolder}
        onUpdateFolder={updateCommandFolder}
        onUpdateOrder={updateCommandOrder}
        onCreateCommand={(input) => saveCommandTemplate(null, input)}
        onUpdateCommand={(commandId, input, expected) => saveCommandTemplate(commandId, input, expected)}
        onDeleteCommand={deleteCommandTemplate}
      />
    )
  }

  if (request.kind === 'command-form') {
    return (
      <CommandFormHost
        folders={workspace.commandFolders || []}
        templates={workspace.commandTemplates}
        loaded={shell.hasLoadedInitialSnapshot}
        commandId={request.commandId}
        initialValue={{
          ...emptyCommandForm,
          command: request.command ?? '',
          appendCarriageReturn: request.appendCarriageReturn ?? emptyCommandForm.appendCarriageReturn,
          parentId: request.folderId || undefined
        }}
        mode={request.mode}
        isSubmitting={isBusy}
        standalone
        onClose={onClose}
        onSave={async (id, input, expected) => {
          busyEntries.current.add(entryId)
          try {
            return await saveCommandTemplate(id, input, expected)
          } finally {
            busyEntries.current.delete(entryId)
          }
        }}
      />
    )
  }

  if (request.kind === 'connection-form') {
    return (
      <WebConnectionFormOverlay
        model={model}
        mode={request.mode}
        profileId={request.profileId}
        entryId={entryId}
        busyEntries={busyEntries}
        onClose={onClose}
      />
    )
  }

  if (request.kind === 'proxy-form') {
    return (
      <ProxyFormHost
        key={`${request.mode}:${request.profileId ?? ''}`}
        mode={request.mode}
        proxyId={request.profileId ?? null}
        initialType={request.proxyType ?? 'socks5'}
        standalone
        onBusyChange={setEntryBusy}
        onClose={onClose}
      />
    )
  }

  if (request.kind === 'tunnel-form') {
    return (
      <TunnelFormHost
        key={`${request.mode}:${request.profileId ?? ''}`}
        mode={request.mode}
        tunnelId={request.profileId ?? null}
        initialType={request.tunnelType ?? 'ssh'}
        standalone
        onBusyChange={setEntryBusy}
        onClose={onClose}
      />
    )
  }

  return (
    <WebFileEditorOverlay
      desktopApi={desktopApi}
      remotePlatform={
        workspace.sessions[request.tabId ?? '']?.systemMetrics?.platform as RemoteSystemPlatform | undefined
      }
      request={request}
      themeMode={shell.themeMode}
      formatError={shell.formatAppError}
      onApplySnapshot={applySnapshot}
      onClose={onClose}
    />
  )
}

function WebConnectionFormOverlay({
  model,
  mode,
  profileId,
  entryId,
  busyEntries,
  onClose
}: {
  model: AppViewModel
  mode: 'create' | 'edit'
  profileId?: string
  entryId: number
  busyEntries: RefObject<Set<number>>
  onClose(): void
}) {
  const { shell, workspace: workspaceState, data } = model
  const {
    workspace,
    desktopApi,
    connectionDefaults,
    transferSidebarCollapsedByDefault,
    resourceMonitoringMetrics,
    resourceMonitoringMetricOrder,
    applySnapshot,
    formatAppError
  } = shell
  const {
    connectionGroupOptions,
    waitForSshInteractionListener,
    beginConnectionTest,
    endConnectionTest,
    cancelConnectionTest
  } = workspaceState
  const { handleClearHostFingerprint } = data

  const sourceProfile: ConnectionProfile | undefined = workspace.profiles.find((profile) => profile.id === profileId)
  const [editingProfileId, setEditingProfileId] = useState(mode === 'edit' ? profileId : undefined)
  const editingProfile = workspace.profiles.find((profile) => profile.id === editingProfileId)
  const sourceMissing = editingProfileId ? !editingProfile : Boolean(profileId && !sourceProfile)

  const [form, setFormState] = useState<CreateProfileInput>(() =>
    editingProfile
      ? profileToForm(editingProfile, connectionDefaults)
      : sourceProfile
        ? profileToCopyForm(sourceProfile, connectionDefaults)
        : { ...defaultForm, ...connectionDefaults, group: t.defaultGroup }
  )
  const [formError, setFormError] = useState<string | null>(null)
  const [isSubmitting, setIsSubmitting] = useState(false)
  const activeTestRef = useRef<string | null>(null)
  const testInFlightRef = useRef(false)
  const mountedRef = useRef(false)
  useEffect(() => {
    mountedRef.current = true
    return () => {
      mountedRef.current = false
      busyEntries.current.delete(entryId)
      if (activeTestRef.current) cancelConnectionTest(activeTestRef.current)
    }
  }, [busyEntries, cancelConnectionTest, entryId])

  const setForm = useCallback((updater: CreateProfileInput | ((current: CreateProfileInput) => CreateProfileInput)) => {
    setFormState((current) =>
      invalidateChangedConnectionHostTrust(current, typeof updater === 'function' ? updater(current) : updater)
    )
    setFormError(null)
  }, [])

  const handleTestConnection = useCallback(
    async (omitSaved = false) => {
      if (!desktopApi || sourceMissing || testInFlightRef.current) return false
      testInFlightRef.current = true
      busyEntries.current.add(entryId)
      setIsSubmitting(true)
      setFormError(null)
      let testId: string | undefined
      try {
        await waitForSshInteractionListener()
        if (!mountedRef.current) return false
        testId = beginConnectionTest((request) => {
          setForm((current) => acceptConnectionTestHostTrust(current, request, editingProfile?.id ?? null))
        })
        activeTestRef.current = testId
        await desktopApi.testConnection(form, omitSaved ? undefined : editingProfile?.id, testId)
        const confirmed = await endConnectionTest(testId)
        if (activeTestRef.current === testId) activeTestRef.current = null
        testId = undefined
        if (!confirmed) throw new Error(t.connectionTestConfirmationTimeout)
        return true
      } catch (error) {
        setFormError(formatAppError('测试连接', error))
        return false
      } finally {
        if (testId) await endConnectionTest(testId)
        if (activeTestRef.current === testId) activeTestRef.current = null
        testInFlightRef.current = false
        busyEntries.current.delete(entryId)
        if (mountedRef.current) setIsSubmitting(false)
      }
    },
    [
      desktopApi,
      editingProfile?.id,
      form,
      formatAppError,
      sourceMissing,
      waitForSshInteractionListener,
      beginConnectionTest,
      endConnectionTest,
      busyEntries,
      entryId,
      setForm
    ]
  )

  const saveInFlight = useRef(false)
  const handleSubmit = async (event: FormEvent<HTMLFormElement>, createAdditional = false) => {
    event.preventDefault()
    if (!desktopApi || isSubmitting || sourceMissing || saveInFlight.current) return false
    saveInFlight.current = true
    busyEntries.current.add(entryId)
    setIsSubmitting(true)
    setFormError(null)
    try {
      const result =
        editingProfileId && !createAdditional
          ? await desktopApi.updateProfile(editingProfileId, form)
          : await desktopApi.createProfile(form)
      const savedId = 'createdProfileId' in result ? result.createdProfileId : editingProfileId
      applySnapshot(result)
      const profile = result.profiles.find((item) => item.id === savedId)
      if (profile) {
        setEditingProfileId(profile.id)
        setFormState(profileToForm(profile, connectionDefaults))
      }
      return true
    } catch (error) {
      setFormError(formatAppError(editingProfile && !createAdditional ? '更新连接' : '创建连接', error))
      return false
    } finally {
      saveInFlight.current = false
      busyEntries.current.delete(entryId)
      if (mountedRef.current) setIsSubmitting(false)
    }
  }

  return (
    <ConnectionFormHost
      connectionDefaults={connectionDefaults}
      defaultTransferSidebarCollapsedByDefault={transferSidebarCollapsedByDefault}
      editingProfileId={editingProfile?.id ?? null}
      errorMessage={sourceMissing ? t.profileNotFound : formError}
      fallbackResourceMonitoringMetrics={resourceMonitoringMetrics}
      fallbackResourceMonitoringMetricOrder={resourceMonitoringMetricOrder}
      groupOptions={connectionGroupOptions}
      mode={editingProfile ? 'edit' : mode}
      form={form}
      isSubmitting={isSubmitting}
      profiles={workspace.profiles}
      setForm={setForm}
      onClearHostFingerprint={(profile) => {
        void handleClearHostFingerprint(profile)
      }}
      standalone
      onTestConnection={handleTestConnection}
      onSubmit={handleSubmit}
      onClose={onClose}
    />
  )
}

function WebFileEditorOverlay({
  desktopApi,
  remotePlatform,
  request,
  themeMode,
  formatError,
  onApplySnapshot,
  onClose
}: {
  desktopApi: AppViewModel['shell']['desktopApi']
  remotePlatform?: RemoteSystemPlatform
  request: Extract<WebWindowRequest, { kind: 'file-editor' }>
  themeMode: AppViewModel['shell']['themeMode']
  formatError: AppViewModel['shell']['formatAppError']
  onApplySnapshot: AppViewModel['shell']['applySnapshot']
  onClose(): void
}) {
  const [isDiscardOpen, setIsDiscardOpen] = useState(false)
  const { file, isLoading, isSaving, isDirty, errorMessage, checkDirty, reloadWithEncoding, save } = useFileEditor({
    activeTabId: null,
    desktopApi,
    formatError,
    isFileEditorWindow: true,
    onApplySnapshot,
    onStatusMessage: () => {},
    windowInput: request
  })

  const requestClose = useCallback(() => {
    if (isDirty) {
      setIsDiscardOpen(true)
      return
    }
    onClose()
  }, [isDirty, onClose])

  if (!file) {
    return (
      <div
        aria-busy={isLoading}
        className={`modal-card file-editor-modal ${isDarkTheme(themeMode) ? 'file-editor-modal--dark' : ''} standalone`}
      >
        <header className="file-editor-header">
          <div className="file-editor-title" title={request.path}>
            <strong>{request.name}</strong>
          </div>
          <div className="file-editor-header-actions">
            <CloseButton onClick={onClose} size="compact" />
          </div>
        </header>
        {errorMessage ? (
          <FileEditorReadError message={errorMessage} busy={isLoading} retry={reloadWithEncoding} />
        ) : null}
      </div>
    )
  }

  return (
    <>
      <Suspense fallback={<div aria-busy="true" className="standalone-shell file-editor-window" />}>
        <FileEditorModal
          errorMessage={errorMessage}
          file={file}
          remotePlatform={remotePlatform}
          isBusy={isLoading || isSaving}
          isDirty={isDirty}
          isSaving={isSaving}
          onClose={requestClose}
          onDraftChange={checkDirty}
          onReloadWithEncoding={reloadWithEncoding}
          onSave={save}
          standalone
          themeMode={themeMode}
        />
      </Suspense>
      {isDiscardOpen ? (
        <ConfirmActionDialog
          confirmLabel={t.fileEditorDiscardChanges}
          description={t.fileEditorDiscardChangesDescription}
          onClose={() => setIsDiscardOpen(false)}
          onConfirm={onClose}
          title={t.fileEditorDiscardChangesTitle}
        />
      ) : null}
    </>
  )
}
