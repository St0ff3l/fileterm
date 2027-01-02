import './app-main-workspace.css'
import {
  useCallback,
  useEffect,
  useEffectEvent,
  useMemo,
  useRef,
  useState,
  type CSSProperties,
  type MouseEvent
} from 'react'
import {
  DEFAULT_UI_ZOOM_PERCENT,
  MAX_UI_ZOOM_PERCENT,
  MIN_UI_ZOOM_PERCENT,
  UI_ZOOM_PERCENT_STEP,
  isDesktopOnlySession
} from '@fileterm/core'
import { setHostToolsMinimumWidth } from '../../../bridge/tauri-api'
import { AiCopilotPanel } from '../ai/ai-copilot-panel'
import { CloseButton } from '../common/close-button'
import { SidebarToggle } from '../../components/common/sidebar-toggle/sidebar-toggle'
import { SystemSidebarShell } from '../system/system-sidebar-shell'
import { resolveMonitoringSource } from '../system/shared-monitoring'
import { TransferCenterHost } from '../transfers/transfer-center-host'
import { KeepAliveWorkspaceStage } from '../workspace/workspace-stage'
import { VersionControlTabs } from '../workspace/version-control-tabs'
import { getHomeBrandContent, TabBar, type TabBarProps, type TabContextTarget } from './tab-bar'
import type { AppViewModel } from './app-view-model'
import { WindowMenubar } from './window-menubar'
import { HostRail } from './host-rail'
import { entryHostGroupKey, sessionHostGroupKey } from './host-groups'
import { useWorkspaceTabShortcuts } from './use-workspace-tab-shortcuts'
import {
  COLLAPSED_SIDEBAR_WIDTH,
  DEFAULT_SIDEBAR_WIDTH,
  WING_GAP,
  STATUS_MESSAGE_TIMEOUT_MS,
  getWorkspacePaneWidths
} from '../../app/app-shell-utils'
import { t, setLocale } from '../../i18n'
import { APP_EVENT, onAppEvent } from '../../lib/app-events'
import { resolveSshJumpRoute } from '../../app/ssh-jump-route'
import { isTemporarySshTab } from '../../hooks/workspace-tabs-utils'
import type { ServerManagementNavigation, ServerManagementPage } from '../server-management/server-management-types'
import { HostToolsWing, useHostToolsWing } from './host-tools-wing'

// Keep the host-tools entry available while the host panel is being previewed.
function isHostToolsEntryVisible(): boolean {
  return true
}

