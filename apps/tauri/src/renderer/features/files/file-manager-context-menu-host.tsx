import type { DownloadSelection } from '@fileterm/core'
import { useAddPathBookmark } from './path-bookmark-provider'
import type { LocalFileItem, RemoteFileItem } from '@fileterm/core'
import { WINDOWS_DRIVES_PATH } from '../../app/app-utils'
import { t } from '../../i18n'
import type { FileContextMenuState } from './file-manager-types'
import { FileContextMenu } from './file-context-menu'

export function FileManagerContextMenuHost({
  archiveAvailable,
  activeSessionRemotePath,
  canChangeContextPermissions,
  canCopyContextItems,
  canCopyContextPath,
  canCreateFromContext,
  canCutContextItems,
  canDownloadContextItems,
  canOpenContextItem,
  canPasteIntoContextPane,
  canQuickDelete,
  canRenameContextItem,
  canUploadContextItems,
  contextLocalItem,
  contextLocalSelection,
  contextMenu,
  contextRemoteItem,
  contextRemoteSelection,
  localPath,
  localPaneVisible,
  onChooseUploadFiles,
  onClose,
  onCopyItems,
  onCopyPath,
  onCutItems,
  onDownloadFiles,
  onDownloadLocalNetworkFiles,
  onOpenLocalItem,
  onOpenRemoteItem,
  onOpenContextTarget,
  onPasteIntoPane,
  onRefresh,
  onRequestChangePermissions,
  onRequestDelete,
  onRequestNewFile,
  onRequestNewFolder,
  onRequestQuickDelete,
  onRequestRename,
  onUploadFiles,
  singleContextItem,
  setResetColumnsTrigger
}: {
  activeSessionRemotePath: string
  archiveAvailable?: boolean
  canChangeContextPermissions: boolean
  canCopyContextItems: boolean
  canCopyContextPath: boolean
  canCreateFromContext: boolean
  canCutContextItems: boolean
  canDownloadContextItems: boolean
  canOpenContextItem: boolean
  canPasteIntoContextPane: boolean
  canQuickDelete: boolean
  canRenameContextItem: boolean
  canUploadContextItems: boolean
  contextLocalItem: LocalFileItem | null
  contextLocalSelection: LocalFileItem[]
  contextMenu: FileContextMenuState
  contextRemoteItem: RemoteFileItem | null
  contextRemoteSelection: RemoteFileItem[]
  localPath: string
  localPaneVisible: boolean
  onChooseUploadFiles(gzip?: boolean): void
  onClose(): void
  onCopyItems(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onCopyPath(): void
  onCutItems(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onDownloadFiles(items: RemoteFileItem[], targetDirectory?: string | null, selection?: DownloadSelection): void
  onDownloadLocalNetworkFiles(items: LocalFileItem[]): void
  onOpenLocalItem(item: LocalFileItem): void
  onOpenRemoteItem(item: RemoteFileItem): void
  onOpenContextTarget(): void
  onPasteIntoPane(pane: 'local' | 'remote'): void
  onRefresh(): void
  onRequestChangePermissions(pane: 'local' | 'remote', item: LocalFileItem | RemoteFileItem): void
  onRequestDelete(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onRequestNewFile(pane: 'local' | 'remote', directoryPath: string): void
  onRequestNewFolder(pane: 'local' | 'remote', directoryPath: string): void
  onRequestQuickDelete(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onRequestRename(pane: 'local' | 'remote', item: LocalFileItem | RemoteFileItem): void
  onUploadFiles(items: LocalFileItem[], targetDirectory?: string, gzip?: boolean): void
  setResetColumnsTrigger: (value: number | ((previous: number) => number)) => void
  singleContextItem: LocalFileItem | RemoteFileItem | null | undefined
}) {
  const addBookmark = useAddPathBookmark()
  const remote = contextMenu.pane === 'remote'
  const uploadSelection = !remote && contextLocalSelection.some((item) => item.name !== '..')
  const archiveUpload =
    archiveAvailable && (remote || uploadSelection)
      ? (gzip: boolean) => {
          if (remote) onChooseUploadFiles(gzip)
          else onUploadFiles(contextLocalSelection, undefined, gzip)
        }
      : undefined
  const chooseRemoteDownload = contextMenu.pane === 'remote' && window.fileterm?.isDesktop
  const showLocalDownload = chooseRemoteDownload && localPaneVisible && localPath && localPath !== WINDOWS_DRIVES_PATH
  return (
    <FileContextMenu
      onArchiveUpload={archiveUpload}
      downloadMenu={
        chooseRemoteDownload
          ? {
              archives: Boolean(archiveAvailable),
              local: Boolean(showLocalDownload),
              start: (directory, selection) => onDownloadFiles(contextRemoteSelection, directory, selection)
            }
          : undefined
      }
      onBookmark={(item) => addBookmark(contextMenu.pane, item)}
      canChangePermissions={canChangeContextPermissions}
      canCopy={canCopyContextItems}
      canCopyPath={canCopyContextPath}
      canCreate={canCreateFromContext}
      canCut={canCutContextItems}
      canDownload={canDownloadContextItems}
      downloadLabel={chooseRemoteDownload ? t.downloadMore : t.download}
      canOpen={canOpenContextItem}
      canPaste={canPasteIntoContextPane}
      canQuickDelete={canQuickDelete}
      canRename={canRenameContextItem}
      canUpload={canUploadContextItems || Boolean(archiveUpload)}
      item={singleContextItem ?? contextLocalItem ?? contextRemoteItem}
      pane={contextMenu.pane}
      position={{ x: contextMenu.x, y: contextMenu.y }}
      onChangePermissions={() => {
        const item = singleContextItem
        if (item) {
          onRequestChangePermissions(contextMenu.pane, item)
        }
        onClose()
      }}
      onClose={() => onClose()}
      onCopy={() => {
        const items = contextMenu.pane === 'local' ? contextLocalSelection : contextRemoteSelection
        if (items.length) {
          onCopyItems(contextMenu.pane, items)
        }
        onClose()
      }}
      onCopyPath={onCopyPath}
      onCut={() => {
        const items = contextMenu.pane === 'local' ? contextLocalSelection : contextRemoteSelection
        if (items.length) {
          onCutItems(contextMenu.pane, items)
        }
        onClose()
      }}
      onDelete={() => {
        const items = contextMenu.pane === 'local' ? contextLocalSelection : contextRemoteSelection
        if (items.length) {
          onRequestDelete(contextMenu.pane, items)
        }
        onClose()
      }}
      onDeleteFast={() => {
        const items = contextMenu.pane === 'local' ? contextLocalSelection : contextRemoteSelection
        if (items.length) {
          onRequestQuickDelete(contextMenu.pane, items)
        }
        onClose()
      }}
      onDownload={() => {
        if (contextMenu.pane === 'local') {
          onDownloadLocalNetworkFiles(contextLocalSelection)
        } else {
          onDownloadFiles(contextRemoteSelection, chooseRemoteDownload ? null : undefined)
        }
        onClose()
      }}
      onNewFile={() => {
        onRequestNewFile(contextMenu.pane, contextMenu.pane === 'local' ? localPath : activeSessionRemotePath)
        onClose()
      }}
      onNewFolder={() => {
        onRequestNewFolder(contextMenu.pane, contextMenu.pane === 'local' ? localPath : activeSessionRemotePath)
        onClose()
      }}
      onOpen={onOpenContextTarget}
      onPaste={() => {
        onPasteIntoPane(contextMenu.pane)
        onClose()
      }}
      onRefresh={() => {
        onRefresh()
        setResetColumnsTrigger((prev) => prev + 1)
        onClose()
      }}
      onRename={() => {
        const item = singleContextItem
        if (item) {
          onRequestRename(contextMenu.pane, item)
        }
        onClose()
      }}
      onUpload={() => {
        if (!remote && contextLocalItem) {
          if (contextLocalSelection.length) {
            onUploadFiles(contextLocalSelection)
          }
        } else {
          onChooseUploadFiles()
        }
        onClose()
      }}
    />
  )
}
