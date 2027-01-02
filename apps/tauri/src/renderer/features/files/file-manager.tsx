import type { DownloadSelection } from '@fileterm/core'
import { TableColumnLayoutProvider } from '../common/table-column-layout/table-column-layout'
import {
  FILE_LOCAL_MIN_WIDTH,
  FILE_REMOTE_MIN_WIDTH,
  FILE_LOCAL_COMPACT_MIN_WIDTH,
  FILE_REMOTE_COMPACT_MIN_WIDTH,
  FILE_SPLITTER_WIDTH,
  FILE_VIEW_TRANSITION_LOADING_MS
} from '../../app/app-shell-utils'
import { PathBookmarkProvider } from './path-bookmark-provider'
import {
  useEffect,
  useLayoutEffect,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type DragEvent,
  type FormEvent,
  type MouseEvent,
  type PointerEvent
} from 'react'
import type {
  CommandExecutionOptions,
  CommandFolder,
  CommandTemplate,
  CommandTemplateInput,
  FilePaneMode,
  LocalFileItem,
  RemoteFileItem,
  SessionSnapshot,
  WorkspaceTab
} from '@fileterm/core'
import { copyText, mergeUnique, nextSelection, rangePaths } from '../../app/app-utils'
import { APP_EVENT, onAppEvent } from '../../lib/app-events'
import { t } from '../../i18n'
import { WorkspaceLoadingState } from '../common/workspace-loading-state'
import type { SendScope, SessionSendTarget } from '../common/session-send-targets'
import { CommandCenter } from '../commands/command-center'
import { SshTunnelPanel } from '../workspace/ssh-tunnel-panel'
import { FileManagerContextMenuHost } from './file-manager-context-menu-host'
import { getFileDropTarget, getFileDropTargetAtPoint } from './file-drop-target'
import { handleFileManagerKeyboardShortcuts } from './file-manager-keyboard-shortcuts'
import { FileManagerPanes } from './file-manager-panes'
import { FileManagerToolbar } from './file-manager-toolbar'
import { useFileManagerStateSync } from './use-file-manager-state-sync'
import type { RemoteFileSortState } from './file-tables'
import { matchesFileFilter, type FileFilterConfig } from './file-filter'
import { sortRemoteFiles } from './file-manager-utils'
import type { FileContextMenuState, FilePane, InternalFileDrag, InternalFileDragPreview } from './file-manager-types'
import type { FileDropTarget } from './file-drop-target'
import { sameFileManagerScope, type FileManagerScope } from './file-manager-scope'

const WORKSPACE_SWITCH_LOADING_MS = 240

