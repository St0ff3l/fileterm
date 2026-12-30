import type { Dispatch, SetStateAction } from 'react'
import type { FilePaneMode, RemoteFileItem, SessionSnapshot, WorkspaceTab } from '@fileterm/core'
import { t } from '../../i18n'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { AppIcon } from '../common/app-icon'
import { StableButtonLabel } from '../common/stable-button-content'
import { DropdownSelect } from '../common/dropdown-select'
import './file-manager-toolbar.css'

export function FileManagerToolbar({
  leftPaneMode,
  leftPaneModeError,
  onLeftPaneModeChange,
  activeSession,
  activeTab,
  activeView,
  canManageTunnels,
  canUseRemoteFiles,
  clipboardStatusText,
  isSshSession,
  isRemoteDirectoryLoading,
  onChooseUploadFiles,
  onDownloadFiles,
  onOpenCommandManager,
  onOpenFileTransfers,
  onOpenVersionControl,
  onOpenRemoteItem,
  onRefresh,
  onToggleRemoteFileAccessMode,
  remoteFileAccessMode,
  selectedRemoteItems,
  setResetColumnsTrigger,
  switchActiveView
}: {
  leftPaneMode: FilePaneMode
  leftPaneModeError: string | null
  onLeftPaneModeChange(mode: FilePaneMode): void
  activeSession: SessionSnapshot
  activeTab: WorkspaceTab | null
  activeView: 'file' | 'command' | 'tunnel'
  canManageTunnels: boolean
  canUseRemoteFiles: boolean
  clipboardStatusText: string | null
  isSshSession: boolean
  isRemoteDirectoryLoading: boolean
  onChooseUploadFiles(): void
  onDownloadFiles(items: RemoteFileItem[], targetDirectory?: string | null): void
  onOpenCommandManager(): void
  onOpenFileTransfers(): void
  onOpenVersionControl?(): void
  onOpenRemoteItem(item: RemoteFileItem): void
  onRefresh(): void
  onToggleRemoteFileAccessMode(): void
  remoteFileAccessMode: 'user' | 'root'
  selectedRemoteItems: RemoteFileItem[]
  setResetColumnsTrigger: Dispatch<SetStateAction<number>>
  switchActiveView(nextView: 'file' | 'command' | 'tunnel'): void
}) {
  const selectedItem = selectedRemoteItems.length === 1 ? selectedRemoteItems[0] : undefined
  const previewItem = selectedItem?.type === 'file' ? selectedItem : undefined
  const downloadableItems = selectedRemoteItems.filter((item) => item.name !== '..')
  const desktop = window.fileterm?.isDesktop
  const downloadLabel = desktop ? t.downloadMore : t.download

  return (
    <div className="file-tabs">
      <div className="file-tabs-left">
        <button
          className={activeView === 'file' ? 'active' : ''}
          type="button"
          onClick={() => switchActiveView('file')}
        >
          <AlignedLabel alignTo="button">{t.file}</AlignedLabel>
        </button>
        {isSshSession ? (
          <button
            className={activeView === 'command' ? 'active' : ''}
            type="button"
            onClick={() => switchActiveView('command')}
          >
            <AlignedLabel alignTo="button">{t.command}</AlignedLabel>
          </button>
        ) : null}
        {canManageTunnels ? (
          <button
            className={activeView === 'tunnel' ? 'active' : ''}
            type="button"
            onClick={() => switchActiveView('tunnel')}
          >
            <AlignedLabel alignTo="button">{t.tunnel}</AlignedLabel>
          </button>
        ) : null}
      </div>
      <span
        className={`file-current-path ${activeView !== 'file' ? 'file-pane-view-label' : clipboardStatusText ? 'is-status-hint' : ''}`}
      >
        {activeView === 'file'
          ? clipboardStatusText || activeSession.remotePath
          : activeView === 'command'
            ? t.commandPreview
            : t.runtimeTunnelTab}
      </span>
      {activeView === 'file' ? (
        <div className="file-tab-actions">
          <button
            className="file-tab-icon-action"
            title={t.refresh}
            type="button"
            disabled={!canUseRemoteFiles}
            onClick={() => {
              onRefresh()
              setResetColumnsTrigger((prev) => prev + 1)
            }}
          >
            <AppIcon name="refresh" />
          </button>
          {desktop && isSshSession && onOpenVersionControl && activeSession.deviceMode !== 'network-device' ? (
            <button
              className="file-version-control-launch"
              type="button"
              title={t.versionControl}
              aria-label={t.versionControl}
              disabled={
                !activeSession.connected ||
                activeTab?.status !== 'connected' ||
                !activeSession.sshConnectionId ||
                isRemoteDirectoryLoading
              }
              onClick={onOpenVersionControl}
            >
              <AppIcon name="svn" />
              <AlignedLabel className="file-version-control-label" alignTo="button">
                {t.versionControl}
              </AlignedLabel>
            </button>
          ) : null}
          <button
            className="file-transfer-launch"
            type="button"
            title={t.fileTransferWorkspace}
            onClick={onOpenFileTransfers}
          >
            <AppIcon name="transfer" />
            <AlignedLabel alignTo="button">{t.fileTransferWorkspace}</AlignedLabel>
          </button>
          <DropdownSelect
            className="file-pane-mode-select"
            forceCustomMenu
            ariaLabel={t.filePaneDisplayMode}
            value={leftPaneMode}
            options={[
              { value: 'local', label: t.filePaneLocal },
              { value: 'remote-tree', label: t.remoteDirectoryTree }
            ]}
            onChange={(value) => onLeftPaneModeChange(value === 'remote-tree' ? 'remote-tree' : 'local')}
          />
          {leftPaneModeError ? (
            <span role="status" className="file-pane-mode-error" title={leftPaneModeError}>
              {t.filePaneModeError}
            </span>
          ) : null}
          {activeTab?.sessionType === 'ssh' ? (
            <button
              aria-pressed={remoteFileAccessMode === 'root'}
              className={remoteFileAccessMode === 'root' ? 'active' : ''}
              disabled={!canUseRemoteFiles}
              title={`${remoteFileAccessMode === 'root' ? t.fileRootView : t.fileUserView} - ${t.fileRootViewHint}`}
              type="button"
              onClick={onToggleRemoteFileAccessMode}
            >
              <StableButtonLabel
                label={remoteFileAccessMode === 'root' ? activeSession.sudoUser || 'root' : 'user'}
                reserveLabel={remoteFileAccessMode === 'root' ? 'user' : activeSession.sudoUser || 'root'}
              />
            </button>
          ) : null}
          <button
            className="file-tab-icon-action"
            aria-label={t.previewEditRemoteFile}
            title={t.previewEditRemoteFile}
            type="button"
            disabled={!canUseRemoteFiles || !previewItem}
            onClick={() => {
              if (previewItem) onOpenRemoteItem(previewItem)
            }}
          >
            <AppIcon name="eye" />
          </button>
          <button
            className="file-tab-icon-action"
            aria-label={downloadLabel}
            title={downloadLabel}
            type="button"
            disabled={!canUseRemoteFiles || !downloadableItems.length}
            onClick={() => onDownloadFiles(downloadableItems, desktop ? null : undefined)}
          >
            <AppIcon name="download" />
          </button>
          <button
            className="file-tab-icon-action"
            title={t.upload}
            type="button"
            disabled={!canUseRemoteFiles}
            onClick={() => onChooseUploadFiles()}
          >
            <AppIcon name="upload" />
          </button>
        </div>
      ) : activeView === 'command' ? (
        <div className="file-tab-actions file-tab-actions-command">
          <button className="flat-button compact command-manager-launch" type="button" onClick={onOpenCommandManager}>
            <AlignedLabel alignTo="button">{t.commandManager}</AlignedLabel>
          </button>
        </div>
      ) : null}
    </div>
  )
}
