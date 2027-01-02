import type { DownloadSelection } from '@fileterm/core'
import { useEffect, useEffectEvent, useRef, type DragEvent } from 'react'
import type { LocalFileItem, RemoteFileItem } from '@fileterm/core'
import { getFileDropTarget } from '../features/files/file-drop-target'
import { sameFileManagerScope, type FileManagerScope } from '../features/files/file-manager-scope'
import { createUploadBatch } from './upload-batch'
import { APP_EVENT, onAppEvent, type AppEventDetailMap } from '../lib/app-events'
import { t } from '../i18n'
import { WINDOWS_DRIVES_PATH } from '../app/app-utils'
import { FILE_VIEW_TRANSITION_LOADING_MS } from '../app/app-shell-utils'
import type {
  FileOperationsRuntime,
  FilePane,
  LocalNetworkShareSource,
  RootAccessCredentials
} from './file-operations-types'
import {
  allocateTargetNames,
  areLocalPathsEqual,
  isNetworkShareHostPath,
  localDirname,
  extractDroppedLocalPaths,
  joinLocalPath,
  joinNetworkSharePath,
  networkShareHostPath,
  normalizeNetworkSharePath
} from './file-operations-utils'

type FileOperationsNavigation = {
  openLocalDirectory(
    targetPath: string,
    options?: {
      promptForSmbCredentials?: boolean
      networkShareSource?: LocalNetworkShareSource | null
      clearNetworkShare?: boolean
    }
  ): Promise<void>
  openRemoteDirectory(tabId: string, targetPath: string, item?: RemoteFileItem): Promise<void>
  refreshCurrentPane(pane: FilePane): Promise<void>
}