export function AppMainWorkspace({ model }: { model: AppViewModel }) {
  const [isHostRailCollapsed, setIsHostRailCollapsed] = useState(false)
  const [dismissedInteractiveGatewayNoticeTabId, setDismissedInteractiveGatewayNoticeTabId] = useState<string | null>(
    null
  )
  const { shell, workspace: workspaceState, data, resize, usesCustomWindowChrome } = model
  const {
    workspace,
    desktopApi,
    error,
    setError,
    isBusy,
    isMaximized,
    themeMode,
    themeConfig,
    customThemes,
    settingsUiPreferences,
    locale,
    setLocaleState,
    terminalZoomLocked,
    setTerminalZoomLocked,
    uiZoomLocked,
    setUiZoomLocked,
    setUiZoomPercent,
    filePanelRememberRatio,
    sidebarWidth,
    setSidebarWidth,
    workspaceMode,
    compactTabBar,
    maskConnectionAddresses,
    aiCopilotWidth,
    isResizingSidebar,
    isResizingAiCopilot,
    isAiCopilotOpen,
    setIsAiCopilotOpen,
    setSettingsInitialTab,
    sessionSecurity
  } = shell
  useEffect(() => onAppEvent(APP_EVENT.commandHistoryError, setError), [setError])
  const [serverManagementPage, setServerManagementPage] = useState<ServerManagementPage>('overview')
  const [serverManagementFolderId, setServerManagementFolderId] = useState<string | null>(null)
  const {
    isWorkspaceTransitionActive,
    visibleWorkspaceTabs,
    backgroundWorkspaceTabs,
    activeLocalTab,
    visibleActiveSessionTabId,
    activeTab,
    addHomeTab,
    isHomeWorkspaceVisible,
    activeSession,
    activeProfile,
    activePaneTab,
    activePaneSession,
    effectiveActiveLocalTabId,
    workspaceNavDirection,
    orderedTabs,
    sessionSendTargets,
    activeTerminalDockSendState,
    updateTerminalDockSendScope,
    updateTerminalDockSelectedTabIds,
    sendTerminalCommand,
    connectProfile,
    openProfile,
    openLocalTerminal,
    activateSessionTab,
    attachBackgroundSession,
    detachSessionToBackground,
    closeBackgroundSession,
    reconnectSessionTab,
    disconnectSessionTab,
    openTabContextMenu,
    startTabDrag,
    enterDraggedTab,
    endTabDrag,
    activateHomeTab,
    closeHomeTab,
    closeSessionTab,
    openSystemInfo,
    openNetworkConnections,
    openProcesses,
    openFileTransfers,
    openVersionControl,
    returnTabToHome,
    splitPane,
    closePane,
    closeActiveWorkspaceItem,
    activatePane,
    setPaneWeights,
    setIsSystemSidebarCollapsed,
    activeFilePanelHeight,
    activeFilePanelRatio,
    activeFilePanelSnapTarget,
    activeWorkspaceFocusKey,
    activeSidebarWidth,
    setActiveSidebarWidth,
    isWorkspaceFocusMode,
    activeWorkspaceView,
    activeCommandPaneWidth,
    activeSidebarMetrics,
    activeSidebarMetricOrder,
    isResourceMonitoringAvailable,
    shouldShowSystemSidebar,
    hasDesktopSystemSidebar,
    isSystemSidebarCollapsed,
    aiCopilotTargetTab,
    aiCopilotTargetSession,
    isAiCopilotAvailable,
    shouldShowAiCopilot,
    setActiveFilePanelHeight,
    commitActiveFilePanelRatio,
    commitActiveFilePanelSnapTarget,
    setActiveCommandPaneWidth,
    isLocalTerminalWorkspace,
    localPanePath,
    remoteFileAccessMode,
    isRemoteDirectoryLoading,
    isWorkspaceRefreshing,
    canPasteIntoLocal,
    canPasteIntoRemote,
    localCutPaths,
    remoteCutPaths,
    clipboardStatusText,
    copyItems,
    cutItems,
    clearCutState,
    handleChooseUploadFiles,
    handleDownloadFiles,
    handleDownloadLocalNetworkFiles,
    handleDropUpload,
    handleOpenLocalItem,
    handleOpenLocalPath,
    handleBackToLocalComputer,
    handleOpenRemoteItem,
    handleOpenRemotePath,
    handlePasteIntoPane,
    requestChangePermissions,
    requestDelete,
    requestNewFile,
    requestNewFolder,
    handleQuickDelete,
    requestRename,
    handleToggleFollowShellCwd,
    handleToggleRemoteFileAccessMode,
    handleRefreshWorkspace,
    handleUploadFiles,
    launchLocalAgent,
    openCommandManager
  } = workspaceState
  const {
    executeCommandTemplate,
    saveCommandTemplate,
    deleteCommandTemplate,
    createCommandFolder,
    deleteCommandFolder,
    updateCommandFolder,
    updateCommandOrder,
    handleDeleteProfile,
    setProfileFilePaneMode,
    createConnectionFolder,
    deleteConnectionFolder,
    updateConnectionFolder,
    updateConnectionOrder,
    openLogsDirectory
  } = data
  const { startSidebarResize, startHostRailResize, isResizingHostRail, startAiCopilotResize } = resize

  const isInteractiveGatewayRoutePending =
    activeSession?.resourceMonitoringUnavailableReason === 'interactive-gateway-target-route-required'
  const interactiveGatewayNoticeTabId = isInteractiveGatewayRoutePending ? (activeTab?.id ?? null) : null
  const isInteractiveGatewayNoticeVisible =
    interactiveGatewayNoticeTabId !== null && dismissedInteractiveGatewayNoticeTabId !== interactiveGatewayNoticeTabId

  useEffect(() => {
    if (!interactiveGatewayNoticeTabId || !isInteractiveGatewayNoticeVisible) {
      return
    }
    const timeoutId = window.setTimeout(() => {
      setDismissedInteractiveGatewayNoticeTabId((current) =>
        current === interactiveGatewayNoticeTabId ? current : interactiveGatewayNoticeTabId
      )
    }, STATUS_MESSAGE_TIMEOUT_MS)
    return () => window.clearTimeout(timeoutId)
  }, [interactiveGatewayNoticeTabId, isInteractiveGatewayNoticeVisible])

  useEffect(() => {
    if (interactiveGatewayNoticeTabId || !activeTab?.id) {
      return
    }
    setDismissedInteractiveGatewayNoticeTabId((current) => (current === activeTab.id ? null : current))
  }, [activeTab?.id, interactiveGatewayNoticeTabId])

  const isVersionControlActive = activeLocalTab?.kind === 'version-control'
  const openLocalVersionControl = desktopApi?.isDesktop
    ? () => openVersionControl({ type: 'local', path: workspaceState.isLocalNetworkShare ? '' : shell.localPath })
    : undefined
  const isDesktopSessionWorkspace =
    isVersionControlActive || (!isHomeWorkspaceVisible && isDesktopOnlySession(activeTab?.sessionType))
  const showHostTools = isHostToolsEntryVisible() && !sessionSecurity.isLocked && !isDesktopSessionWorkspace
  const hostTools = useHostToolsWing(
    isHomeWorkspaceVisible || isDesktopSessionWorkspace,
    (error) => shell.reportError('host-tools', error),
    // With the Copilot open the wing's divider resizes it, not the terminal.
    shouldShowAiCopilot ? { width: aiCopilotWidth, onResize: shell.setAiCopilotWidth } : undefined,
    resize.syncViewportWidth
  )
  const { closeActiveRequestVersion } = shell
  const handledCloseActiveRequestVersion = useRef(0)
  const closeActiveItemFromShortcut = useEffectEvent(() => {
    if (showHostTools && hostTools.open) {
      void hostTools.toggle()
      return
    }
    if (showHostTools && hostTools.pending) return
    void closeActiveWorkspaceItem()
  })
  useEffect(() => {
    if (closeActiveRequestVersion === handledCloseActiveRequestVersion.current) return
    handledCloseActiveRequestVersion.current = closeActiveRequestVersion
    closeActiveItemFromShortcut()
  }, [closeActiveRequestVersion])
  const isServerManagementMode = workspaceMode === 'server-management'
  const managementHomeBrandContent =
    isServerManagementMode && usesCustomWindowChrome
      ? getHomeBrandContent(desktopApi?.appName, desktopApi?.appVersion)
      : undefined
  const preferredSidebarWidth = isSystemSidebarCollapsed
    ? 44
    : isServerManagementMode && !isHomeWorkspaceVisible
      ? activeSidebarWidth
      : resize.expandedSidebarWidth
  const showWorkspaceLeftFrame =
    !isServerManagementMode &&
    (isLocalTerminalWorkspace || activeLocalTab?.kind === 'transfers' || isDesktopSessionWorkspace)
  const shellRef = useRef<HTMLDivElement>(null)
  const wasWorkspaceLeftFrameRef = useRef(showWorkspaceLeftFrame)
  const enteringHomeFromFrame = wasWorkspaceLeftFrameRef.current && isHomeWorkspaceVisible && !isServerManagementMode

  useEffect(() => {
    wasWorkspaceLeftFrameRef.current = showWorkspaceLeftFrame
    const shell = shellRef.current
    if (!shell || !enteringHomeFromFrame) return
    void shell.offsetWidth
    let frameId = 0
    let innerFrameId = 0
    frameId = window.requestAnimationFrame(() => {
      innerFrameId = window.requestAnimationFrame(() => {
        shell.classList.remove('is-entering-home-from-frame')
      })
    })
    return () => {
      if (frameId) window.cancelAnimationFrame(frameId)
      if (innerFrameId) window.cancelAnimationFrame(innerFrameId)
      shell.classList.remove('is-entering-home-from-frame')
    }
  }, [enteringHomeFromFrame, showWorkspaceLeftFrame])
  const showTerminalRightFrame = !isHomeWorkspaceVisible && !isServerManagementMode && !shouldShowAiCopilot
  const activeJumpHosts =
    activeProfile?.type === 'ssh' ? resolveSshJumpRoute(activeProfile, workspace.profiles).jumpHosts : []
  const hostToolTab = activePaneTab ?? activeTab
  const hostToolSession = activePaneSession ?? activeSession
  const hostToolTarget =
    !isHomeWorkspaceVisible &&
    hostToolTab?.sessionType === 'ssh' &&
    hostToolSession?.connected &&
    hostToolSession.deviceMode !== 'network-device' &&
    hostToolSession.capabilities?.shellIntegration &&
    hostToolSession.aiSessionRevision
      ? {
          tabId: hostToolTab.id,
          revision: hostToolSession.aiSessionRevision,
          title: hostToolTab.title,
          sshUser: hostToolSession.loginUser,
          hasSavedSudoPassword: workspace.profiles.some(
            (profile) => profile.id === hostToolTab.profileId && profile.type === 'ssh' && profile.hasSavedSudoPassword
          )
        }
      : null
  const activeRouteTarget = activeJumpHosts.length && activeProfile?.type === 'ssh' ? activeProfile : undefined
  // Home and session titlebars share the expanded sidebar's live width.
  // A collapsed sidebar keeps enough titlebar space for the native window controls.
  // Management mode keeps the server navigator on the left and live system info on the right.
  const showHostRail = isServerManagementMode
  const toolsOpen = showHostTools && hostTools.open
  const activeWingWidth = toolsOpen ? hostTools.width : 0
  const effectiveViewportWidth =
    !toolsOpen && hostTools.lockedWorkspaceWidth != null
      ? Math.min(resize.viewportWidth, hostTools.lockedWorkspaceWidth)
      : resize.viewportWidth
  const paneWidths = getWorkspacePaneWidths({
    viewportWidth: effectiveViewportWidth,
    hostRailWidth: showHostRail ? (isHostRailCollapsed ? COLLAPSED_SIDEBAR_WIDTH : sidebarWidth) : 0,
    systemSidebarWidth: shouldShowSystemSidebar ? preferredSidebarWidth : 0,
    copilotWidth: shouldShowAiCopilot ? aiCopilotWidth : 0,
    wingWidth: activeWingWidth,
    workspaceWidthBeforeExpansion: toolsOpen && hostTools.expanded ? hostTools.workspaceWidthBeforeExpansion : null
  })
  const hostToolsMinimumWidth = toolsOpen ? Math.ceil(paneWidths.minimumWidth * (window.devicePixelRatio || 1)) : 0
  useEffect(() => {
    void setHostToolsMinimumWidth(hostToolsMinimumWidth).catch(() => undefined)
  }, [hostToolsMinimumWidth])
  const resolvedSidebarWidth = shouldShowSystemSidebar ? paneWidths.systemWidth : preferredSidebarWidth
  const activeLocalEntry =
    activeLocalTab && activeLocalTab.kind !== 'home'
      ? (orderedTabs.find((entry) => entry.kind === 'local' && entry.id === activeLocalTab.id) ?? null)
      : null
  const activeSessionGroupKey = activeTab
    ? sessionHostGroupKey(activeTab)
    : activeLocalEntry
      ? entryHostGroupKey(activeLocalEntry, visibleWorkspaceTabs)
      : null
  const tabBarEntries =
    isServerManagementMode && activeSessionGroupKey !== null
      ? orderedTabs.filter((entry) =>
          entry.kind === 'session'
            ? sessionHostGroupKey(entry.tab) === activeSessionGroupKey
            : entry.tabKind !== 'home' && entryHostGroupKey(entry, visibleWorkspaceTabs) === activeSessionGroupKey
        )
      : isServerManagementMode
        ? orderedTabs.filter((entry) => entry.kind === 'local' && entry.tabKind === 'version-control')
        : orderedTabs
  const brandWidth = showHostRail
    ? isHostRailCollapsed
      ? DEFAULT_SIDEBAR_WIDTH
      : paneWidths.hostWidth
    : isSystemSidebarCollapsed
      ? DEFAULT_SIDEBAR_WIDTH
      : resolvedSidebarWidth
  const activateSession = (tabId: string) => {
    void activateSessionTab(tabId)
  }
  const addTabToActiveGroup = () => {
    if (!activeTab) return
    if (isTemporarySshTab(activeTab.id)) return navigateServerManagementPage('overview')
    if (activeTab.sessionType === 'local') void openLocalTerminal()
    else void openProfile(activeTab.profileId)
  }
  const navigateServerManagementPage = useCallback(
    (page: ServerManagementPage, folderId?: string | null) => {
      setServerManagementPage(page)
      if (page === 'overview') setServerManagementFolderId(folderId ?? null)
      if (activeLocalTab?.kind === 'home') return
      const homeTab = orderedTabs.find((entry) => entry.kind === 'local' && entry.tabKind === 'home')
      if (homeTab?.kind === 'local') void activateHomeTab(homeTab.id)
      else addHomeTab()
    },
    [activeLocalTab?.kind, activateHomeTab, addHomeTab, orderedTabs]
  )
  const serverManagementNavigation = useMemo<ServerManagementNavigation>(
    () => ({
      page: serverManagementPage,
      selectedFolderId: serverManagementFolderId,
      navigate: navigateServerManagementPage
    }),
    [navigateServerManagementPage, serverManagementFolderId, serverManagementPage]
  )
  const addTab = isServerManagementMode ? addTabToActiveGroup : addHomeTab
  useWorkspaceTabShortcuts({
    onAddTab: isServerManagementMode && !activeTab ? openLocalTerminal : addTab,
    onClose: () => void desktopApi?.requestCloseCurrentWindow(),
    onQuit: shell.requestQuitApp,
    tabs: tabBarEntries,
    activeKey: effectiveActiveLocalTabId
      ? `home:${effectiveActiveLocalTabId}`
      : visibleActiveSessionTabId
        ? `session:${visibleActiveSessionTabId}`
        : null,
    onActivateHome: activateHomeTab,
    onActivateSession: activateSession
  })
  // Sessions on one machine share a collector, so machine info shows the collecting tab's samples.
  const monitoringSource = resolveMonitoringSource(activeTab?.id ?? null, workspace.sessions)
  const tabBarProps: Omit<TabBarProps, 'homeBrandContent'> = {
    canLockNow:
      sessionSecurity.status === 'ready' &&
      sessionSecurity.settings?.hasLockPassword === true &&
      !sessionSecurity.isLocked,
    onLockNow: sessionSecurity.lockNow,
    activeHomeTabId: effectiveActiveLocalTabId,
    activeSessionTabId: visibleActiveSessionTabId,
    isAiCopilotAvailable,
    isAiCopilotOpen,
    isWorkspaceFocusMode,
    onAddTab: addTab,
    onActivateHome: activateHomeTab,
    onActivateSession: activateSession,
    onCloseHomeTab: closeHomeTab,
    onCloseSessionTab: (event: MouseEvent<HTMLElement>, tabId: string) => {
      void closeSessionTab(event, tabId)
    },
    onDragEnd: endTabDrag,
    onDragEnter: enterDraggedTab,
    onDragStart: startTabDrag,
    onOpenSettings: () => {
      setSettingsInitialTab('interface')
      workspaceState.setShowSettings(true)
    },
    onToggleAiCopilot: () => setIsAiCopilotOpen((current) => !current),
    systemSidebarToggle: hasDesktopSystemSidebar ? (
      <SidebarToggle
        collapsed={isSystemSidebarCollapsed}
        label={isSystemSidebarCollapsed ? t.showSystemSidebar : t.hideSystemSidebar}
        side={isServerManagementMode ? 'right' : 'left'}
        onClick={() => setIsSystemSidebarCollapsed(!isSystemSidebarCollapsed)}
      />
    ) : undefined,
    hostTools: showHostTools && !isHomeWorkspaceVisible ? hostTools : undefined,
    onToggleWindowMaximize: () => {
      void desktopApi?.toggleMaximizeCurrentWindow()
    },
    onOpenTabContext: (event: MouseEvent<HTMLDivElement>, target: TabContextTarget) => {
      openTabContextMenu(event, target)
    },
    onToggleWorkspaceFocus: () => {
      if (!activeWorkspaceFocusKey) return
      const nextFocusMode = !isWorkspaceFocusMode
      shell.setWorkspaceFocusModes((currentModes) => ({
        ...currentModes,
        [activeWorkspaceFocusKey]: nextFocusMode
      }))
      // Session pages react on their own, but the management shell also needs a
      // visible response, so focus mode tucks the host rail away.
      if (isServerManagementMode) {
        setIsHostRailCollapsed(nextFocusMode)
        // Exiting focus restores the resource sidebar even if it was collapsed
        // by hand, so the window tool behaves as a master toggle.
        if (!nextFocusMode && !hasDesktopSystemSidebar) setIsSystemSidebarCollapsed(false)
      }
      if (!nextFocusMode) setActiveSidebarWidth(DEFAULT_SIDEBAR_WIDTH)
    },
    orderedTabs,
    sessionOnly: isServerManagementMode
  }

  return (
    <div
      className="workspace-columns-viewport"
      style={{ '--workspace-wing-gap': `${WING_GAP}px` } as CSSProperties}
      role={resize.viewportWidth < paneWidths.minimumWidth ? 'region' : undefined}
      aria-label={resize.viewportWidth < paneWidths.minimumWidth ? t.workspaceColumns : undefined}
      tabIndex={resize.viewportWidth < paneWidths.minimumWidth ? 0 : undefined}
    >
      <div
        ref={shellRef}
        className={`fs-shell ${usesCustomWindowChrome ? 'has-window-menubar' : ''} ${compactTabBar ? 'is-compact-tabbar' : ''} ${isMaximized ? 'is-window-maximized' : ''} ${isHomeWorkspaceVisible && !isServerManagementMode ? 'is-home-active' : ''} ${enteringHomeFromFrame ? 'is-entering-home-from-frame' : ''} ${isLocalTerminalWorkspace ? 'is-local-terminal' : ''} ${isSystemSidebarCollapsed ? 'is-sidebar-collapsed' : ''} ${showHostRail ? 'has-host-rail' : ''} ${showWorkspaceLeftFrame ? 'has-workspace-left-frame' : ''} ${shouldShowSystemSidebar ? 'has-system-sidebar' : ''} ${isResizingSidebar || isResizingHostRail ? 'is-resizing-sidebar' : ''} ${isResizingAiCopilot ? 'is-resizing-copilot' : ''} ${shouldShowAiCopilot ? 'has-ai-copilot' : ''} ${usesCustomWindowChrome && sessionSecurity.isLocked ? 'is-session-locked' : ''}`}
        data-host-tools-expanded={toolsOpen ? '' : undefined}
        style={
          {
            '--workspace-shell-width': `${paneWidths.workspaceWidth}px`,
            '--sidebar-width': `${resolvedSidebarWidth}px`,
            '--brand-width': `${brandWidth}px`,
            '--host-rail-width': `${paneWidths.hostWidth}px`,
            '--ai-copilot-panel-width': `${paneWidths.aiWidth}px`
          } as CSSProperties
        }
      >
        {usesCustomWindowChrome ? (
          <WindowMenubar
            desktopApi={desktopApi}
            isMaximized={isMaximized}
            terminalZoomLocked={terminalZoomLocked}
            uiZoomLocked={uiZoomLocked}
            onUiZoomPercentChange={(operation) => {
              if (uiZoomLocked) return
              setUiZoomPercent((current) => {
                if (operation === 'reset') return DEFAULT_UI_ZOOM_PERCENT
                return Math.max(
                  MIN_UI_ZOOM_PERCENT,
                  Math.min(
                    MAX_UI_ZOOM_PERCENT,
                    current + (operation === 'in' ? UI_ZOOM_PERCENT_STEP : -UI_ZOOM_PERCENT_STEP)
                  )
                )
              })
            }}
            onToggleUiZoomLock={() => setUiZoomLocked((current) => !current)}
            onToggleTerminalZoomLock={() => setTerminalZoomLocked((current) => !current)}
          />
        ) : null}
        {(isServerManagementMode || !isHomeWorkspaceVisible) && (
          <TabBar
            {...tabBarProps}
            homeBrandContent={managementHomeBrandContent}
            orderedTabs={tabBarEntries}
            showAiCopilotToggle={!isHomeWorkspaceVisible}
          />
        )}

        {showHostRail ? (
          <HostRail
            collapsed={isHostRailCollapsed}
            width={sidebarWidth}
            isResizing={isResizingHostRail}
            onToggleCollapsed={() => setIsHostRailCollapsed((current) => !current)}
            onResizeStart={startHostRailResize}
            onWidthChange={setSidebarWidth}
            management={{
              page: serverManagementNavigation.page,
              selectedFolderId: serverManagementNavigation.selectedFolderId,
              navigate: serverManagementNavigation.navigate,
              profiles: workspace.profiles,
              folders: workspace.folders,
              sessions: workspace.sessions,
              workspaceTabs: visibleWorkspaceTabs,
              activeSessionTabId: visibleActiveSessionTabId,
              isVersionControlActive,
              onOpenVersionControl: openLocalVersionControl,
              onActivateSession: activateSession
            }}
          />
        ) : null}

        {shouldShowSystemSidebar ? (
          <SystemSidebarShell
            activeProfile={activeProfile}
            activeSession={monitoringSource.session}
            activeTabId={monitoringSource.tabId}
            monitoringPeers={monitoringSource.peers}
            collapsed={isSystemSidebarCollapsed}
            connectionStatus={activeTab?.status ?? null}
            showResourceMeters={isResourceMonitoringAvailable}
            maskConnectionAddresses={maskConnectionAddresses}
            visibleMetrics={activeSidebarMetricOrder.filter((metric) => activeSidebarMetrics.includes(metric))}
            isResizing={isResizingSidebar}
            toggleSide={isServerManagementMode ? 'right' : 'left'}
            onMonitoringSnapshot={shell.applySnapshot}
            onOpenSystemInfo={openSystemInfo}
            onOpenNetworkConnections={openNetworkConnections}
            onOpenProcesses={openProcesses}
            onResizeStart={startSidebarResize}
            onRestoreWidth={() => setActiveSidebarWidth(DEFAULT_SIDEBAR_WIDTH)}
            onToggleCollapsed={setIsSystemSidebarCollapsed}
          />
        ) : null}

        <main className={`fs-main ${shouldShowSystemSidebar ? '' : 'full-width'}`}>
          {error ? (
            <div className="status-message" role="alert">
              <span className="status-message-text">{error}</span>
              <CloseButton
                className="status-message-close"
                aria-label={t.closeTab}
                onClick={() => setError(null)}
                size="compact"
              />
            </div>
          ) : isInteractiveGatewayNoticeVisible ? (
            <div className="status-message" role="status" aria-live="polite">
              <span className="status-message-text">
                <strong>{t.interactiveGatewayResourceMonitoringTitle}</strong>{' '}
                {t.interactiveGatewayResourceMonitoringDescription}
              </span>
              <CloseButton
                className="status-message-close"
                aria-label={t.closeTab}
                size="compact"
                onClick={() => {
                  if (interactiveGatewayNoticeTabId) {
                    setDismissedInteractiveGatewayNoticeTabId(interactiveGatewayNoticeTabId)
                  }
                }}
              />
            </div>
          ) : null}
          <div className={`workspace-stage ${shouldShowAiCopilot ? 'has-ai-copilot' : ''}`}>
            <div
              className={`workspace-stage-transition ${isWorkspaceTransitionActive ? 'is-transitioning' : ''}`}
              data-nav-direction={workspaceNavDirection}
            >
              <KeepAliveWorkspaceStage
                serialInteractionsAllowed={!sessionSecurity.isLocked}
                serverManagement={isServerManagementMode ? serverManagementNavigation : undefined}
                onApplySnapshot={shell.applySnapshot}
                activeLocalTab={activeLocalTab}
                fileTransferTab={workspaceState.localTabs.find((tab) => tab.kind === 'transfers')}
                onReturnTabToHome={returnTabToHome}
                versionControlTabs={<VersionControlTabs model={model} />}
                desktopApi={desktopApi}
                activeHomeTabId={effectiveActiveLocalTabId}
                activeProfile={activeProfile}
                activeSession={activeSession}
                maskConnectionAddresses={maskConnectionAddresses}
                activeTab={activeTab}
                terminalActiveTab={activePaneTab ?? activeTab}
                terminalActiveSession={activePaneSession ?? activeSession}
                splitRootTab={activeTab?.paneRoot ? activeTab : undefined}
                activeView={activeWorkspaceView}
                commandPaneWidth={activeCommandPaneWidth}
                onCommandPaneWidthChange={setActiveCommandPaneWidth}
                onSetProfileFilePaneMode={setProfileFilePaneMode}
                onActiveViewChange={(view) => {
                  if (!activeTab) return
                  shell.setWorkspaceViews((currentViews) => ({ ...currentViews, [activeTab.id]: view }))
                }}
                filePanelHeight={activeFilePanelHeight}
                onFilePanelHeightChange={setActiveFilePanelHeight}
                filePanelRatio={activeFilePanelRatio}
                onFilePanelRatioCommit={commitActiveFilePanelRatio}
                filePanelSnapTarget={activeFilePanelSnapTarget}
                onFilePanelSnapTargetCommit={commitActiveFilePanelSnapTarget}
                rememberFilePanelRatio={filePanelRememberRatio}
                sendTargets={sessionSendTargets}
                terminalDockSendScope={activeTerminalDockSendState.scope}
                terminalDockSelectedTabIds={activeTerminalDockSendState.selectedTabIds}
                commandFolders={workspace.commandFolders || []}
                commandTemplates={workspace.commandTemplates || []}
                folders={workspace.folders || []}
                isBusy={isBusy}
                localItems={shell.localItems}
                localPath={shell.localPath}
                localPanePath={localPanePath}
                isLocalNetworkShare={workspaceState.isLocalNetworkShare}
                isLocalDirectoryLoading={shell.isLocalDirectoryLoading}
                isWorkspaceRefreshing={isWorkspaceRefreshing}
                canPasteToLocal={canPasteIntoLocal}
                canPasteToRemote={canPasteIntoRemote}
                clipboardStatusText={clipboardStatusText}
                localCutPaths={localCutPaths}
                remoteCutPaths={remoteCutPaths}
                onCopyItems={copyItems}
                onCutItems={cutItems}
                onClearCutState={clearCutState}
                onExecuteCommand={(commandId, args, options, scope, selectedTabIds) => {
                  void executeCommandTemplate(commandId, args, options, scope, selectedTabIds)
                }}
                onSendTerminalCommand={sendTerminalCommand}
                onSaveTemporaryCommand={(command, appendCarriageReturn) => {
                  if (desktopApi) {
                    return desktopApi
                      .openCommandFormWindow('create', undefined, undefined, command, appendCarriageReturn)
                      .then(() => true)
                      .catch(() => false)
                  }
                  return false
                }}
                onTerminalDockSendScopeChange={updateTerminalDockSendScope}
                onTerminalDockSelectedTabIdsChange={updateTerminalDockSelectedTabIds}
                onOpenCommandManager={openCommandManager}
                onOpenFileTransfers={openFileTransfers}
                onOpenLocalVersionControl={openLocalVersionControl}
                onOpenRemoteVersionControl={
                  desktopApi?.isDesktop ? () => openVersionControl({ type: 'ssh' }) : undefined
                }
                profiles={workspace.profiles}
                backgroundTabs={backgroundWorkspaceTabs}
                onAttachBackgroundSession={attachBackgroundSession}
                onReconnectBackgroundSession={reconnectSessionTab}
                onCloseBackgroundSession={closeBackgroundSession}
                onChooseUploadFiles={handleChooseUploadFiles}
                onDownloadFiles={handleDownloadFiles}
                onDownloadLocalNetworkFiles={handleDownloadLocalNetworkFiles}
                onDropUpload={handleDropUpload}
                onOpenLocalItem={handleOpenLocalItem}
                onOpenLocalPath={handleOpenLocalPath}
                onBackToLocalComputer={handleBackToLocalComputer}
                onOpenProfile={openProfile}
                onConnectProfile={connectProfile}
                onDisconnectSession={disconnectSessionTab}
                onOpenLocalTerminal={() => void openLocalTerminal()}
                onLaunchLocalAgent={launchLocalAgent}
                onReconnectSession={reconnectSessionTab}
                onOpenRemoteItem={handleOpenRemoteItem}
                onOpenRemotePath={handleOpenRemotePath}
                onPasteIntoPane={handlePasteIntoPane}
                onRequestChangePermissions={requestChangePermissions}
                onRequestDelete={requestDelete}
                onRequestNewFile={requestNewFile}
                onRequestNewFolder={requestNewFolder}
                onRequestQuickDelete={handleQuickDelete}
                onRequestRename={requestRename}
                onToggleFollowShellCwd={handleToggleFollowShellCwd}
                onToggleRemoteFileAccessMode={handleToggleRemoteFileAccessMode}
                remoteFileAccessMode={remoteFileAccessMode}
                isRemoteDirectoryLoading={isRemoteDirectoryLoading}
                onRefresh={handleRefreshWorkspace}
                onUploadFiles={handleUploadFiles}
                theme={themeMode}
                themeConfig={themeConfig}
                customThemes={customThemes}
                uiPreferences={settingsUiPreferences}
                locale={locale}
                overviewShowStats={shell.overviewShowStats}
                overviewShowRecent={shell.overviewShowRecent}
                overviewShowAllConnections={shell.overviewShowAllConnections}
                overviewShowQuickActions={shell.overviewShowQuickActions}
                overviewSectionOrder={shell.overviewSectionOrder}
                onCreateConnection={() => {
                  if (desktopApi) void desktopApi.openConnectionFormWindow('create')
                }}
                onEditConnection={workspaceState.openEditConnection}
                onDeleteConnection={handleDeleteProfile}
                onCreateConnectionFolder={createConnectionFolder}
                onDeleteConnectionFolder={deleteConnectionFolder}
                onUpdateConnectionFolder={updateConnectionFolder}
                onUpdateConnectionOrder={updateConnectionOrder}
                onImportConnections={shell.openConnectionImportPreview}
                onExportConnections={() => {
                  const request = desktopApi?.exportConnections('fileterm')
                  void request?.then(() => undefined)
                }}
                onCreateCommand={(input) => saveCommandTemplate(null, input)}
                onUpdateCommand={saveCommandTemplate}
                onDeleteCommand={deleteCommandTemplate}
                onCreateCommandFolder={createCommandFolder}
                onDeleteCommandFolder={deleteCommandFolder}
                onUpdateCommandFolder={updateCommandFolder}
                onUpdateCommandOrder={updateCommandOrder}
                onSetTheme={shell.handleSetTheme}
                onSetThemeConfig={shell.setThemeConfig}
                onSetCustomThemes={shell.setCustomThemes}
                onSetLocale={(nextLocale) => {
                  setLocale(nextLocale)
                  setLocaleState(nextLocale)
                }}
                onOpenLogsDirectory={openLogsDirectory}
                isSidebarCollapsed={isSystemSidebarCollapsed}
                isWorkspaceFocusMode={isWorkspaceFocusMode}
                tabBarProps={tabBarProps}
                isResizingSidebar={isResizingSidebar}
                onResizeStart={startSidebarResize}
                sessions={workspace.sessions}
                workspaceTabs={visibleWorkspaceTabs}
                filePanelHeights={shell.filePanelHeights}
                filePanelRatios={shell.filePanelRatios}
                filePanelSnapTargets={shell.filePanelSnapTargets}
                commandPaneWidths={shell.commandPaneWidths}
                workspaceFocusModes={shell.workspaceFocusModes}
                workspaceViews={shell.workspaceViews}
                activePaneTabId={activePaneTab?.id}
                onClosePane={closePane}
                onCloseTab={closeActiveWorkspaceItem}
                onSplitPane={splitPane}
                onActivatePane={activatePane}
                onSetPaneWeights={setPaneWeights}
              />
            </div>
          </div>
        </main>

        {shouldShowAiCopilot ? (
          <AiCopilotPanel
            activeSession={aiCopilotTargetSession}
            activeTab={aiCopilotTargetTab ?? null}
            rootTab={activeTab ?? null}
            isResizing={isResizingAiCopilot}
            onClose={() => setIsAiCopilotOpen(false)}
            onOpenSettings={() => {
              setSettingsInitialTab('ai')
              workspaceState.setShowSettings(true)
            }}
            onResizeStart={startAiCopilotResize}
          />
        ) : null}

        {/* The management sidebar already frames the terminal and system info. */}
        <div className="workspace-left-frame" aria-hidden="true" />
        <div className={`terminal-right-frame ${showTerminalRightFrame ? 'is-visible' : ''}`} aria-hidden="true" />

        <TransferCenterHost
          showAll={activeLocalTab?.kind === 'transfers'}
          activeProfileId={activeTab?.profileId}
          activeTabId={activeTab?.id ?? null}
          activeTabStatus={activeTab?.status ?? null}
          activeJumpHosts={activeJumpHosts}
          activeRouteTarget={activeRouteTarget}
          activeTabSource={activeTab?.source ?? null}
          desktopApi={desktopApi}
          fullWidth={!shouldShowSystemSidebar}
          isPending={isBusy}
          onHideToBackground={
            isTemporarySshTab(activeTab?.id) || activeTab?.sessionType === 'svn' ? undefined : detachSessionToBackground
          }
          onApplySnapshot={shell.applySnapshot}
          onError={shell.reportError}
          sessionTabs={visibleWorkspaceTabs.filter((tab) => tab.sessionType !== 'local')}
          transfers={workspace.transfers}
          visible={!isHomeWorkspaceVisible && !isLocalTerminalWorkspace}
        />
      </div>
      {toolsOpen && (
        <HostToolsWing
          target={hostToolTarget}
          listCache={hostTools.listCache}
          width={paneWidths.toolsWidth}
          isResizing={hostTools.isResizing}
          usesCustomWindowChrome={usesCustomWindowChrome}
          onResizeStart={hostTools.startResize}
          onClose={hostTools.toggle}
        />
      )}
    </div>
  )
}
