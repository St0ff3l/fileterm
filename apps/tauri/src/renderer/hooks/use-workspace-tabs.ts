import { DIAGNOSTIC_SCOPES, writeDiagnosticLog } from '../lib/diagnostic-log'
import { useEffect, useMemo, useRef, useState } from 'react'
import {
  isDesktopOnlySession,
  type ConnectionProfile,
  type PaneFocusDirection,
  type SessionSnapshot
} from '@fileterm/core'
import { homeTabKey, sessionTabKey } from '../app/app-utils'
import { rememberSessionTab } from './session-tab-memory'
import type { SessionSendTarget } from '../features/common/session-send-targets'
import { setLocale, formatMessage, t } from '../i18n'
import type { OrderedTabEntry } from '../features/layout/tab-bar'
import type {
  LocalTab,
  ShortcutCloseConfirm,
  StoredMainTabUiState,
  TerminalDockSendState,
  WorkspaceTabsActionContext,
  UseWorkspaceTabsOptions,
  WorkspaceStageKind,
  WorkspaceTabContextMenu,
  WorkspaceNavigationDirection
} from './workspace-tabs-types'
import { createWorkspaceTabsSessionActions } from './workspace-tabs-session-actions'
import { createWorkspaceTabsContextActions } from './workspace-tabs-context-actions'
import { createWorkspaceTabsPaneActions } from './workspace-tabs-pane-actions'
import { readWorkspaceTabUiState, writeWorkspaceTabUiState } from './workspace-tab-ui-storage'
import {
  buildOrderedTabs,
  collectPaneLeafTabIds,
  createDefaultTerminalDockSendState,
  createInitialMainTabUiState,
  findFailedTabToAutoClose,
  formatSystemInfoTabTitle,
  formatVersionControlTabTitle,
  isDefaultPlaceholderHomeTab,
  isTemporarySshTab,
  parseStoredMainTabUiState,
  reconcileTabOrder,
  resolveFallbackHomeTabId,
  resolveSessionFailureDetail,
  uniqueItemsById,
  withPendingActiveTab,
  uniqueStrings
} from './workspace-tabs-utils'