export function useFileOperationsTransfers(context: FileOperationsRuntime, navigation: FileOperationsNavigation) {
  const {
    desktopApi,
    isMainWorkspaceWindow,
    workspace,
    activeTab,
    activeSession,
    activeProfile,
    localPath,
    localNetworkShareSource,
    onApplySnapshot,
    onBusyChange,
    onStatusMessage,
    formatError,
    setFileClipboard,
    setRemoteDirectoryLoadingTabId,
    setIsWorkspaceRefreshing,
    rootAccessDialog,
    setRootAccessDialog,
    setRootAccessDialogError,
    rootAccessSubmittingRef,
    setIsRootAccessSubmitting,
    localNetworkCredentialsDialog,
    setLocalNetworkCredentialsDialog,
    setLocalNetworkCredentialsDialogError,
    localNetworkCredentialsSubmittingRef,
    setIsLocalNetworkCredentialsSubmitting,
    localNetworkShareDialog,
    setLocalNetworkShareDialog,
    setLocalNetworkShareDialogError,
    reportOperationError,
    reportStatusError,
    ensureActiveRemoteSessionConnected,
    nativeDropScopeRef,
    nativeDropConsumedAtRef,
    openLocalDirectory,
    openRemoteDirectory,
    refreshCurrentPane
  } = { ...context, ...navigation }

  const scope: FileManagerScope = {
    identity: [
      activeTab?.id,
      activeSession?.profileId,
      activeSession?.aiSessionRevision,
      activeSession?.sshConnectionId,
      activeSession?.connected,
      activeSession?.sftpUnavailableReason,
      activeSession?.fileAccessMode,
      localPath,
      activeSession?.remotePath
    ],
    localItems: context.localItems ?? [],
    remoteItems: activeSession?.remoteFiles ?? []
  }
  const scopeRef = useRef({ scope, revision: 0 })
  if (scopeRef.current.scope !== scope && !sameFileManagerScope(scopeRef.current.scope, scope)) {
    scopeRef.current = { scope, revision: scopeRef.current.revision + 1 }
  }
  nativeDropScopeRef.current.scopeRevision = scopeRef.current.revision
  useEffect(
    () => () => {
      scopeRef.current.revision += 1
    },
    []
  )

  const uploadLocalPaths = async (paths: string[], targetDirectory?: string, gzip?: boolean) => {
    if (!desktopApi || !activeTab || !activeSession || !ensureActiveRemoteSessionConnected()) {
      return
    }

    const destination = targetDirectory ?? activeSession.remotePath
    if (gzip !== undefined) {
      if (!desktopApi.isDesktop || !paths.length) return
      onApplySnapshot(await desktopApi.uploadFile(activeTab.id, paths[0]!, destination, { archive: { paths, gzip } }))
      return
    }
    const { latestSnapshot, failures } = await createUploadBatch(paths, (sourcePath) =>
      desktopApi.uploadFile(activeTab.id, sourcePath, destination)
    )
    // Transfer events stream independently; apply only the last successful snapshot.
    if (latestSnapshot) {
      onApplySnapshot(latestSnapshot)
    }
    if (failures.length) {
      throw new Error(failures.map(({ path, error }) => formatError(path, error)).join('\n'))
    }
  }

  const handleNativeDrop = useEffectEvent((detail: AppEventDetailMap[typeof APP_EVENT.tauriNativeDrop]) => {
    const paths = detail.paths.filter((path) => typeof path === 'string' && path.length > 0)
    const position = detail.position
    if (!paths.length || typeof position.x !== 'number' || typeof position.y !== 'number') {
      return
    }

    const drag = nativeDropScopeRef.current
    const targetMarkedByDragOver = Date.now() - drag.remoteTargetAt < 1_500
    const stale = drag.startedRevision !== null && drag.startedRevision !== drag.scopeRevision
    drag.startedRevision = null
    drag.remoteTargetAt = 0
    const ratio = window.devicePixelRatio || 1
    const pathsByPane = { local: localPath, remote: activeSession?.remotePath ?? '' }
    const hit = document.elementFromPoint(position.x / ratio, position.y / ratio)
    const target = getFileDropTarget(hit, pathsByPane)
    const remoteTarget = target?.pane === 'remote' ? target : null
    if ((hit && !hit.closest('.remote-pane')) || (!targetMarkedByDragOver && !remoteTarget)) {
      return
    }
    if (typeof detail.consume === 'function') {
      detail.consume()
    }
    nativeDropConsumedAtRef.current = Date.now()
    if (stale) return

    void (async () => {
      try {
        onBusyChange(true)
        await uploadLocalPaths(paths, remoteTarget?.path)
      } catch (error) {
        reportStatusError('上传文件', error)
      } finally {
        onBusyChange(false)
      }
    })()
  })

  useEffect(() => {
    if (!isMainWorkspaceWindow) return
    return onAppEvent(APP_EVENT.tauriNativeDrop, (detail) => handleNativeDrop(detail))
  }, [isMainWorkspaceWindow])

  const handleDropUpload = async (event: DragEvent<HTMLDivElement>, targetDirectory?: string) => {
    event.preventDefault()
    if (Date.now() - nativeDropConsumedAtRef.current < 1_500) return
    const localPaths = extractDroppedLocalPaths(event, desktopApi)

    if (!localPaths.length || !desktopApi || !activeTab || !activeSession) {
      onStatusMessage(t.desktopOnlyUpload)
      return
    }

    if (!ensureActiveRemoteSessionConnected()) {
      return
    }

    try {
      onBusyChange(true)
      await uploadLocalPaths(localPaths, targetDirectory)
    } catch (error) {
      reportStatusError('上传文件', error)
    } finally {
      onBusyChange(false)
    }
  }

  const handleUploadFiles = (items: LocalFileItem[], targetDirectory?: string, gzip?: boolean) => {
    if (!desktopApi) {
      return
    }

    void (async () => {
      try {
        onBusyChange(true)
        await uploadLocalPaths(
          items.filter((item) => item.name !== '..').map((item) => item.path),
          targetDirectory,
          gzip
        )
      } catch (error) {
        reportStatusError('上传文件', error)
      } finally {
        onBusyChange(false)
      }
    })()
  }

  const handleChooseUploadFiles = (gzip?: boolean) => {
    if (!desktopApi) {
      return
    }

    const scopeRevision = scopeRef.current.revision
    void (async () => {
      let markedBusy = false
      try {
        const filePaths = await desktopApi.selectLocalFiles(localPath)
        if (scopeRef.current?.revision !== scopeRevision || !filePaths.length) {
          return
        }

        onBusyChange(true)
        markedBusy = true
        await uploadLocalPaths(filePaths, undefined, gzip)
      } catch (error) {
        if (markedBusy || scopeRef.current?.revision === scopeRevision) reportStatusError('上传文件', error)
      } finally {
        if (markedBusy) {
          onBusyChange(false)
        }
      }
    })()
  }

  const refreshLocalPane = useEffectEvent(() => refreshCurrentPane('local'))
  useEffect(() => {
    if (!isMainWorkspaceWindow || !desktopApi?.isDesktop) return
    return desktopApi.onTransferUpdate((transfer) => {
      if (
        transfer.direction === 'download' &&
        transfer.status === 'done' &&
        transfer.destinationPath &&
        areLocalPathsEqual(localDirname(transfer.destinationPath), localPath)
      ) {
        void refreshLocalPane()
      }
    })
  }, [isMainWorkspaceWindow, desktopApi, localPath])

  // Undefined uses the current local directory. Null requests the directory picker.
  const handleDownloadFiles = (
    items: RemoteFileItem[],
    targetDirectory?: string | null,
    selection?: DownloadSelection
  ) => {
    if (!desktopApi || !activeTab || !ensureActiveRemoteSessionConnected()) {
      return
    }

    const scopeRevision = scopeRef.current.revision
    void (async () => {
      const downloadableItems = items.filter((row) => row.name !== '..')
      if (!downloadableItems.length) {
        return
      }

      const hasLocalDirectory =
        localPath &&
        localPath !== WINDOWS_DRIVES_PATH &&
        !(localNetworkShareSource?.shares.length && isNetworkShareHostPath(localNetworkShareSource, localPath))
      const { format, systemDownloads } = selection ?? {}
      let downloadDirectory = systemDownloads
        ? ''
        : targetDirectory === undefined
          ? desktopApi.isDesktop && hasLocalDirectory
            ? localPath
            : ''
          : targetDirectory
      if (!desktopApi.isDesktop) downloadDirectory ??= ''
      const skipExisting = desktopApi.isDesktop && (targetDirectory === undefined || targetDirectory === null)
      let markedBusy = false
      try {
        if (downloadDirectory === null) {
          downloadDirectory = await desktopApi.selectLocalDirectory(hasLocalDirectory ? localPath : undefined)
          if (scopeRef.current?.revision !== scopeRevision || !downloadDirectory) return
        }
        if (desktopApi.isDesktop && !systemDownloads && !downloadDirectory) {
          onStatusMessage(t.downloadChooseLocalDirectory)
          return
        }

        onBusyChange(true)
        markedBusy = true
        const archive = format
          ? { paths: downloadableItems.map((item) => item.path), gzip: format === 'gzip' }
          : undefined
        for (const item of archive ? downloadableItems.slice(0, 1) : downloadableItems) {
          const snapshot = await desktopApi.downloadRemotePath(
            activeTab.id,
            item.path,
            item.type,
            downloadDirectory,
            archive
              ? { archive, systemDownloads }
              : systemDownloads
                ? { systemDownloads: true, conflictPolicy: 'skip' }
                : skipExisting
                  ? { conflictPolicy: 'skip' }
                  : undefined
          )
          onApplySnapshot(snapshot)
        }
        if (desktopApi.isDesktop && downloadDirectory && targetDirectory !== undefined) {
          await openLocalDirectory(downloadDirectory)
        }
      } catch (error) {
        if (markedBusy || scopeRef.current?.revision === scopeRevision) {
          reportStatusError('下载文件或目录', error, { targetPath: downloadDirectory ?? undefined })
        }
      } finally {
        if (markedBusy) {
          onBusyChange(false)
        }
      }
    })()
  }

  const handleDownloadLocalNetworkFiles = (items: LocalFileItem[]) => {
    if (!desktopApi || !localNetworkShareSource) {
      return
    }

    void (async () => {
      const downloadableItems = items.filter((row) => row.name !== '..')
      if (!downloadableItems.length) {
        return
      }

      let downloadDirectory: string | null | undefined
      let markedBusy = false
      try {
        downloadDirectory = await desktopApi.selectLocalDirectory()
        if (!downloadDirectory) {
          return
        }

        const destinationSnapshot = await desktopApi.listLocalDirectory(downloadDirectory)
        const existingNames = destinationSnapshot.items.filter((item) => item.name !== '..').map((item) => item.name)
        const targetItems = downloadableItems.map((item) => ({
          pane: 'local' as const,
          path: item.path,
          name: item.name,
          type: item.type
        }))
        const targetNames = allocateTargetNames(targetItems, existingNames, 'copy', downloadDirectory)

        onBusyChange(true)
        markedBusy = true
        for (const [index, item] of downloadableItems.entries()) {
          await desktopApi.copyLocalPath(item.path, joinLocalPath(downloadDirectory, targetNames[index]!))
        }
      } catch (error) {
        reportStatusError('下载网络共享文件或目录', error, { targetPath: downloadDirectory ?? undefined })
      } finally {
        if (markedBusy) {
          onBusyChange(false)
        }
      }
    })()
  }

  const refreshSequenceRef = useRef(0)
  const refreshTimerRef = useRef<number | null>(null)

  useEffect(() => {
    return () => {
      if (refreshTimerRef.current !== null) {
        window.clearTimeout(refreshTimerRef.current)
        refreshTimerRef.current = null
      }
    }
  }, [])

  const handleRefreshWorkspace = () => {
    if (!activeTab || !activeSession || !ensureActiveRemoteSessionConnected()) {
      return
    }

    const refreshTabId = activeTab.id
    const refreshRemotePath = activeSession.remotePath
    const refreshSequence = ++refreshSequenceRef.current
    if (refreshTimerRef.current !== null) {
      window.clearTimeout(refreshTimerRef.current)
      refreshTimerRef.current = null
    }
    const startedAt = Date.now()

    void (async () => {
      try {
        setIsWorkspaceRefreshing(true)
        setRemoteDirectoryLoadingTabId(refreshTabId)
        setFileClipboard(null)
        await Promise.all([openLocalDirectory(localPath), openRemoteDirectory(refreshTabId, refreshRemotePath)])
      } catch (error) {
        reportStatusError('刷新工作区', error, { targetPath: refreshRemotePath })
      } finally {
        if (refreshSequence === refreshSequenceRef.current) {
          setRemoteDirectoryLoadingTabId((current) => (current === refreshTabId ? null : current))
          const remainingMs = FILE_VIEW_TRANSITION_LOADING_MS - (Date.now() - startedAt)
          if (remainingMs > 0) {
            refreshTimerRef.current = window.setTimeout(() => {
              refreshTimerRef.current = null
              if (refreshSequence === refreshSequenceRef.current) {
                setIsWorkspaceRefreshing(false)
              }
            }, remainingMs)
          } else {
            setIsWorkspaceRefreshing(false)
          }
        }
      }
    })()
  }

  const handleToggleRemoteFileAccessMode = () => {
    if (!desktopApi || !activeTab || activeTab.sessionType !== 'ssh' || !activeSession) {
      return
    }

    if (!ensureActiveRemoteSessionConnected()) {
      return
    }

    const nextMode = activeSession.fileAccessMode === 'root' ? 'user' : 'root'
    if (nextMode === 'root') {
      if (rootAccessSubmittingRef.current) return
      const openDialog = (error: string | null = null) => {
        setRootAccessDialogError(error)
        setIsRootAccessSubmitting(false)
        setRootAccessDialog({
          tabId: activeTab.id,
          sshUser: activeProfile?.type === 'ssh' || activeProfile?.type === 'sftp' ? activeProfile.username : undefined,
          rootAccessMethod: 'sudo',
          sudoUser: activeSession.sudoUser || 'root',
          hasSavedSudoPassword:
            activeSession.hasReusableSudoAuth ||
            (activeProfile?.type === 'ssh' && activeProfile.hasSavedSudoPassword === true),
          hasSavedSuPassword: activeProfile?.type === 'ssh' && activeProfile.hasSavedSuPassword === true
        })
      }
      if (!activeSession.hasReusableSudoAuth) {
        openDialog()
        return
      }
      rootAccessSubmittingRef.current = true
      void (async () => {
        try {
          onBusyChange(true)
          const snapshot = await desktopApi.setRemoteFileAccessMode(activeTab.id, 'root', {
            rootAccessMethod: 'sudo',
            sudoUser: activeSession.sudoUser || 'root',
            useSavedPassword: true
          })
          onApplySnapshot(snapshot)
        } catch (error) {
          openDialog(formatError('恢复 sudo 视角', error))
        } finally {
          rootAccessSubmittingRef.current = false
          onBusyChange(false)
        }
      })()
      return
    }

    void (async () => {
      try {
        onBusyChange(true)
        const snapshot = await desktopApi.setRemoteFileAccessMode(activeTab.id, nextMode)
        onApplySnapshot(snapshot)
      } catch (error) {
        reportStatusError('切换到普通视角', error)
      } finally {
        onBusyChange(false)
      }
    })()
  }

  const handleToggleFollowShellCwd = () => {
    if (
      !desktopApi ||
      !activeTab ||
      activeTab.sessionType !== 'ssh' ||
      !activeSession ||
      !ensureActiveRemoteSessionConnected()
    ) {
      return
    }

    void (async () => {
      try {
        const snapshot = await desktopApi.setFollowShellCwd(activeTab.id, activeSession.followShellCwd === false)
        onApplySnapshot(snapshot)
      } catch (error) {
        reportStatusError('切换终端目录跟随', error)
      }
    })()
  }

  const handleConfirmRootAccess = ({ rootAccessMethod, sudoUser, sudoPassword }: RootAccessCredentials) => {
    if (!desktopApi || !rootAccessDialog || rootAccessSubmittingRef.current) {
      return
    }

    if (!workspace.sessions[rootAccessDialog.tabId]?.connected) {
      setRootAccessDialogError(t.remoteSessionDisconnectedAction)
      return
    }

    rootAccessSubmittingRef.current = true
    void (async () => {
      try {
        setIsRootAccessSubmitting(true)
        setRootAccessDialogError(null)
        const snapshot = await desktopApi.setRemoteFileAccessMode(rootAccessDialog.tabId, 'root', {
          rootAccessMethod,
          sudoUser,
          sudoPassword,
          useSavedPassword: sudoPassword.length === 0
        })
        onApplySnapshot(snapshot)
        setRootAccessDialog(null)
        setRootAccessDialogError(null)
      } catch (error) {
        reportOperationError(setRootAccessDialogError, '切换到 root 视角', error)
      } finally {
        rootAccessSubmittingRef.current = false
        setIsRootAccessSubmitting(false)
      }
    })()
  }

  const dismissRootAccessDialog = () => {
    if (rootAccessSubmittingRef.current) return
    setRootAccessDialog(null)
    setRootAccessDialogError(null)
    setIsRootAccessSubmitting(false)
    rootAccessSubmittingRef.current = false
  }

  const handleSubmitLocalNetworkCredentials = ({
    username: rawUsername,
    password
  }: {
    username: string
    password: string
  }) => {
    if (
      !desktopApi?.connectLocalNetworkShare ||
      !localNetworkCredentialsDialog ||
      localNetworkCredentialsSubmittingRef.current
    ) {
      return
    }

    const connectLocalNetworkShare = desktopApi.connectLocalNetworkShare
    const credentialsDialog = localNetworkCredentialsDialog
    const username = rawUsername.trim()
    if (!username || !password) {
      setLocalNetworkCredentialsDialogError(t.networkShareCredentialsFillRequired)
      return
    }

    localNetworkCredentialsSubmittingRef.current = true
    void (async () => {
      try {
        setIsLocalNetworkCredentialsSubmitting(true)
        setLocalNetworkCredentialsDialogError(null)
        const result = await connectLocalNetworkShare(credentialsDialog.path, username, password)
        if (result.kind === 'select-share') {
          setLocalNetworkShareDialog({
            path: result.path,
            username,
            password,
            shares: result.shares
          })
          setLocalNetworkCredentialsDialog(null)
          setLocalNetworkCredentialsDialogError(null)
          return
        }
        await openLocalDirectory(result.path, {
          promptForSmbCredentials: false,
          networkShareSource: {
            mountPath: result.path,
            remotePath: normalizeNetworkSharePath(credentialsDialog.path),
            hostPath: networkShareHostPath(credentialsDialog.path),
            shares: [],
            username,
            password
          }
        })
        setLocalNetworkCredentialsDialog(null)
        setLocalNetworkCredentialsDialogError(null)
      } catch (error) {
        setLocalNetworkCredentialsDialogError(formatError('连接 SMB 网络共享', error))
      } finally {
        localNetworkCredentialsSubmittingRef.current = false
        setIsLocalNetworkCredentialsSubmitting(false)
      }
    })()
  }

  const handleSubmitLocalNetworkShare = (share: string) => {
    if (
      !desktopApi?.connectLocalNetworkShare ||
      !localNetworkShareDialog ||
      localNetworkCredentialsSubmittingRef.current
    ) {
      return
    }

    if (!share) {
      setLocalNetworkShareDialogError(t.networkShareSelectRequired)
      return
    }

    const connectLocalNetworkShare = desktopApi.connectLocalNetworkShare
    const shareDialog = localNetworkShareDialog
    localNetworkCredentialsSubmittingRef.current = true
    void (async () => {
      try {
        setIsLocalNetworkCredentialsSubmitting(true)
        setLocalNetworkShareDialogError(null)
        const result = await connectLocalNetworkShare(
          shareDialog.path,
          shareDialog.username,
          shareDialog.password,
          share
        )
        if (result.kind !== 'connected') {
          throw new Error(t.networkShareSelectUnavailable)
        }
        await openLocalDirectory(result.path, {
          promptForSmbCredentials: false,
          networkShareSource: {
            mountPath: result.path,
            remotePath: joinNetworkSharePath(shareDialog.path, share),
            hostPath: normalizeNetworkSharePath(shareDialog.path),
            shares: shareDialog.shares,
            username: shareDialog.username,
            password: shareDialog.password
          }
        })
        setLocalNetworkShareDialog(null)
        setLocalNetworkShareDialogError(null)
      } catch (error) {
        setLocalNetworkShareDialogError(formatError('打开 SMB 共享文件夹', error))
      } finally {
        localNetworkCredentialsSubmittingRef.current = false
        setIsLocalNetworkCredentialsSubmitting(false)
      }
    })()
  }

  const dismissLocalNetworkCredentialsDialog = () => {
    if (localNetworkCredentialsSubmittingRef.current) return
    setLocalNetworkCredentialsDialog(null)
    setLocalNetworkCredentialsDialogError(null)
    setIsLocalNetworkCredentialsSubmitting(false)
    localNetworkCredentialsSubmittingRef.current = false
  }

  const dismissLocalNetworkShareDialog = () => {
    if (localNetworkCredentialsSubmittingRef.current) return
    setLocalNetworkShareDialog(null)
    setLocalNetworkShareDialogError(null)
    setIsLocalNetworkCredentialsSubmitting(false)
    localNetworkCredentialsSubmittingRef.current = false
  }

  const changeLocalNetworkCredentials = () => {
    if (!localNetworkShareDialog || localNetworkCredentialsSubmittingRef.current) return
    setLocalNetworkCredentialsDialog({ path: localNetworkShareDialog.path })
    setLocalNetworkCredentialsDialogError(null)
    setLocalNetworkShareDialog(null)
    setLocalNetworkShareDialogError(null)
  }

  return {
    changeLocalNetworkCredentials,
    dismissLocalNetworkCredentialsDialog,
    dismissLocalNetworkShareDialog,
    dismissRootAccessDialog,
    handleChooseUploadFiles,
    handleConfirmRootAccess,
    handleDownloadFiles,
    handleDownloadLocalNetworkFiles,
    handleDropUpload,
    handleRefreshWorkspace,
    handleSubmitLocalNetworkCredentials,
    handleSubmitLocalNetworkShare,
    handleToggleFollowShellCwd,
    handleToggleRemoteFileAccessMode,
    handleUploadFiles,
    uploadLocalPaths
  }
}
