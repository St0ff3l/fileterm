import { lazy, Suspense } from 'react'
import { emptyCommandForm } from '../commands/command-editor-modal'
import { CommandFormHost } from '../commands/command-form-host'
import { CommandManagerModal } from '../commands/command-manager-modal'
import { ConnectionFormHost } from '../connections/connection-form-host'
import { ConnectionImportPreviewModal } from '../connections/connection-import-preview-modal'
import { ConnectionManagerModal } from '../connections/connection-manager-modal'
import { ConnectionModal } from '../connections/connection-modal'
import { ProxyFormHost } from '../proxies/proxy-form-host'
import { TunnelFormHost } from '../tunnels/tunnel-form-host'
import { CloseButton } from '../common/close-button'
import { ConfirmActionDialog } from '../common/confirm-action-dialog'
import { SshInteractionPortal } from './modal-portal-manager'
import { StandaloneWindowFrame } from './standalone-window-frame'
import type { AppViewModel } from './app-view-model'
import { isDarkTheme } from '../../app/theme-config'
import { FileEditorReadError } from '../files/file-editor-read-error'
import { t } from '../../i18n'
import { useWindowReveal } from '../../hooks/use-window-reveal'
import { runProfileOpenOnce } from '../../hooks/profile-open-guard'

const FileEditorModal = lazy(() =>
  import('../files/file-editor-modal').then((module) => ({
    default: module.FileEditorModal
  }))
)