export function useWorkspaceTabs({
  desktopApi,
  workspace: syncedWorkspace,
  isMainWorkspaceWindow,
  hasLoadedInitialSnapshot,
  autoCloseFailedHiddenTabs = false,
  serverManagementMode = false,
  locale,
  transferSidebarCollapsedByDefault,
  isBusy,
  newTabRequestVersion,
  splitPaneRequest,
  paneFocusRequest,
  onSnapshot,
  onBusyChange,
  onStatusMessage,
  onError,
  onCloseCurrentWindow,
  onRequestQuit
}: UseWorkspaceTabsOptions) {
  // A clicked tab shows at once; the backend round trip only confirms it.
  const [pendingActiveTabId, setPendingActiveTabId] = useState<string | null>(null)
  const workspace = useMemo(
    () => withPendingActiveTab(syncedWorkspace, pendingActiveTabId),
    [syncedWorkspace, pendingActiveTabId]
  )
  const initialMainTabUiState = createInitialMainTabUiState(isMainWorkspaceWindow, null)
  const [localTabs, setLocalTabs] = useState<LocalTab[]>(() => initialMainTabUiState.localTabs)
  const [activeLocalTabId, setActiveLocalTabId] = useState<string | null>(() => initialMainTabUiState.activeLocalTabId)
  const [nextHomeTabNumber, setNextHomeTabNumber] = useState(() => initialMainTabUiState.nextHomeTabNumber)
  const [tabOrder, setTabOrder] = useState<string[]>(() => initialMainTabUiState.tabOrder)
  const [hasHydratedMainTabUiState, setHasHydratedMainTabUiState] = useState(!isMainWorkspaceWindow)
  const [terminalDockSendStateByTabId, setTerminalDockSendStateByTabId] = useState<
    Record<string, TerminalDockSendState>
  >({})
  const [draggingTabKey, setDraggingTabKey] = useState<string | null>(null)
  const [tabContextMenu, setTabContextMenu] = useState<WorkspaceTabContextMenu | null>(null)
  const [shortcutCloseConfirm, setShortcutCloseConfirm] = useState<ShortcutCloseConfirm | null>(null)
  const [closingSessionTabIds, setClosingSessionTabIds] = useState<string[]>([])
  const [systemSidebarCollapsedByTabId, setSystemSidebarCollapsedByTabId] = useState<Record<string, boolean>>(
    () => initialMainTabUiState.systemSidebarCollapsedByTabId
  )

  const tabStateErrorRef = useRef(onError)
  tabStateErrorRef.current = onError
  const pendingHomeTabAddsRef = useRef(0)
  const tabActivationRequestRef = useRef(0)
  const localTabsRef = useRef(localTabs)
  const pendingHomeReplacementKeyRef = useRef<string | null>(null)
  const pendingProfileOpenIdRef = useRef<string | null>(null)
  const hasSanitizedStoredPlaceholderRef = useRef(false)
  const handledNewTabRequestVersionRef = useRef(0)
  const handledSplitPaneRequestIdRef = useRef(0)
  const handledPaneFocusRequestIdRef = useRef(0)
  const splitCurrentPaneRef = useRef<(direction: 'row' | 'column') => Promise<void>>(async () => {})
  const focusAdjacentPaneRef = useRef<(direction: PaneFocusDirection) => Promise<void>>(async () => {})

  useEffect(() => {
    localTabsRef.current = localTabs
  }, [localTabs])

  useEffect(() => {
    if (!desktopApi?.getUiStateItem || !isMainWorkspaceWindow) {
      setHasHydratedMainTabUiState(true)
      return
    }

    const uiStateApi = desktopApi
    let canceled = false

    async function hydrateMainTabUiState() {
      try {
        const raw = await readWorkspaceTabUiState(uiStateApi)
        const storedState = parseStoredMainTabUiState(raw)
        if (!storedState || canceled) {
          return
        }

        setLocalTabs(storedState.localTabs)
        setActiveLocalTabId(storedState.activeLocalTabId)
        setNextHomeTabNumber(storedState.nextHomeTabNumber)
        setTabOrder(storedState.tabOrder)
        setSystemSidebarCollapsedByTabId(storedState.systemSidebarCollapsedByTabId)
      } catch {
        // Fall back to the initial local tab state when persisted UI state cannot be read.
      } finally {
        if (!canceled) {
          setHasHydratedMainTabUiState(true)
        }
      }
    }

    void hydrateMainTabUiState()

    return () => {
      canceled = true
    }
  }, [desktopApi, isMainWorkspaceWindow])

  const closingSessionTabIdSet = useMemo(() => new Set(closingSessionTabIds), [closingSessionTabIds])
  // A launcher activates its tab outside the normal click handler, even from Home.
  useEffect(() => {
    if (isMainWorkspaceWindow && hasHydratedMainTabUiState && isTemporarySshTab(workspace.activeTabId)) {
      setActiveLocalTabId(null)
    }
  }, [hasHydratedMainTabUiState, isMainWorkspaceWindow, workspace.activeTabId])

  // 分屏 leaf tab id 集合：新建的 leaf 不在 tab bar 显示；持有 paneRoot 的
  // root tab 仍需保留，不能因为它也作为树中的第一个 leaf 而被误隐藏。
  const leafTabIds = useMemo(() => {
    const ids = new Set<string>()
    for (const tab of workspace.tabs) {
      if (tab.paneRoot) {
        for (const leafTabId of collectPaneLeafTabIds(tab.paneRoot)) {
          ids.add(leafTabId)
        }
        ids.delete(tab.id)
      }
    }
    return ids
  }, [workspace.tabs])
  const visibleWorkspaceTabs = useMemo(
    () =>
      uniqueItemsById(
        workspace.tabs.filter(
          (tab) =>
            !tab.isBackground && !closingSessionTabIdSet.has(tab.id) && !tab.paneRootTabId && !leafTabIds.has(tab.id)
        )
      ),
    [closingSessionTabIdSet, workspace.tabs, leafTabIds]
  )
  const backgroundWorkspaceTabs = useMemo(
    () =>
      uniqueItemsById(
        workspace.tabs.filter(
          (tab) =>
            tab.isBackground === true &&
            !closingSessionTabIdSet.has(tab.id) &&
            !tab.paneRootTabId &&
            !leafTabIds.has(tab.id)
        )
      ),
    [closingSessionTabIdSet, workspace.tabs, leafTabIds]
  )

  useEffect(() => {
    setLocale(locale)
    setLocalTabs((previousTabs) => {
      let changed = false
      const nextTabs = previousTabs.map((tab) => {
        if (tab.kind === 'transfers' || tab.kind === 'version-control') {
          const title =
            tab.kind === 'transfers' ? t.fileTransferWorkspace : formatVersionControlTabTitle(Boolean(tab.remote))
          if (tab.title === title) return tab
          changed = true
          return { ...tab, title }
        }
        if (tab.kind === 'home') {
          if (tab.title === t.untitledTab) {
            return tab
          }
          changed = true
          return { ...tab, title: t.untitledTab }
        }

        const sourceTabTitle =
          visibleWorkspaceTabs.find((entry) => entry.id === tab.sessionTabId)?.title ?? tab.sourceTabTitle
        const title = formatSystemInfoTabTitle(sourceTabTitle, tab.view)
        if (tab.sourceTabTitle === sourceTabTitle && tab.title === title) {
          return tab
        }
        changed = true
        return {
          ...tab,
          sourceTabTitle,
          title
        }
      })
      return changed ? nextTabs : previousTabs
    })
  }, [locale, visibleWorkspaceTabs])

  useEffect(() => {
    if (!isMainWorkspaceWindow || !hasLoadedInitialSnapshot || !hasHydratedMainTabUiState) {
      return
    }

    const allKeys = uniqueStrings([
      ...localTabs.map((tab) => homeTabKey(tab.id)),
      ...visibleWorkspaceTabs.map((tab) => sessionTabKey(tab.id))
    ])
    setTabOrder((previousOrder) =>
      reconcileTabOrder(previousOrder, allKeys, Boolean(pendingHomeReplacementKeyRef.current))
    )
  }, [
    hasHydratedMainTabUiState,
    hasLoadedInitialSnapshot,
    isMainWorkspaceWindow,
    localTabs,
    tabOrder,
    visibleWorkspaceTabs
  ])

  useEffect(() => {
    if (
      !isMainWorkspaceWindow ||
      !hasLoadedInitialSnapshot ||
      !hasHydratedMainTabUiState ||
      localTabs.length > 0 ||
      visibleWorkspaceTabs.length > 0
    ) {
      return
    }

    setLocalTabs([{ id: 'home-1', kind: 'home', title: t.untitledTab }])
    setActiveLocalTabId((current) => current ?? 'home-1')
    setTabOrder((previousOrder) =>
      previousOrder.includes('home:home-1') ? previousOrder : ['home:home-1', ...previousOrder]
    )
    setNextHomeTabNumber((current) => Math.max(current, 2))
  }, [
    hasHydratedMainTabUiState,
    hasLoadedInitialSnapshot,
    isMainWorkspaceWindow,
    localTabs.length,
    visibleWorkspaceTabs.length
  ])

  useEffect(() => {
    if (!isMainWorkspaceWindow || !hasLoadedInitialSnapshot || !hasHydratedMainTabUiState) {
      return
    }

    if (!hasSanitizedStoredPlaceholderRef.current) {
      hasSanitizedStoredPlaceholderRef.current = true
      const onlyPlaceholderHomeTab = localTabs.length === 1 && isDefaultPlaceholderHomeTab(localTabs[0]!)
      const hasRemoteSessions = visibleWorkspaceTabs.length > 0
      const isPlaceholderInactive = activeLocalTabId === null

      if (onlyPlaceholderHomeTab && hasRemoteSessions && isPlaceholderInactive) {
        setLocalTabs([])
        setTabOrder((previousOrder) => previousOrder.filter((key) => key !== 'home:home-1'))
        setNextHomeTabNumber(1)
        return
      }
    }

    const validSessionTabIds = new Set(visibleWorkspaceTabs.map((tab) => tab.id))
    const nextLocalTabs = localTabs.filter((tab) => tab.kind !== 'system' || validSessionTabIds.has(tab.sessionTabId))
    if (nextLocalTabs.length !== localTabs.length) {
      setLocalTabs(nextLocalTabs)
    }
    setActiveLocalTabId((current) => {
      if (current && nextLocalTabs.some((tab) => tab.id === current)) {
        return current
      }
      // A session activation is in flight (for example attaching a background
      // session); keep the home tab inactive so the incoming snapshot can open
      // the terminal on the first click.
      if (pendingActiveTabId) {
        return null
      }
      if (visibleWorkspaceTabs.length > 0) {
        return null
      }
      return resolveFallbackHomeTabId(nextLocalTabs, tabOrder)
    })
  }, [
    activeLocalTabId,
    hasHydratedMainTabUiState,
    hasLoadedInitialSnapshot,
    isMainWorkspaceWindow,
    localTabs,
    pendingActiveTabId,
    tabOrder,
    visibleWorkspaceTabs
  ])

  useEffect(() => {
    if (!hasLoadedInitialSnapshot || !hasHydratedMainTabUiState) {
      return
    }

    if (!isMainWorkspaceWindow || !desktopApi?.setUiStateItem) {
      return
    }

    const uiStateApi = desktopApi
    // Version control tabs hold live SSH identities and paths scoped to this window.
    const transientIds = new Set(localTabs.filter((tab) => tab.kind === 'version-control').map((tab) => tab.id))
    const transientKeys = new Set([...transientIds].map(homeTabKey))
    void writeWorkspaceTabUiState(
      uiStateApi,
      JSON.stringify({
        // PIDs are only meaningful for the current session.
        localTabs: localTabs
          .filter((tab) => !transientIds.has(tab.id))
          .map((tab) => (tab.kind === 'system' && tab.processRequest ? { ...tab, processRequest: undefined } : tab)),
        activeLocalTabId: activeLocalTabId && transientIds.has(activeLocalTabId) ? null : activeLocalTabId,
        nextHomeTabNumber,
        tabOrder: tabOrder.filter((key) => !transientKeys.has(key)),
        systemSidebarCollapsedByTabId
      } satisfies StoredMainTabUiState)
    ).catch((error: unknown) => tabStateErrorRef.current('保存标签状态', error))
  }, [
    activeLocalTabId,
    desktopApi,
    hasHydratedMainTabUiState,
    hasLoadedInitialSnapshot,
    isMainWorkspaceWindow,
    localTabs,
    nextHomeTabNumber,
    systemSidebarCollapsedByTabId,
    tabOrder
  ])

  useEffect(() => {
    setClosingSessionTabIds((current) => {
      const next = current.filter((tabId) => workspace.tabs.some((tab) => tab.id === tabId))
      return next.length === current.length ? current : next
    })
  }, [workspace.tabs])

  const activeLocalTab = activeLocalTabId ? (localTabs.find((tab) => tab.id === activeLocalTabId) ?? null) : null
  const visibleSessionTabOrder = uniqueStrings(tabOrder)
    .filter((key) => key.startsWith('session:'))
    .map((key) => key.slice('session:'.length))
    .filter((id) => visibleWorkspaceTabs.some((tab) => tab.id === id))
  const visibleActiveSessionTabId = activeLocalTab
    ? null
    : visibleWorkspaceTabs.some((tab) => tab.id === workspace.activeTabId)
      ? workspace.activeTabId
      : (visibleSessionTabOrder.at(-1) ?? visibleWorkspaceTabs.at(-1)?.id ?? null)
  // Every path that makes a tab active (click, new tab, reconnect, snapshot)
  // refreshes the per-server memory used when returning from the overview.
  useEffect(() => {
    const activeSessionTab = visibleWorkspaceTabs.find((tab) => tab.id === visibleActiveSessionTabId)
    if (activeSessionTab && !isTemporarySshTab(activeSessionTab.id)) {
      rememberSessionTab(activeSessionTab.id, activeSessionTab.profileId)
    }
  }, [visibleActiveSessionTabId, visibleWorkspaceTabs])
  const displayedSessionTabId = activeLocalTab
    ? activeLocalTab.kind === 'system'
      ? activeLocalTab.sessionTabId
      : null
    : visibleActiveSessionTabId
  const activeTab = displayedSessionTabId
    ? (visibleWorkspaceTabs.find((tab) => tab.id === displayedSessionTabId) ?? null)
    : null
  const activeProfile = activeTab
    ? (workspace.profiles.find((profile) => profile.id === activeTab.profileId) ?? null)
    : null
  const activeSession = activeTab ? (workspace.sessions[activeTab.id] ?? null) : null
  const activePaneTabId = activeTab?.paneRoot
    ? (workspace.activePaneTabIdByRoot?.[activeTab.id] ?? activeTab.id)
    : activeTab?.id
  const activePaneTab = activePaneTabId ? (workspace.tabs.find((tab) => tab.id === activePaneTabId) ?? activeTab) : null
  const activePaneSession = activePaneTab ? (workspace.sessions[activePaneTab.id] ?? null) : null
  const supportsTransferSidebar =
    activeTab?.sessionType === 'ssh' || activeTab?.sessionType === 'sftp' || activeTab?.sessionType === 'ftp'
  const defaultSidebarCollapsed =
    activeTab && supportsTransferSidebar
      ? (activeProfile?.transferSidebarCollapsedByDefault ??
        (transferSidebarCollapsedByDefault && (activeTab.sessionType === 'sftp' || activeTab.sessionType === 'ftp')))
      : isDesktopOnlySession(activeTab?.sessionType)
  const isSystemSidebarCollapsed = activeTab
    ? (systemSidebarCollapsedByTabId[activeTab.id] ?? defaultSidebarCollapsed)
    : false
  const setIsSystemSidebarCollapsed = (nextCollapsed: boolean) => {
    if (!activeTab) {
      return
    }

    const tabId = activeTab.id
    const defaultCollapsed = defaultSidebarCollapsed
    writeDiagnosticLog(
      'INFO',
      DIAGNOSTIC_SCOPES.monitoring,
      `sidebar collapse requested tab_id=${tabId} previous_collapsed=${isSystemSidebarCollapsed} requested_collapsed=${nextCollapsed}`,
      desktopApi
    )
    setSystemSidebarCollapsedByTabId((currentByTabId) => {
      const currentCollapsed = currentByTabId[tabId] ?? defaultCollapsed
      if (currentCollapsed === nextCollapsed) {
        return currentByTabId
      }
      if (nextCollapsed === defaultCollapsed) {
        const nextByTabId = { ...currentByTabId }
        delete nextByTabId[tabId]
        return nextByTabId
      }
      return { ...currentByTabId, [tabId]: nextCollapsed }
    })
  }
  const workspaceStageKind: WorkspaceStageKind =
    activeLocalTab?.kind ?? (activeTab && activeSession ? 'session' : 'home')
  const isHomeWorkspaceVisible = workspaceStageKind === 'home'
  const isActiveRemoteSessionConnected = Boolean(activeTab && activeSession?.connected)
  const showSidebar =
    activeLocalTab?.kind !== 'transfers' &&
    activeTab !== null &&
    activeSession !== null &&
    !isHomeWorkspaceVisible &&
    !isDesktopOnlySession(activeTab.sessionType)
  const effectiveActiveLocalTabId =
    activeLocalTab?.id ?? (isHomeWorkspaceVisible ? resolveFallbackHomeTabId(localTabs, tabOrder) : null)
  const activePaneProfile = activePaneTab
    ? (workspace.profiles.find((profile) => profile.id === activePaneTab.profileId) ?? null)
    : null
  const activeWorkspaceOrderKey = activeLocalTab
    ? homeTabKey(activeLocalTab.id)
    : activeTab
      ? sessionTabKey(activeTab.id)
      : 'empty'
  const previousWorkspaceOrderKeyRef = useRef(activeWorkspaceOrderKey)
  const workspaceNavDirectionRef = useRef<WorkspaceNavigationDirection>('down')

  const workspaceNavDirection = useMemo<WorkspaceNavigationDirection>(() => {
    const previousKey = previousWorkspaceOrderKeyRef.current
    if (previousKey === activeWorkspaceOrderKey) {
      return workspaceNavDirectionRef.current
    }
    const previousIndex = tabOrder.indexOf(previousKey)
    const nextIndex = tabOrder.indexOf(activeWorkspaceOrderKey)
    return previousIndex >= 0 && nextIndex >= 0 && nextIndex < previousIndex ? 'up' : 'down'
  }, [activeWorkspaceOrderKey, tabOrder])

  useEffect(() => {
    if (previousWorkspaceOrderKeyRef.current !== activeWorkspaceOrderKey) {
      previousWorkspaceOrderKeyRef.current = activeWorkspaceOrderKey
      workspaceNavDirectionRef.current = workspaceNavDirection
    }
  }, [activeWorkspaceOrderKey, workspaceNavDirection])

  const orderedTabs = useMemo<OrderedTabEntry[]>(
    () =>
      buildOrderedTabs(tabOrder, localTabs, visibleWorkspaceTabs, {
        // While a home tab is being replaced, the new session key is written
        // into tabOrder in the same commit. Do not append it before that, or
        // the tab bar briefly shows both the old home tab and the new session.
        deferMissingSessionTabs: Boolean(pendingHomeReplacementKeyRef.current)
      }),
    [localTabs, tabOrder, visibleWorkspaceTabs]
  )

  const sessionSendTargets = useMemo<SessionSendTarget[]>(
    () =>
      orderedTabs.flatMap((entry, index) => {
        if (entry.kind !== 'session' || entry.tab.sessionType !== 'ssh') {
          return []
        }

        const session = workspace.sessions[entry.tab.id]
        if (!session?.connected) {
          return []
        }

        return [
          {
            tabId: entry.tab.id,
            index: index + 1,
            title: entry.tab.title,
            label: `${index + 1} ${entry.tab.title}`,
            isCurrent: entry.tab.id === activeTab?.id
          }
        ]
      }),
    [activeTab?.id, orderedTabs, workspace.sessions]
  )

  const activeTerminalDockSendState = activePaneTab
    ? (terminalDockSendStateByTabId[activePaneTab.id] ?? createDefaultTerminalDockSendState())
    : createDefaultTerminalDockSendState()

  useEffect(() => {
    if (!hasLoadedInitialSnapshot) {
      return
    }

    const validTabIds = new Set(workspace.tabs.map((tab) => tab.id))
    setTerminalDockSendStateByTabId((current) => {
      const next = Object.fromEntries(Object.entries(current).filter(([tabId]) => validTabIds.has(tabId)))
      return Object.keys(next).length === Object.keys(current).length ? current : next
    })
    setSystemSidebarCollapsedByTabId((current) => {
      const next = Object.fromEntries(Object.entries(current).filter(([tabId]) => validTabIds.has(tabId)))
      return Object.keys(next).length === Object.keys(current).length ? current : next
    })
  }, [hasLoadedInitialSnapshot, visibleWorkspaceTabs, workspace.tabs])

  useEffect(() => {
    const availableTargetIds = new Set(sessionSendTargets.map((target) => target.tabId))
    setTerminalDockSendStateByTabId((current) => {
      let changed = false
      const next = Object.fromEntries(
        Object.entries(current).map(([tabId, state]) => {
          const selectedTabIds = state.selectedTabIds.filter((targetTabId) => availableTargetIds.has(targetTabId))
          if (selectedTabIds.length !== state.selectedTabIds.length) {
            changed = true
            return [tabId, { ...state, selectedTabIds }]
          }
          return [tabId, state]
        })
      )
      return changed ? next : current
    })
  }, [sessionSendTargets])

  const sessionActionContext: WorkspaceTabsActionContext = {
    desktopApi,
    workspace,
    orderedTabs,
    isMainWorkspaceWindow,
    hasLoadedInitialSnapshot,
    serverManagementMode,
    isBusy,
    newTabRequestVersion,
    splitPaneRequest,
    paneFocusRequest,
    onSnapshot,
    onBusyChange,
    onStatusMessage,
    onError,
    onCloseCurrentWindow,
    onRequestQuit,
    localTabs,
    setLocalTabs,
    activeLocalTabId,
    setActiveLocalTabId,
    setPendingActiveTabId,
    tabActivationRequestRef,
    nextHomeTabNumber,
    setNextHomeTabNumber,
    tabOrder,
    setTabOrder,
    visibleWorkspaceTabs,
    visibleActiveSessionTabId,
    activeLocalTab,
    activeTab,
    activePaneTab,
    isHomeWorkspaceVisible,
    activeLocalTabIdForUi: effectiveActiveLocalTabId,
    hasHydratedMainTabUiState,
    activeTerminalDockSendState,
    sessionSendTargets,
    setTerminalDockSendStateByTabId,
    setClosingSessionTabIds,
    shortcutCloseConfirm,
    setShortcutCloseConfirm,
    tabContextMenu,
    setTabContextMenu,
    draggingTabKey,
    setDraggingTabKey,
    localTabsRef,
    pendingHomeReplacementKeyRef,
    pendingProfileOpenIdRef
  }
  const {
    activateManagementHome,
    activateSessionTab,
    applySnapshot,
    attachBackgroundSession,
    closeBackgroundSession,
    closeHomeTabs,
    closeSessionTabById,
    connectProfile,
    consumePendingProfileOpen,
    detachSessionToBackground,
    disconnectSessionTab,
    openLocalTerminal,
    openProfile,
    reconnectSessionTab,
    sendTerminalCommand,
    updateTerminalDockSendState,
    updateTerminalDockSelectedTabIds,
    updateTerminalDockSendScope
  } = createWorkspaceTabsSessionActions(sessionActionContext)

  useEffect(() => {
    consumePendingProfileOpen()
  }, [hasHydratedMainTabUiState, hasLoadedInitialSnapshot, isMainWorkspaceWindow])

  // Connections started from the server-management overview stay off-screen;
  // close a failed attempt instead of keeping an invisible tab around.
  const autoCloseRequestedTabIdsRef = useRef(new Set<string>())
  useEffect(() => {
    if (
      !autoCloseFailedHiddenTabs ||
      !isMainWorkspaceWindow ||
      !hasLoadedInitialSnapshot ||
      !hasHydratedMainTabUiState
    ) {
      return
    }

    const pendingTabIds = autoCloseRequestedTabIdsRef.current
    const liveTabIds = new Set(workspace.tabs.map((tab) => tab.id))
    for (const tabId of pendingTabIds) {
      if (!liveTabIds.has(tabId)) {
        pendingTabIds.delete(tabId)
      }
    }

    const failedTab = findFailedTabToAutoClose(
      workspace.tabs,
      workspace.sessions,
      displayedSessionTabId,
      closingSessionTabIdSet
    )
    if (!failedTab || pendingTabIds.has(failedTab.id)) {
      return
    }

    pendingTabIds.add(failedTab.id)
    const detail = resolveSessionFailureDetail(workspace.sessions[failedTab.id]?.terminalTranscript)
    onStatusMessage(
      formatMessage(t.connectionFailedTabAutoClosed, {
        title: failedTab.title || t.untitledTab,
        error: detail || t.disconnected
      })
    )
    void closeSessionTabById(failedTab.id)
  }, [
    autoCloseFailedHiddenTabs,
    closingSessionTabIdSet,
    displayedSessionTabId,
    hasHydratedMainTabUiState,
    hasLoadedInitialSnapshot,
    isMainWorkspaceWindow,
    onStatusMessage,
    workspace.sessions,
    workspace.tabs
  ])

  // ==========================================
  // 分屏（Split Pane）操作
  // ==========================================

  /** 基于指定 pane 新建独立 SSH session 或本地 PTY，不共享运行时。 */
  const paneActions = createWorkspaceTabsPaneActions(sessionActionContext)
  const { activatePane, closePane, focusAdjacentPane, setPaneWeights, splitCurrentPane, splitPane } = paneActions
  const contextActions = createWorkspaceTabsContextActions({
    ...sessionActionContext,
    activateManagementHome,
    activateSessionTab,
    ...paneActions,
    closeHomeTabs,
    closeSessionTabById,
    applySnapshot,
    openLocalTerminal,
    openProfile,
    reconnectSessionTab,
    disconnectSessionTab
  })
  const {
    activateHomeTab,
    addHomeTab: addHomeTabNow,
    addHomeTabs,
    closeActiveWorkspaceItem,
    closeHomeTab,
    closeSessionTab,
    confirmShortcutClose,
    dismissShortcutCloseConfirm,
    handleTabContextAction,
    openSystemInfo,
    openNetworkConnections,
    openProcesses,
    openFileTransfers,
    openVersionControl,
    returnTabToHome,
    openTabContextMenu,
    closeTabContextMenu,
    startTabDrag,
    enterDraggedTab,
    endTabDrag
  } = contextActions

  const addHomeTab = () => {
    if (isMainWorkspaceWindow && !hasHydratedMainTabUiState) {
      pendingHomeTabAddsRef.current += 1
      return
    }
    addHomeTabNow()
  }

  useEffect(() => {
    if (
      isMainWorkspaceWindow &&
      newTabRequestVersion !== 0 &&
      newTabRequestVersion !== handledNewTabRequestVersionRef.current
    ) {
      pendingHomeTabAddsRef.current += Math.max(1, newTabRequestVersion - handledNewTabRequestVersionRef.current)
      handledNewTabRequestVersionRef.current = newTabRequestVersion
    }
    if (!hasHydratedMainTabUiState || pendingHomeTabAddsRef.current === 0) return
    const count = pendingHomeTabAddsRef.current
    pendingHomeTabAddsRef.current = 0
    addHomeTabs(count)
  }, [addHomeTabs, hasHydratedMainTabUiState, isMainWorkspaceWindow, newTabRequestVersion])

  useEffect(() => {
    splitCurrentPaneRef.current = splitCurrentPane
  })

  useEffect(() => {
    focusAdjacentPaneRef.current = focusAdjacentPane
  })

  useEffect(() => {
    if (!isMainWorkspaceWindow || !splitPaneRequest || splitPaneRequest.id === handledSplitPaneRequestIdRef.current) {
      return
    }

    handledSplitPaneRequestIdRef.current = splitPaneRequest.id
    void splitCurrentPaneRef.current(splitPaneRequest.direction)
  }, [splitPaneRequest, isMainWorkspaceWindow])

  useEffect(() => {
    if (!isMainWorkspaceWindow || !paneFocusRequest || paneFocusRequest.id === handledPaneFocusRequestIdRef.current) {
      return
    }

    handledPaneFocusRequestIdRef.current = paneFocusRequest.id
    void focusAdjacentPaneRef.current(paneFocusRequest.direction)
  }, [paneFocusRequest, isMainWorkspaceWindow])

  return {
    localTabs,
    activeLocalTabId,
    nextHomeTabNumber,
    tabOrder,
    hasHydratedMainTabUiState,
    terminalDockSendStateByTabId,
    activeTerminalDockSendState,
    draggingTabKey,
    tabContextMenu,
    shortcutCloseConfirm,
    closingSessionTabIds,
    isSystemSidebarCollapsed,
    setIsSystemSidebarCollapsed,
    visibleWorkspaceTabs,
    backgroundWorkspaceTabs,
    visibleActiveSessionTabId,
    displayedSessionTabId,
    activeLocalTab,
    activeTab,
    activeSession: activeSession as SessionSnapshot | null,
    activeProfile: activeProfile as ConnectionProfile | null,
    activePaneTab,
    activePaneSession: activePaneSession as SessionSnapshot | null,
    activePaneProfile: activePaneProfile as ConnectionProfile | null,
    workspaceStageKind,
    isHomeWorkspaceVisible,
    isActiveRemoteSessionConnected,
    showSidebar,
    effectiveActiveLocalTabId,
    activeWorkspaceOrderKey,
    workspaceNavDirection,
    orderedTabs,
    sessionSendTargets,
    connectProfile,
    openProfile,
    openLocalTerminal,
    activateSessionTab,
    attachBackgroundSession,
    detachSessionToBackground,
    closeBackgroundSession,
    reconnectSessionTab,
    disconnectSessionTab,
    closeSessionTab,
    closeCanceledTemporaryTab: (tabId: string) => {
      if (isTemporarySshTab(tabId)) {
        void closeSessionTabById(tabId).catch((error) => onError('关闭临时 SSH 标签', error))
      }
    },
    activateHomeTab,
    addHomeTab,
    openSystemInfo,
    openNetworkConnections,
    openProcesses,
    openFileTransfers,
    openVersionControl,
    returnTabToHome,
    closeHomeTab,
    closeActiveWorkspaceItem,
    dismissShortcutCloseConfirm,
    confirmShortcutClose,
    handleTabContextAction,
    openTabContextMenu,
    closeTabContextMenu,
    startTabDrag,
    enterDraggedTab,
    endTabDrag,
    updateTerminalDockSendState,
    updateTerminalDockSendScope,
    updateTerminalDockSelectedTabIds,
    sendTerminalCommand,
    splitPane,
    splitCurrentPane,
    closePane,
    activatePane,
    setPaneWeights
  }
}

export type UseWorkspaceTabsResult = ReturnType<typeof useWorkspaceTabs>