export function FileManager({
  activeSession,
  activeTab,
  activeView,
  onActiveViewChange,
  commandPaneWidth,
  onCommandPaneWidthChange,
  sendTargets,
  commandFolders,
  commandTemplates,
  isBusy,
  localItems,
  localPath,
  localPanePath,
  isLocalNetworkShare,
  isLocalDirectoryLoading,
  isWorkspaceRefreshing,
  canPasteToLocal,
  canPasteToRemote,
  clipboardStatusText,
  localCutPaths,
  remoteCutPaths,
  onExecuteCommand,
  onSendTerminalCommand,
  onSaveTemporaryCommand,
  onUpdateCommand,
  onOpenCommandManager,
  onOpenFileTransfers,
  onOpenVersionControl,
  onCopyItems,
  onCutItems,
  onClearCutState,
  onOpenLocalItem,
  onOpenLocalPath,
  onBackToLocalComputer,
  onOpenRemoteItem,
  onOpenRemotePath,
  onPasteIntoPane,
  onRefresh,
  onUploadFiles,
  onChooseUploadFiles,
  onDownloadFiles,
  onDownloadLocalNetworkFiles,
  onDropUpload,
  onRequestChangePermissions,
  onRequestDelete,
  onRequestNewFile,
  onRequestNewFolder,
  onRequestQuickDelete,
  onRequestRename,
  onToggleFollowShellCwd,
  onToggleRemoteFileAccessMode,
  remoteFileAccessMode,
  isRemoteDirectoryLoading,
  filePaneMode,
  onSetProfileFilePaneMode
}: {
  activeSession: SessionSnapshot
  activeTab: WorkspaceTab | null
  sendTargets: SessionSendTarget[]
  commandFolders: CommandFolder[]
  commandTemplates: CommandTemplate[]
  activeView: 'file' | 'command' | 'tunnel'
  onActiveViewChange(view: 'file' | 'command' | 'tunnel'): void
  commandPaneWidth: number
  onCommandPaneWidthChange(width: number): void
  isBusy: boolean
  localItems: LocalFileItem[]
  localPath: string
  localPanePath: string
  isLocalNetworkShare: boolean
  isLocalDirectoryLoading: boolean
  isWorkspaceRefreshing: boolean
  canPasteToLocal: boolean
  canPasteToRemote: boolean
  clipboardStatusText: string | null
  localCutPaths: string[]
  remoteCutPaths: string[]
  onExecuteCommand(
    commandId: string,
    args: string[],
    options: CommandExecutionOptions,
    scope: SendScope,
    selectedTabIds: string[]
  ): void
  onSendTerminalCommand(
    command: string,
    options: CommandExecutionOptions,
    scope: SendScope,
    selectedTabIds: string[]
  ): Promise<void>
  onSaveTemporaryCommand(command: string, appendCarriageReturn: boolean): Promise<boolean> | boolean | void
  onUpdateCommand(
    commandId: string,
    input: CommandTemplateInput,
    expected?: CommandTemplate
  ): Promise<boolean> | boolean | void
  onOpenCommandManager(): void
  onOpenFileTransfers(): void
  onOpenVersionControl?(): void
  onCopyItems(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onCutItems(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onClearCutState(): void
  onOpenLocalItem(item: LocalFileItem): void
  onOpenLocalPath(path: string): void
  onBackToLocalComputer(): void
  onOpenRemoteItem(item: RemoteFileItem): void
  onOpenRemotePath(path: string): void
  onPasteIntoPane(pane: 'local' | 'remote'): void
  onRefresh(): void
  onUploadFiles(items: LocalFileItem[], targetDirectory?: string, gzip?: boolean): void
  onChooseUploadFiles(gzip?: boolean): void
  onDownloadFiles(items: RemoteFileItem[], targetDirectory?: string | null, selection?: DownloadSelection): void
  onDownloadLocalNetworkFiles(items: LocalFileItem[]): void
  onDropUpload(event: DragEvent<HTMLDivElement>, targetDirectory?: string): void
  onRequestChangePermissions(pane: 'local' | 'remote', item: LocalFileItem | RemoteFileItem): void
  onRequestDelete(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onRequestNewFile(pane: 'local' | 'remote', directoryPath: string): void
  onRequestNewFolder(pane: 'local' | 'remote', directoryPath: string): void
  onRequestQuickDelete(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onRequestRename(pane: 'local' | 'remote', item: LocalFileItem | RemoteFileItem): void
  onToggleFollowShellCwd(): void
  onToggleRemoteFileAccessMode(): void
  remoteFileAccessMode: 'user' | 'root'
  isRemoteDirectoryLoading: boolean
  filePaneMode: FilePaneMode
  onSetProfileFilePaneMode(profileId: string, mode: FilePaneMode): Promise<void>
}) {
  const defaultRemoteSort = { field: 'name', direction: 'asc' } satisfies RemoteFileSortState
  const canUseRemoteFiles = activeSession.connected === true && !activeSession.sftpUnavailableReason
  const remoteFilesUnavailableText = activeSession.sftpUnavailableReason ?? t.remoteDisconnectedDescription
  const isSshSession = activeTab?.sessionType === 'ssh'
  const canManageTunnels = activeSession.capabilities?.tunnels === true
  const showRemoteDirectoryLoading = isRemoteDirectoryLoading || activeSession.remoteFilesLoading === true
  const showLocalDirectoryLoading = isLocalDirectoryLoading && !isWorkspaceRefreshing
  const showPaneRemoteDirectoryLoading = showRemoteDirectoryLoading && !isWorkspaceRefreshing
  // SessionWorkspace mounts this panel on activation while leaving the terminal in place.
  const [viewLoadingMs, setViewLoadingMs] = useState(WORKSPACE_SWITCH_LOADING_MS)
  const isViewLoading = viewLoadingMs > 0
  const [localPathInput, setLocalPathInput] = useState(localPath)
  const [remotePathInput, setRemotePathInput] = useState(activeSession.remotePath)
  const [remoteSort, setRemoteSort] = useState<RemoteFileSortState>(defaultRemoteSort)
  const [selectedLocalPaths, setSelectedLocalPaths] = useState<string[]>([])
  const [selectedRemotePaths, setSelectedRemotePaths] = useState<string[]>([])
  const [internalFileDragPreview, setInternalFileDragPreview] = useState<InternalFileDragPreview | null>(null)
  const [nativeDropTarget, setNativeDropTarget] = useState<FileDropTarget | null>(null)
  const [localAnchorPath, setLocalAnchorPath] = useState<string | null>(null)
  const [remoteAnchorPath, setRemoteAnchorPath] = useState<string | null>(null)
  const [keyboardPane, setKeyboardPane] = useState<'local' | 'remote'>('remote')
  const [leftPaneModeError, setLeftPaneModeError] = useState<string | null>(null)
  const [resetColumnsTrigger, setResetColumnsTrigger] = useState(0)
  const [contextMenu, setContextMenu] = useState<FileContextMenuState | null>(null)
  const splitRef = useRef<HTMLDivElement | null>(null)
  const containerRef = useRef<HTMLDivElement | null>(null)
  const isResizingFileSplit = useRef(false)
  const handleLeftPaneModeChange = (mode: FilePaneMode) => {
    if (!activeTab) return
    setLeftPaneModeError(null)
    void onSetProfileFilePaneMode(activeTab.profileId, mode).catch((error: unknown) => {
      setLeftPaneModeError(String(error))
    })
  }
  const isSelectingLocal = useRef(false)
  const isSelectingRemote = useRef(false)
  const didDragSelect = useRef(false)
  const suppressNextSelectionClick = useRef(false)
  const suppressNextClearClick = useRef(false)
  const localDragSelection = useRef<{ basePaths: string[]; startPath: string | null } | null>(null)
  const remoteDragSelection = useRef<{ basePaths: string[]; startPath: string | null } | null>(null)
  const internalFileDragRef = useRef<InternalFileDrag | null>(null)
  const scope: FileManagerScope = {
    identity: [
      activeTab?.id,
      activeSession.profileId,
      activeSession.aiSessionRevision,
      activeSession.sshConnectionId,
      canUseRemoteFiles,
      remoteFileAccessMode,
      localPath,
      localPanePath,
      activeSession.remotePath,
      filePaneMode,
      activeView,
      isLocalNetworkShare
    ],
    localItems,
    remoteItems: activeSession.remoteFiles
  }
  const scopeRef = useRef({ scope, revision: 0 })
  if (!sameFileManagerScope(scopeRef.current.scope, scope)) {
    scopeRef.current = { scope, revision: scopeRef.current.revision + 1 }
  }
  const scopeRevision = scopeRef.current.revision
  useLayoutEffect(() => {
    setContextMenu(null)
    if (internalFileDragRef.current && internalFileDragRef.current.scopeRevision !== scopeRevision) {
      internalFileDragRef.current = null
      setInternalFileDragPreview(null)
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }
  }, [scopeRevision])
  useLayoutEffect(() => {
    setSelectedRemotePaths([])
    setRemoteAnchorPath(null)
  }, [
    activeTab?.id,
    activeSession.profileId,
    activeSession.aiSessionRevision,
    activeSession.sshConnectionId,
    remoteFileAccessMode
  ])
  const internalFileDragRuntimeRef = useRef({
    canUseRemoteFiles,
    localPath,
    remotePath: activeSession.remotePath,
    onDownloadFiles,
    onUploadFiles
  })
  internalFileDragRuntimeRef.current = {
    canUseRemoteFiles,
    localPath,
    remotePath: activeSession.remotePath,
    onDownloadFiles,
    onUploadFiles
  }
  const localScrollRef = useRef<HTMLDivElement | null>(null)
  const remoteScrollRef = useRef<HTMLDivElement | null>(null)

  const switchActiveView = (nextView: 'file' | 'command' | 'tunnel') => {
    if (nextView === activeView) {
      return
    }

    setViewLoadingMs(FILE_VIEW_TRANSITION_LOADING_MS)
    onActiveViewChange(nextView)
  }

  useEffect(() => {
    if (!viewLoadingMs) return
    const timer = window.setTimeout(() => setViewLoadingMs(0), viewLoadingMs)
    return () => window.clearTimeout(timer)
  }, [activeView, viewLoadingMs])

  useFileManagerStateSync({
    leftPaneMode: filePaneMode,
    isLocalDirectoryLoading,
    onOpenLocalPath,
    localItems,
    localPath,
    localPanePath,
    activeSession,
    canUseRemoteFiles,
    activeTabId: activeTab?.id ?? null,
    activeView,
    canManageTunnels,
    setLocalPathInput,
    setSelectedLocalPaths,
    setRemotePathInput,
    setSelectedRemotePaths,
    setRemoteAnchorPath,
    setContextMenu,
    setRemoteSort,
    onActiveViewChange
  })

  const [localFilter, setLocalFilter] = useState<FileFilterConfig>({ query: '', mode: 'text' })
  const [remoteFilter, setRemoteFilter] = useState<FileFilterConfig>({ query: '', mode: 'text' })

  useEffect(() => {
    setLocalFilter((prev) => (prev.query ? { ...prev, query: '' } : prev))
  }, [localPanePath])

  useEffect(() => {
    setRemoteFilter((prev) => (prev.query ? { ...prev, query: '' } : prev))
  }, [activeSession.remotePath])

  const filteredLocalItems = useMemo(() => {
    if (!localFilter.query.trim()) {
      return localItems
    }
    return localItems.filter((item) => matchesFileFilter(item.name, localFilter))
  }, [localItems, localFilter])

  const filteredRemoteFiles = useMemo(() => {
    if (!canUseRemoteFiles) {
      return []
    }
    if (!remoteFilter.query.trim()) {
      return activeSession.remoteFiles
    }
    return activeSession.remoteFiles.filter((item) => matchesFileFilter(item.name, remoteFilter))
  }, [activeSession.remoteFiles, canUseRemoteFiles, remoteFilter])

  const sortedRemoteRows = useMemo(() => {
    if (!canUseRemoteFiles) {
      return []
    }

    return sortRemoteFiles(filteredRemoteFiles, remoteSort)
  }, [canUseRemoteFiles, filteredRemoteFiles, remoteSort])

  const selectedRemoteItems = activeSession.remoteFiles.filter((item) => selectedRemotePaths.includes(item.path))
  const contextLocalItem =
    contextMenu?.pane === 'local' ? (localItems.find((item) => item.path === contextMenu.path) ?? null) : null
  const contextRemoteItem =
    contextMenu?.pane === 'remote'
      ? (activeSession.remoteFiles.find((item) => item.path === contextMenu.path) ?? null)
      : null
  const contextLocalSelection =
    contextLocalItem && selectedLocalPaths.includes(contextLocalItem.path)
      ? localItems.filter((item) => selectedLocalPaths.includes(item.path) && item.name !== '..')
      : contextLocalItem && contextLocalItem.name !== '..'
        ? [contextLocalItem]
        : []
  const contextRemoteSelection =
    contextRemoteItem && selectedRemotePaths.includes(contextRemoteItem.path)
      ? selectedRemoteItems.filter((item) => item.name !== '..')
      : contextRemoteItem && contextRemoteItem.name !== '..'
        ? [contextRemoteItem]
        : []
  const contextSelectionCount =
    contextMenu?.pane === 'local' ? contextLocalSelection.length : contextRemoteSelection.length
  const isMultiContextSelection = contextSelectionCount > 1
  const singleContextItem =
    contextMenu?.pane === 'local'
      ? contextLocalSelection.length === 1
        ? contextLocalSelection[0]
        : contextLocalItem
      : contextRemoteSelection.length === 1
        ? contextRemoteSelection[0]
        : contextRemoteItem
  const canOpenContextItem = Boolean(singleContextItem && (contextMenu?.pane !== 'remote' || canUseRemoteFiles))
  const canCopyContextItems = contextSelectionCount > 0
  const canCopyContextPath = Boolean(singleContextItem && !isMultiContextSelection)
  const canCutContextItems = contextSelectionCount > 0
  const canDownloadContextItems =
    contextMenu?.pane === 'local'
      ? isLocalNetworkShare && contextLocalSelection.length > 0
      : canUseRemoteFiles && contextRemoteSelection.length > 0
  const canPasteIntoContextPane =
    contextMenu?.pane === 'local' ? canPasteToLocal : canUseRemoteFiles && canPasteToRemote
  const canUploadContextItems =
    canUseRemoteFiles &&
    (Boolean(!isMultiContextSelection && contextLocalSelection.length) ||
      Boolean(!isMultiContextSelection && contextMenu?.pane === 'remote'))
  const canCreateFromContext = !isMultiContextSelection && (contextMenu?.pane !== 'remote' || canUseRemoteFiles)
  const canRenameContextItem = Boolean(
    singleContextItem &&
    !isMultiContextSelection &&
    singleContextItem.name !== '..' &&
    (contextMenu?.pane !== 'remote' || canUseRemoteFiles)
  )
  const canChangeContextPermissions = Boolean(
    singleContextItem &&
    !isMultiContextSelection &&
    singleContextItem.name !== '..' &&
    (contextMenu?.pane !== 'remote' || canUseRemoteFiles)
  )

  const effectiveKeyboardPane = filePaneMode === 'remote-tree' ? 'remote' : keyboardPane
  const keyboardSelection =
    effectiveKeyboardPane === 'local'
      ? localItems.filter((item) => selectedLocalPaths.includes(item.path) && item.name !== '..')
      : selectedRemoteItems.filter((item) => item.name !== '..')
  const canPasteFromKeyboard = effectiveKeyboardPane === 'local' ? canPasteToLocal : canPasteToRemote

  const beginInternalFileDrag = (
    sourcePane: FilePane,
    item: LocalFileItem | RemoteFileItem,
    event: PointerEvent<HTMLElement>
  ) => {
    if (event.button !== 0 || !event.isPrimary || item.name === '..') {
      return
    }
    suppressNextSelectionClick.current = false

    const rows = sourcePane === 'local' ? localItems : activeSession.remoteFiles
    const selectedPaths = sourcePane === 'local' ? selectedLocalPaths : selectedRemotePaths
    const items = (
      selectedPaths.includes(item.path) ? rows.filter((row) => selectedPaths.includes(row.path)) : [item]
    ).filter((row) => row.name !== '..')

    if (!items.length) {
      return
    }

    internalFileDragRef.current = {
      sourcePane,
      items,
      scopeRevision,
      startX: event.clientX,
      startY: event.clientY,
      pointerId: event.pointerId,
      active: false
    }
  }

  useEffect(() => {
    const clearInternalFileDrag = () => {
      internalFileDragRef.current = null
      setInternalFileDragPreview(null)
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }

    const handlePointerMove = (event: globalThis.PointerEvent) => {
      const drag = internalFileDragRef.current
      if (!drag || drag.pointerId !== event.pointerId) {
        return
      }

      if (drag.scopeRevision !== scopeRef.current.revision || event.buttons === 0) {
        clearInternalFileDrag()
        return
      }

      if (!drag.active) {
        const deltaX = event.clientX - drag.startX
        const deltaY = event.clientY - drag.startY
        if (deltaX * deltaX + deltaY * deltaY < 36) {
          return
        }
        drag.active = true
        suppressNextSelectionClick.current = true
        document.body.style.cursor = 'grabbing'
        document.body.style.userSelect = 'none'
      }

      event.preventDefault()
      const runtime = internalFileDragRuntimeRef.current
      const hitTarget = getFileDropTargetAtPoint(event.clientX, event.clientY, {
        local: runtime.localPath,
        remote: runtime.remotePath
      })
      const target = hitTarget && hitTarget.pane !== drag.sourcePane && runtime.canUseRemoteFiles ? hitTarget : null
      const targetHint =
        target?.kind === 'folder' && target.name
          ? (target.pane === 'remote' ? t.dragUploadToFolder : t.dragDownloadToFolder).replace('{name}', target.name)
          : null
      setInternalFileDragPreview({
        items: drag.items,
        x: event.clientX,
        y: event.clientY,
        target,
        targetHint
      })
    }

    const handlePointerUp = (event: globalThis.PointerEvent) => {
      const drag = internalFileDragRef.current
      if (!drag || drag.pointerId !== event.pointerId) {
        return
      }

      if (!drag.active || drag.scopeRevision !== scopeRef.current.revision) {
        clearInternalFileDrag()
        return
      }

      event.preventDefault()
      const runtime = internalFileDragRuntimeRef.current
      const target = getFileDropTargetAtPoint(event.clientX, event.clientY, {
        local: runtime.localPath,
        remote: runtime.remotePath
      })

      clearInternalFileDrag()

      if (target?.pane === 'remote' && drag.sourcePane === 'local' && runtime.canUseRemoteFiles) {
        runtime.onUploadFiles(drag.items as LocalFileItem[], target.path)
      } else if (target?.pane === 'local' && drag.sourcePane === 'remote' && runtime.canUseRemoteFiles) {
        runtime.onDownloadFiles(drag.items as RemoteFileItem[], target.path)
      }
    }

    const handlePointerCancel = () => {
      if (internalFileDragRef.current) {
        clearInternalFileDrag()
      }
    }

    window.addEventListener('pointermove', handlePointerMove, true)
    window.addEventListener('pointerup', handlePointerUp, true)
    window.addEventListener('pointercancel', handlePointerCancel, true)
    window.addEventListener('blur', handlePointerCancel)
    window.addEventListener('mouseleave', handlePointerCancel)
    return () => {
      window.removeEventListener('pointermove', handlePointerMove, true)
      window.removeEventListener('pointerup', handlePointerUp, true)
      window.removeEventListener('pointercancel', handlePointerCancel, true)
      window.removeEventListener('blur', handlePointerCancel)
      window.removeEventListener('mouseleave', handlePointerCancel)
      clearInternalFileDrag()
    }
  }, [])

  useEffect(() => {
    let draggedPaths: string[] = []
    let clearPreviewTimer: number | undefined

    const clearNativeDropTarget = () => {
      draggedPaths = []
      setNativeDropTarget(null)
      if (clearPreviewTimer !== undefined) {
        window.clearTimeout(clearPreviewTimer)
        clearPreviewTimer = undefined
      }
    }

    const stopPreviewSoon = () => {
      if (clearPreviewTimer !== undefined) {
        window.clearTimeout(clearPreviewTimer)
      }
      clearPreviewTimer = window.setTimeout(() => {
        setNativeDropTarget(null)
        clearPreviewTimer = undefined
      }, 500)
    }

    const offDragOver = onAppEvent(APP_EVENT.tauriNativeDragOver, ({ paths, position }) => {
      if (paths.length > 0) {
        draggedPaths = paths
      }
      if (draggedPaths.length === 0 || !canUseRemoteFiles) {
        setNativeDropTarget(null)
        return
      }

      const ratio = window.devicePixelRatio || 1
      const x = position.x / ratio
      const y = position.y / ratio
      const target = getFileDropTargetAtPoint(x, y, {
        local: localPath,
        remote: activeSession.remotePath
      })

      if (!target || target.pane !== 'remote' || target.kind !== 'folder' || !target.name) {
        setNativeDropTarget(null)
        stopPreviewSoon()
        return
      }

      setNativeDropTarget(target)
      stopPreviewSoon()
    })
    const offDrop = onAppEvent(APP_EVENT.tauriNativeDrop, clearNativeDropTarget)
    const offLeave = onAppEvent(APP_EVENT.tauriNativeDragLeave, clearNativeDropTarget)

    return () => {
      offDragOver()
      offDrop()
      offLeave()
      clearNativeDropTarget()
    }
  }, [activeSession.remotePath, canUseRemoteFiles, localPath])

  const submitLocalPath = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    onOpenLocalPath(localPathInput.trim() || localPath)
  }

  const submitRemotePath = (event: FormEvent<HTMLFormElement>) => {
    event.preventDefault()
    if (!canUseRemoteFiles) {
      return
    }
    const targetPath = remotePathInput.trim() || activeSession.remotePath
    onOpenRemotePath(targetPath)
  }

  const handleRemotePaneDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault()
    event.stopPropagation()
    if (!canUseRemoteFiles) {
      return
    }
    const target = getFileDropTarget(event.target, { local: localPath, remote: activeSession.remotePath })
    onDropUpload(event, target?.pane === 'remote' ? target.path : activeSession.remotePath)
  }

  const handleLocalPaneDrop = (event: DragEvent<HTMLDivElement>) => {
    event.preventDefault()
    event.stopPropagation()
  }

  const selectLocalItem = (event: MouseEvent<HTMLTableRowElement>, item: LocalFileItem) => {
    if (suppressNextSelectionClick.current) {
      suppressNextSelectionClick.current = false
      return
    }
    const selected = nextSelection({
      anchorPath: localAnchorPath,
      currentSelection: selectedLocalPaths,
      event,
      itemPath: item.path,
      rows: filteredLocalItems
    })
    setSelectedLocalPaths(selected)
    setLocalAnchorPath(item.path)
  }

  const selectRemoteItem = (event: MouseEvent<HTMLTableRowElement>, item: RemoteFileItem) => {
    if (suppressNextSelectionClick.current) {
      suppressNextSelectionClick.current = false
      return
    }
    const selected = nextSelection({
      anchorPath: remoteAnchorPath,
      currentSelection: selectedRemotePaths,
      event,
      itemPath: item.path,
      rows: sortedRemoteRows
    })
    setSelectedRemotePaths(selected)
    setRemoteAnchorPath(item.path)
  }

  const extendLocalDragSelection = (item: LocalFileItem) => {
    const session = localDragSelection.current
    if (!isSelectingLocal.current || !session) return
    didDragSelect.current = true
    if (!session.startPath) {
      session.startPath = item.path
      setSelectedLocalPaths(mergeUnique([...session.basePaths, item.path]))
      setLocalAnchorPath(item.path)
      return
    }
    setSelectedLocalPaths(
      mergeUnique([...session.basePaths, ...rangePaths(filteredLocalItems, session.startPath, item.path)])
    )
  }

  const extendRemoteDragSelection = (item: RemoteFileItem) => {
    const session = remoteDragSelection.current
    if (!isSelectingRemote.current || !session) return
    didDragSelect.current = true
    if (!session.startPath) {
      session.startPath = item.path
      setSelectedRemotePaths(mergeUnique([...session.basePaths, item.path]))
      setRemoteAnchorPath(item.path)
      return
    }
    setSelectedRemotePaths(
      mergeUnique([...session.basePaths, ...rangePaths(sortedRemoteRows, session.startPath, item.path)])
    )
  }

  const openContextTarget = () => {
    if (contextMenu?.pane === 'local' && singleContextItem) {
      onOpenLocalItem(singleContextItem as LocalFileItem)
    }
    if (contextMenu?.pane === 'remote' && singleContextItem) {
      onOpenRemoteItem(singleContextItem as RemoteFileItem)
    }
    setContextMenu(null)
  }

  const copyContextPath = () => {
    const targetPath = singleContextItem?.path
    if (targetPath) {
      copyText(targetPath)
    }
    setContextMenu(null)
  }

  const focusContainer = () => {
    containerRef.current?.focus()
  }

  useEffect(() => {
    const handleMouseMove = (event: globalThis.MouseEvent) => {
      if (!isResizingFileSplit.current || !splitRef.current) return

      const rect = splitRef.current.getBoundingClientRect()
      const style = getComputedStyle(splitRef.current)
      const minLocalWidth = Number.parseFloat(style.getPropertyValue('--file-local-min-width')) || FILE_LOCAL_MIN_WIDTH
      const minRemoteWidth =
        Number.parseFloat(style.getPropertyValue('--file-remote-min-width')) || FILE_REMOTE_MIN_WIDTH
      const maxLocalWidth = Math.max(minLocalWidth, rect.width - minRemoteWidth - FILE_SPLITTER_WIDTH)
      const nextWidth = Math.min(maxLocalWidth, Math.max(minLocalWidth, event.clientX - rect.left))
      onCommandPaneWidthChange(nextWidth)
    }

    const handleMouseUp = () => {
      if (didDragSelect.current) {
        suppressNextClearClick.current = true
      }
      didDragSelect.current = false
      isSelectingLocal.current = false
      isSelectingRemote.current = false
      localDragSelection.current = null
      remoteDragSelection.current = null
      if (!isResizingFileSplit.current) return
      isResizingFileSplit.current = false
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }

    window.addEventListener('mousemove', handleMouseMove)
    window.addEventListener('mouseup', handleMouseUp)
    return () => {
      window.removeEventListener('mousemove', handleMouseMove)
      window.removeEventListener('mouseup', handleMouseUp)
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }
  }, [activeSession.remoteFiles, localItems])

  return (
    <TableColumnLayoutProvider profileId={activeSession.profileId}>
      <PathBookmarkProvider profileId={activeSession.profileId}>
        <div
          ref={containerRef}
          className="file-manager"
          onClick={() => setContextMenu(null)}
          onContextMenu={(event) => {
            if (activeView !== 'file' || !window.fileterm?.isDesktop) return
            if (event.target instanceof Element && event.target.closest('input, textarea, [contenteditable]')) return
            event.preventDefault()
          }}
          onKeyDown={(event) =>
            handleFileManagerKeyboardShortcuts(event, {
              canPaste: canPasteFromKeyboard,
              keyboardPane: effectiveKeyboardPane,
              keyboardSelection,
              onClearCutState,
              onCopyItems,
              onCutItems,
              onPasteIntoPane
            })
          }
          tabIndex={0}
          style={
            {
              '--local-pane-width': `${commandPaneWidth}px`,
              '--file-local-min-width': `${FILE_LOCAL_MIN_WIDTH}px`,
              '--file-remote-min-width': `${FILE_REMOTE_MIN_WIDTH}px`,
              '--file-local-compact-min-width': `${FILE_LOCAL_COMPACT_MIN_WIDTH}px`,
              '--file-remote-compact-min-width': `${FILE_REMOTE_COMPACT_MIN_WIDTH}px`,
              '--file-splitter-width': `${FILE_SPLITTER_WIDTH}px`
            } as CSSProperties
          }
        >
          <FileManagerToolbar
            leftPaneMode={filePaneMode}
            leftPaneModeError={leftPaneModeError}
            onLeftPaneModeChange={handleLeftPaneModeChange}
            activeSession={activeSession}
            activeTab={activeTab}
            activeView={activeView}
            canManageTunnels={canManageTunnels}
            canUseRemoteFiles={canUseRemoteFiles}
            clipboardStatusText={clipboardStatusText}
            isSshSession={isSshSession}
            onChooseUploadFiles={onChooseUploadFiles}
            onDownloadFiles={onDownloadFiles}
            onOpenCommandManager={onOpenCommandManager}
            onOpenFileTransfers={onOpenFileTransfers}
            onOpenVersionControl={onOpenVersionControl}
            isRemoteDirectoryLoading={showRemoteDirectoryLoading}
            onOpenRemoteItem={onOpenRemoteItem}
            onRefresh={onRefresh}
            onToggleRemoteFileAccessMode={onToggleRemoteFileAccessMode}
            remoteFileAccessMode={remoteFileAccessMode}
            selectedRemoteItems={selectedRemoteItems}
            setResetColumnsTrigger={setResetColumnsTrigger}
            switchActiveView={switchActiveView}
          />
          {activeView === 'tunnel' && canManageTunnels && activeTab ? (
            <div className="workspace-view-content">
              <SshTunnelPanel tabId={activeTab.id} />
              {isViewLoading ? <WorkspaceLoadingState className="workspace-loading-state--overlay" /> : null}
            </div>
          ) : activeView === 'command' && isSshSession ? (
            <div className="workspace-view-content">
              <CommandCenter
                activeTab={activeTab}
                commandFolders={commandFolders}
                commandTemplates={commandTemplates}
                isBusy={isBusy}
                sendTargets={sendTargets}
                onExecute={onExecuteCommand}
                onSendTerminalCommand={onSendTerminalCommand}
                onSaveTemporaryCommand={onSaveTemporaryCommand}
                onUpdateCommand={onUpdateCommand}
                paneWidth={commandPaneWidth}
                onPaneWidthChange={onCommandPaneWidthChange}
              />
              {isViewLoading ? <WorkspaceLoadingState className="workspace-loading-state--overlay" /> : null}
            </div>
          ) : (
            <FileManagerPanes
              leftPaneMode={filePaneMode}
              treeTabId={activeTab?.id ?? ''}
              onOpenRemotePath={onOpenRemotePath}
              activeSession={activeSession}
              beginInternalFileDrag={beginInternalFileDrag}
              canUseRemoteFiles={canUseRemoteFiles}
              didDragSelect={didDragSelect}
              extendLocalDragSelection={extendLocalDragSelection}
              extendRemoteDragSelection={extendRemoteDragSelection}
              filteredLocalItems={filteredLocalItems}
              filteredRemoteFiles={filteredRemoteFiles}
              focusContainer={focusContainer}
              handleLocalPaneDrop={handleLocalPaneDrop}
              handleRemotePaneDrop={handleRemotePaneDrop}
              internalFileDragPreview={internalFileDragPreview}
              nativeDropTarget={nativeDropTarget}
              isLocalDirectoryLoading={isLocalDirectoryLoading}
              isLocalNetworkShare={isLocalNetworkShare}
              isResizingFileSplit={isResizingFileSplit}
              isSelectingLocal={isSelectingLocal}
              isSelectingRemote={isSelectingRemote}
              isSshSession={isSshSession}
              isViewLoading={isViewLoading}
              isWorkspaceRefreshing={isWorkspaceRefreshing}
              localAnchorPath={localAnchorPath}
              localDragSelection={localDragSelection}
              localFilter={localFilter}
              localItems={localItems}
              localPath={localPath}
              localPathInput={localPathInput}
              localScrollRef={localScrollRef}
              localCutPaths={localCutPaths}
              onBackToLocalComputer={onBackToLocalComputer}
              onOpenLocalItem={onOpenLocalItem}
              onOpenRemoteItem={onOpenRemoteItem}
              onToggleFollowShellCwd={onToggleFollowShellCwd}
              remoteAnchorPath={remoteAnchorPath}
              remoteDragSelection={remoteDragSelection}
              remoteFileAccessMode={remoteFileAccessMode}
              remoteFilesUnavailableText={remoteFilesUnavailableText}
              remoteFilter={remoteFilter}
              remotePathInput={remotePathInput}
              remoteScrollRef={remoteScrollRef}
              remoteCutPaths={remoteCutPaths}
              remoteSort={remoteSort}
              resetColumnsTrigger={resetColumnsTrigger}
              selectLocalItem={selectLocalItem}
              selectRemoteItem={selectRemoteItem}
              selectedLocalPaths={selectedLocalPaths}
              selectedRemotePaths={selectedRemotePaths}
              setContextMenu={setContextMenu}
              setKeyboardPane={setKeyboardPane}
              setLocalAnchorPath={setLocalAnchorPath}
              setLocalFilter={setLocalFilter}
              setLocalPathInput={setLocalPathInput}
              setRemoteAnchorPath={setRemoteAnchorPath}
              setRemoteFilter={setRemoteFilter}
              setRemotePathInput={setRemotePathInput}
              setRemoteSort={setRemoteSort}
              setSelectedLocalPaths={setSelectedLocalPaths}
              setSelectedRemotePaths={setSelectedRemotePaths}
              showLocalDirectoryLoading={showLocalDirectoryLoading}
              showPaneRemoteDirectoryLoading={showPaneRemoteDirectoryLoading}
              showRemoteDirectoryLoading={showRemoteDirectoryLoading}
              sortedRemoteRows={sortedRemoteRows}
              submitLocalPath={submitLocalPath}
              submitRemotePath={submitRemotePath}
              suppressNextClearClick={suppressNextClearClick}
              suppressNextSelectionClick={suppressNextSelectionClick}
              splitRef={splitRef}
            />
          )}
          {contextMenu ? (
            <FileManagerContextMenuHost
              activeSessionRemotePath={activeSession.remotePath}
              canChangeContextPermissions={canChangeContextPermissions}
              canCopyContextItems={canCopyContextItems}
              canCopyContextPath={canCopyContextPath}
              canCreateFromContext={canCreateFromContext}
              canCutContextItems={canCutContextItems}
              archiveAvailable={Boolean(
                window.fileterm?.isDesktop &&
                canUseRemoteFiles &&
                activeTab?.sessionType === 'ssh' &&
                activeSession.capabilities?.shellIntegration &&
                activeSession.fileAccessMode !== 'root' &&
                (contextMenu.pane !== 'local' || !isLocalNetworkShare)
              )}
              canDownloadContextItems={canDownloadContextItems}
              canOpenContextItem={canOpenContextItem}
              canPasteIntoContextPane={canPasteIntoContextPane}
              canQuickDelete={
                canUseRemoteFiles &&
                contextMenu.pane === 'remote' &&
                (activeTab?.sessionType === 'ssh' || activeTab?.sessionType === 'sftp')
              }
              canRenameContextItem={canRenameContextItem}
              canUploadContextItems={canUploadContextItems}
              contextLocalItem={contextLocalItem}
              contextLocalSelection={contextLocalSelection}
              contextMenu={contextMenu}
              contextRemoteItem={contextRemoteItem}
              contextRemoteSelection={contextRemoteSelection}
              localPath={localPath}
              localPaneVisible={filePaneMode === 'local'}
              onChooseUploadFiles={onChooseUploadFiles}
              onClose={() => setContextMenu(null)}
              onCopyItems={onCopyItems}
              onCopyPath={copyContextPath}
              onCutItems={onCutItems}
              onDownloadFiles={onDownloadFiles}
              onDownloadLocalNetworkFiles={onDownloadLocalNetworkFiles}
              onOpenLocalItem={onOpenLocalItem}
              onOpenRemoteItem={onOpenRemoteItem}
              onOpenContextTarget={openContextTarget}
              onPasteIntoPane={onPasteIntoPane}
              onRefresh={onRefresh}
              onRequestChangePermissions={onRequestChangePermissions}
              onRequestDelete={onRequestDelete}
              onRequestNewFile={onRequestNewFile}
              onRequestNewFolder={onRequestNewFolder}
              onRequestQuickDelete={onRequestQuickDelete}
              onRequestRename={onRequestRename}
              onUploadFiles={onUploadFiles}
              singleContextItem={singleContextItem}
              setResetColumnsTrigger={setResetColumnsTrigger}
            />
          ) : null}
        </div>
      </PathBookmarkProvider>
    </TableColumnLayoutProvider>
  )
}