export function AppStandaloneWindows({ model }: { model: AppViewModel }) {
  const { route, shell, workspace: workspaceState, data, isWindowsDesktop } = model
  const {
    isConnectionManagerWindow,
    isCommandManagerWindow,
    isCommandFormWindow,
    isConnectionFormWindow,
    isProxyFormWindow,
    isTunnelFormWindow,
    isFileEditorWindow,
    formWindowMode,
    formWindowProfileId,
    formWindowProxyType,
    formWindowTunnelType,
    formWindowCommandId,
    formWindowFolderId,
    formWindowCommand,
    formWindowAppendCarriageReturn,
    fileEditorWindowName
  } = route
  const {
    workspace,
    desktopApi,
    closeCurrentWindow,
    isBusy,
    connectionDefaults,
    transferSidebarCollapsedByDefault,
    resourceMonitoringMetrics,
    resourceMonitoringMetricOrder,
    connectionImportPlan,
    setConnectionImportPlan,
    openConnectionImportPreview,
    commitConnectionJsonPreview,
    reportError
  } = shell
  const {
    connectionGroupOptions,
    editingProfileId,
    form,
    formError,
    closeConnectionForm,
    updateForm,
    setForm,
    sshInteractionPortalProps,
    fileEditor,
    isFileEditorBusy,
    isFileEditorDirty,
    isFileEditorSaving,
    fileEditorError,
    reloadFileEditorWithEncoding,
    saveFileEditor,
    checkFileEditorDirty,
    requestFileEditorClose,
    confirmFileEditorDiscard,
    cancelFileEditorDiscard,
    isFileEditorDiscardConfirmOpen,
    openProfile,
    openCreateConnection,
    openEditConnection
  } = workspaceState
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
    handleSaveProfile,
    handleTestConnection,
    handleDeleteProfile,
    handleClearHostFingerprint
  } = data

  // Proxy and tunnel hosts wait for their own libraries before revealing.
  useWindowReveal(Boolean(desktopApi) && shell.hasLoadedInitialSnapshot && !isProxyFormWindow && !isTunnelFormWindow)

  if (isConnectionManagerWindow) {
    return (
      <>
        <StandaloneWindowFrame isWindows={isWindowsDesktop} showPlatformTitlebar={false} title={t.connectionManager}>
          <ConnectionManagerModal
            profiles={workspace.profiles}
            folders={workspace.folders || []}
            standalone
            onClose={closeCurrentWindow}
            onCreate={openCreateConnection}
            onDeleteProfile={handleDeleteProfile}
            onEditProfile={openEditConnection}
            onOpenProfile={(profileId) => {
              if (desktopApi) {
                void runProfileOpenOnce(profileId, () =>
                  desktopApi.openProfileFromManager(profileId).catch((error) => {
                    reportError('从管理器打开连接', error)
                  })
                )
                return
              }
              void openProfile(profileId)
            }}
            onCreateFolder={createConnectionFolder}
            onDeleteFolder={deleteConnectionFolder}
            onUpdateFolder={updateConnectionFolder}
            onUpdateOrder={updateConnectionOrder}
            onImportConnections={openConnectionImportPreview}
            onExportConnections={() => {
              const request = desktopApi?.exportConnections('fileterm')
              void request?.catch((error) => reportError('导出连接', error))
            }}
          />
          {workspaceState.showConnectionForm ? (
            <ConnectionModal
              connectionDefaults={connectionDefaults}
              defaultTransferSidebarCollapsedByDefault={transferSidebarCollapsedByDefault}
              errorMessage={formError}
              groupOptions={connectionGroupOptions}
              fallbackResourceMonitoringMetrics={resourceMonitoringMetrics}
              fallbackResourceMonitoringMetricOrder={resourceMonitoringMetricOrder}
              mode={editingProfileId ? 'edit' : 'create'}
              form={form}
              editingProfileId={editingProfileId}
              profiles={workspace.profiles}
              hasSavedPassword={
                editingProfileId
                  ? workspace.profiles.find((profile) => profile.id === editingProfileId)?.hasSavedPassword === true
                  : false
              }
              hasSavedOtpSecret={
                workspace.profiles.find((profile) => profile.id === editingProfileId)?.hasSavedOtpSecret === true
              }
              hasSavedSudoPassword={
                editingProfileId
                  ? workspace.profiles.find((profile) => profile.id === editingProfileId)?.hasSavedSudoPassword === true
                  : false
              }
              hasSavedSuPassword={
                editingProfileId
                  ? workspace.profiles.find((profile) => profile.id === editingProfileId)?.hasSavedSuPassword === true
                  : false
              }
              isSubmitting={isBusy}
              setForm={updateForm}
              onClearHostFingerprint={() => {
                const editingProfile = editingProfileId
                  ? (workspace.profiles.find((profile) => profile.id === editingProfileId) ?? null)
                  : null
                if (editingProfile) {
                  void handleClearHostFingerprint(editingProfile)
                  setForm((previous) => ({ ...previous, trustedHostFingerprint: '' }))
                }
              }}
              onTestConnection={handleTestConnection}
              onSubmit={handleSaveProfile}
              onClose={closeConnectionForm}
            />
          ) : null}
        </StandaloneWindowFrame>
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

  if (isCommandManagerWindow) {
    return (
      <StandaloneWindowFrame isWindows={isWindowsDesktop} showPlatformTitlebar={false} title={t.commandManager}>
        <CommandManagerModal
          commandFolders={workspace.commandFolders || []}
          commandTemplates={workspace.commandTemplates || []}
          standalone
          onClose={closeCurrentWindow}
          onCreateFolder={createCommandFolder}
          onDeleteFolder={deleteCommandFolder}
          onUpdateFolder={updateCommandFolder}
          onUpdateOrder={updateCommandOrder}
          onCreateCommand={(input) => saveCommandTemplate(null, input)}
          onUpdateCommand={(commandId, input, expected) => saveCommandTemplate(commandId, input, expected)}
          onDeleteCommand={deleteCommandTemplate}
        />
      </StandaloneWindowFrame>
    )
  }

  if (isCommandFormWindow) {
    return (
      <StandaloneWindowFrame
        isWindows={isWindowsDesktop}
        showPlatformTitlebar={false}
        title={formWindowMode === 'edit' ? t.commandEdit : t.commandCreate}
      >
        <CommandFormHost
          key={`${formWindowMode}:${formWindowCommandId ?? ''}`}
          folders={workspace.commandFolders || []}
          templates={workspace.commandTemplates}
          loaded={shell.hasLoadedInitialSnapshot}
          commandId={formWindowCommandId}
          initialValue={{
            ...emptyCommandForm,
            command: formWindowCommand,
            appendCarriageReturn: formWindowAppendCarriageReturn,
            parentId: formWindowFolderId || undefined
          }}
          mode={formWindowMode}
          isSubmitting={isBusy}
          standalone
          closeOnSuccess={false}
          onClose={closeCurrentWindow}
          onSave={saveCommandTemplate}
        />
      </StandaloneWindowFrame>
    )
  }

  if (isConnectionFormWindow) {
    return (
      <StandaloneWindowFrame
        isWindows={isWindowsDesktop}
        showPlatformTitlebar={false}
        title={editingProfileId ? t.editConnection : t.newConnection}
      >
        <ConnectionFormHost
          connectionDefaults={connectionDefaults}
          defaultTransferSidebarCollapsedByDefault={transferSidebarCollapsedByDefault}
          editingProfileId={editingProfileId}
          errorMessage={formError}
          fallbackResourceMonitoringMetrics={resourceMonitoringMetrics}
          fallbackResourceMonitoringMetricOrder={resourceMonitoringMetricOrder}
          groupOptions={connectionGroupOptions}
          mode={editingProfileId ? 'edit' : formWindowMode}
          form={form}
          isSubmitting={isBusy}
          profiles={workspace.profiles}
          setForm={updateForm}
          onClearHostFingerprint={(profile) => {
            void handleClearHostFingerprint(profile)
          }}
          standalone
          onTestConnection={handleTestConnection}
          onSubmit={handleSaveProfile}
          onClose={closeCurrentWindow}
        />
        <SshInteractionPortal {...sshInteractionPortalProps} />
      </StandaloneWindowFrame>
    )
  }

  if (isProxyFormWindow) {
    return (
      <StandaloneWindowFrame
        isWindows={isWindowsDesktop}
        showPlatformTitlebar={false}
        title={formWindowMode === 'edit' ? t.editProxy : t.newProxy}
      >
        <ProxyFormHost
          key={`${formWindowMode}:${formWindowProfileId ?? ''}`}
          mode={formWindowMode}
          proxyId={formWindowProfileId}
          initialType={formWindowProxyType}
          standalone
          onClose={closeCurrentWindow}
        />
      </StandaloneWindowFrame>
    )
  }

  if (isTunnelFormWindow) {
    return (
      <StandaloneWindowFrame
        isWindows={isWindowsDesktop}
        showPlatformTitlebar={false}
        title={
          formWindowMode === 'edit' ? t.editTunnel : formWindowTunnelType === 'http' ? t.newHttpTunnel : t.newSshTunnel
        }
      >
        <TunnelFormHost
          key={`${formWindowMode}:${formWindowProfileId ?? ''}`}
          mode={formWindowMode}
          tunnelId={formWindowProfileId}
          initialType={formWindowTunnelType}
          standalone
          onClose={closeCurrentWindow}
        />
      </StandaloneWindowFrame>
    )
  }

  if (isFileEditorWindow && fileEditor) {
    return (
      <StandaloneWindowFrame isWindows={isWindowsDesktop} showPlatformTitlebar={false} title={fileEditor.name}>
        <Suspense fallback={<div aria-busy="true" className="standalone-shell file-editor-window" />}>
          <FileEditorModal
            errorMessage={fileEditorError}
            file={fileEditor}
            remotePlatform={workspace.sessions[fileEditor.tabId ?? '']?.systemMetrics?.platform}
            isBusy={isFileEditorBusy}
            isDirty={isFileEditorDirty}
            isSaving={isFileEditorSaving}
            onClose={requestFileEditorClose}
            onDraftChange={checkFileEditorDirty}
            onReloadWithEncoding={(encoding) => {
              void reloadFileEditorWithEncoding(encoding)
            }}
            onSave={saveFileEditor}
            standalone
            themeMode={shell.themeMode}
          />
        </Suspense>
        {isFileEditorDiscardConfirmOpen ? (
          <ConfirmActionDialog
            confirmLabel={t.fileEditorDiscardChanges}
            description={t.fileEditorDiscardChangesDescription}
            onClose={cancelFileEditorDiscard}
            onConfirm={confirmFileEditorDiscard}
            title={t.fileEditorDiscardChangesTitle}
          />
        ) : null}
      </StandaloneWindowFrame>
    )
  }

  if (isFileEditorWindow) {
    return (
      <StandaloneWindowFrame
        isWindows={isWindowsDesktop}
        showPlatformTitlebar={false}
        title={fileEditorWindowName ?? t.appTitle}
      >
        <div aria-busy={!fileEditorError} className="standalone-shell file-editor-window">
          <div
            className={`modal-card file-editor-modal ${isDarkTheme(shell.themeMode) ? 'file-editor-modal--dark' : ''} standalone`}
          >
            <header className="file-editor-header" data-tauri-drag-region="deep">
              <div className="file-editor-title">
                <strong>{fileEditorWindowName ?? ''}</strong>
              </div>
              <div className="file-editor-header-actions">
                <CloseButton onClick={closeCurrentWindow} size="compact" />
              </div>
            </header>
            {fileEditorError ? (
              <FileEditorReadError
                message={fileEditorError}
                busy={isFileEditorBusy}
                retry={reloadFileEditorWithEncoding}
              />
            ) : null}
          </div>
        </div>
      </StandaloneWindowFrame>
    )
  }

  return null
}
