import { SerialQuickActivityContext } from '../serial/serial-quick-activity'
import type { DownloadSelection } from '@fileterm/core'
import { RemoteDesktopWorkspace } from './remote-desktop-workspace'
import { SvnWorkspace } from '../svn/svn-workspace'
import { t } from '../../i18n'
import type {
  CommandExecutionOptions,
  CommandFolder,
  CommandTemplate,
  CommandTemplateInput,
  ConnectionFolder,
  ConnectionProfile,
  FilePaneMode,
  FileTermDesktopApi,
  McpAgentClientStatus,
  LocalFileItem,
  OverviewSectionId,
  RemoteFileItem,
  SavedTheme,
  SessionSnapshot,
  ThemeConfig,
  UiPreferences,
  WorkspaceTab,
  WorkspaceSnapshot
} from '@fileterm/core'
import { useEffect, useState, type Dispatch, type DragEvent, type ReactNode, type SetStateAction } from 'react'
import type { SendScope, SessionSendTarget } from '../common/session-send-targets'
import { peekHomeTabTransition } from './home-transition'
import type { TabBarProps } from '../layout/tab-bar'
import { FileTransferWorkspace } from '../file-transfer/file-transfer-workspace'
import type { LocalTab } from '../../hooks/workspace-tabs-types'
import { ProcessWorkspace } from '../system/process-workspace'
import { NetworkConnectionsWorkspace } from '../system/network-connections-workspace'
import { TableColumnLayoutProvider } from '../common/table-column-layout/table-column-layout'
import { SystemInfoWorkspace } from '../system/system-info-workspace'
import { resolveMonitoringSource } from '../system/shared-monitoring'
import type { ThemeMode } from '../../app/theme-config'
import { HomeWorkspace } from './home-workspace'
import type { ServerManagementNavigation } from '../server-management/server-management-types'
import { LocalTerminalWorkspace } from './local-terminal-workspace'
import { SessionWorkspace } from './session-workspace'
import { DEFAULT_FILE_PANEL_SNAP_TARGET, type FilePanelSnapTarget } from './file-panel-snap'

const DEFAULT_FILE_PANEL_HEIGHT = 218
const DEFAULT_FILE_PANEL_RATIO = 30
const DEFAULT_COMMAND_PANE_WIDTH = 300

type ActiveLocalTab = LocalTab | { kind: 'home'; backgroundSessionsRequest?: number } | null

function WorkspaceStageContent({
  activeLocalTab,
  desktopApi,
  onApplySnapshot,
  activeHomeTabId,
  activeProfile,
  activeSession,
  maskConnectionAddresses,
  activeTab,
  terminalActiveTab,
  terminalActiveSession,
  splitRootTab,
  activeView,
  onActiveViewChange,
  onSetProfileFilePaneMode,
  commandPaneWidth,
  onCommandPaneWidthChange,
  filePanelHeight,
  onFilePanelHeightChange,
  filePanelRatio,
  onFilePanelRatioCommit,
  filePanelSnapTarget,
  onFilePanelSnapTargetCommit,
  rememberFilePanelRatio,
  sendTargets,
  terminalDockSendScope,
  terminalDockSelectedTabIds,
  commandFolders,
  commandTemplates,
  folders,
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
  profiles,
  backgroundTabs,
  onAttachBackgroundSession,
  onReconnectBackgroundSession,
  onCloseBackgroundSession,
  theme,
  themeConfig,
  customThemes,
  uiPreferences,
  locale,
  overviewShowStats,
  overviewShowRecent,
  overviewShowAllConnections,
  overviewShowQuickActions,
  overviewSectionOrder,
  onCopyItems,
  onCutItems,
  onClearCutState,
  onExecuteCommand,
  onSendTerminalCommand,
  onSaveTemporaryCommand,
  onTerminalDockSendScopeChange,
  onTerminalDockSelectedTabIdsChange,
  onOpenCommandManager,
  onOpenFileTransfers,
  onOpenLocalVersionControl,
  onOpenRemoteVersionControl,
  onChooseUploadFiles,
  onDownloadFiles,
  onDownloadLocalNetworkFiles,
  onDropUpload,
  onOpenLocalItem,
  onOpenLocalPath,
  onBackToLocalComputer,
  onOpenProfile,
  onConnectProfile,
  onDisconnectSession,
  onOpenLocalTerminal,
  onReconnectSession,
  onOpenRemoteItem,
  onOpenRemotePath,
  onPasteIntoPane,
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
  onRefresh,
  onUploadFiles,
  onCreateConnection,
  onEditConnection,
  onDeleteConnection,
  onCreateConnectionFolder,
  onDeleteConnectionFolder,
  onUpdateConnectionFolder,
  onUpdateConnectionOrder,
  onImportConnections,
  onExportConnections,
  onCreateCommand,
  onUpdateCommand,
  onDeleteCommand,
  onCreateCommandFolder,
  onDeleteCommandFolder,
  onUpdateCommandFolder,
  onUpdateCommandOrder,
  onSetTheme,
  onSetThemeConfig,
  onSetCustomThemes,
  onSetLocale,
  onOpenLogsDirectory,
  onLaunchLocalAgent,
  isSidebarCollapsed,
  serverManagement,
  isWorkspaceFocusMode,
  isWorkspaceActive = true,
  suppressHomeEntrance = false,
  tabBarProps,
  isResizingSidebar,
  onResizeStart,
  sessions,
  activePaneTabId,
  onClosePane,
  onCloseTab,
  onSplitPane,
  onActivatePane,
  onSetPaneWeights
}: {
  activeLocalTab: ActiveLocalTab
  desktopApi?: FileTermDesktopApi
  onApplySnapshot?(snapshot: WorkspaceSnapshot): void
  activeHomeTabId: string | null
  activeProfile: ConnectionProfile | null
  activeSession: SessionSnapshot | null
  maskConnectionAddresses: boolean
  activeTab: WorkspaceTab | null
  terminalActiveTab: WorkspaceTab | null
  terminalActiveSession: SessionSnapshot | null
  splitRootTab?: WorkspaceTab
  activeView: 'file' | 'command' | 'tunnel'
  onActiveViewChange(view: 'file' | 'command' | 'tunnel'): void
  onSetProfileFilePaneMode(profileId: string, mode: FilePaneMode): Promise<void>
  commandPaneWidth: number
  onCommandPaneWidthChange(width: number): void
  filePanelHeight: number
  onFilePanelHeightChange: Dispatch<SetStateAction<number>>
  filePanelRatio: number
  onFilePanelRatioCommit(ratio: number): void
  filePanelSnapTarget: FilePanelSnapTarget | null
  onFilePanelSnapTargetCommit(target: FilePanelSnapTarget | null): void
  rememberFilePanelRatio: boolean
  sendTargets: SessionSendTarget[]
  terminalDockSendScope: SendScope
  terminalDockSelectedTabIds: string[]
  commandFolders: CommandFolder[]
  commandTemplates: CommandTemplate[]
  folders: ConnectionFolder[]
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
  profiles: ConnectionProfile[]
  backgroundTabs: WorkspaceTab[]
  onAttachBackgroundSession(tabId: string): void | Promise<void>
  onReconnectBackgroundSession(tabId: string): void | Promise<void>
  onCloseBackgroundSession(tabId: string): void | Promise<void>
  theme: ThemeMode
  themeConfig: ThemeConfig
  customThemes: SavedTheme[]
  uiPreferences: UiPreferences | undefined
  locale: 'zhCN' | 'enUS'
  overviewShowStats: boolean
  overviewShowRecent: boolean
  overviewShowAllConnections: boolean
  overviewShowQuickActions: boolean
  overviewSectionOrder: OverviewSectionId[]
  onCopyItems(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onCutItems(pane: 'local' | 'remote', items: Array<LocalFileItem | RemoteFileItem>): void
  onClearCutState(): void
  onExecuteCommand(
    commandId: string,
    args: string[],
    options: CommandExecutionOptions,
    scope: SendScope,
    selectedTabIds: string[]
  ): void
  onSendTerminalCommand(
    command: string,
    options?: CommandExecutionOptions,
    scope?: SendScope,
    selectedTabIds?: string[]
  ): Promise<void>
  onSaveTemporaryCommand(command: string, appendCarriageReturn: boolean): Promise<boolean> | boolean | void
  onUpdateCommand(
    commandId: string,
    input: CommandTemplateInput,
    expected?: CommandTemplate
  ): Promise<boolean> | boolean | void
  onTerminalDockSendScopeChange(scope: SendScope, rememberSelection: boolean): void
  onTerminalDockSelectedTabIdsChange(tabIds: string[], rememberSelection: boolean): void
  onOpenCommandManager(): void
  onOpenFileTransfers(): void
  onOpenLocalVersionControl?(): void
  onOpenRemoteVersionControl?(): void
  onChooseUploadFiles(gzip?: boolean): void
  onDownloadFiles(items: RemoteFileItem[], targetDirectory?: string | null, selection?: DownloadSelection): void
  onDownloadLocalNetworkFiles(items: LocalFileItem[]): void
  onDropUpload(event: DragEvent<HTMLDivElement>, targetDirectory?: string): void
  onOpenLocalItem(item: LocalFileItem): void
  onOpenLocalPath(path: string): void
  onBackToLocalComputer(): void
  onOpenProfile(profileId: string): void
  onConnectProfile(profileId: string): void
  onDisconnectSession(tabId: string): void | Promise<void>
  onOpenLocalTerminal(): void
  onReconnectSession(tabId: string): Promise<void>
  onOpenRemoteItem(item: RemoteFileItem): void
  onOpenRemotePath(path: string): void
  onPasteIntoPane(pane: 'local' | 'remote'): void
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
  onRefresh(): void
  onUploadFiles(items: LocalFileItem[], targetDirectory?: string, gzip?: boolean): void
  onCreateConnection(): void
  onEditConnection(profile: ConnectionProfile): void
  onDeleteConnection(profileId: string): Promise<boolean> | boolean | void
  onCreateConnectionFolder(name: string): Promise<boolean> | boolean | void
  onDeleteConnectionFolder(folderId: string): Promise<boolean> | boolean | void
  onUpdateConnectionFolder(folderId: string, updates: Partial<ConnectionFolder>): Promise<boolean> | boolean | void
  onUpdateConnectionOrder(
    id: string,
    newParentId: string | undefined,
    newOrder: number
  ): Promise<boolean> | boolean | void
  onImportConnections(source?: 'files' | 'folder'): void
  onExportConnections(): void
  onCreateCommand(input: CommandTemplateInput): Promise<boolean> | boolean | void
  onUpdateCommand(
    commandId: string,
    input: CommandTemplateInput,
    expected?: CommandTemplate
  ): Promise<boolean> | boolean | void
  onDeleteCommand(commandId: string): Promise<boolean> | boolean | void
  onCreateCommandFolder(name: string): Promise<boolean> | boolean | void
  onDeleteCommandFolder(folderId: string): Promise<boolean> | boolean | void
  onUpdateCommandFolder(folderId: string, updates: Partial<CommandFolder>): Promise<boolean> | boolean | void
  onUpdateCommandOrder(id: string, newParentId: string | undefined, newOrder: number): Promise<boolean> | boolean | void
  onSetTheme(value: ThemeMode): void
  onSetThemeConfig(value: ThemeConfig): void
  onSetCustomThemes(value: SavedTheme[]): void
  onSetLocale(value: 'zhCN' | 'enUS'): void
  onOpenLogsDirectory(): void
  onLaunchLocalAgent?(client: McpAgentClientStatus): void
  isSidebarCollapsed: boolean
  serverManagement?: ServerManagementNavigation
  isWorkspaceFocusMode: boolean
  isWorkspaceActive?: boolean
  suppressHomeEntrance?: boolean
  tabBarProps: Omit<TabBarProps, 'homeBrandContent'>
  isResizingSidebar: boolean
  onResizeStart(): void
  sessions: Record<string, SessionSnapshot>
  activePaneTabId?: string
  onClosePane(paneTabId: string): void
  onCloseTab(): void
  onSplitPane(paneTabId: string, direction: 'row' | 'column'): void
  onActivatePane(paneTabId: string): void
  onSetPaneWeights(panePath: number[], weights: number[]): void
}) {
  // Persistent tool tabs have their own keyed surfaces in KeepAliveWorkspaceStage.
  if (activeLocalTab?.kind === 'transfers' || activeLocalTab?.kind === 'version-control') return null
  const activeTabProfile = profiles.find((profile) => profile.id === activeTab?.profileId) ?? null
  if (activeTab?.sessionType === 'svn' && activeSession && !activeLocalTab) {
    if (activeTabProfile?.type !== 'svn') return <div role="alert">{t.profileNotFound}</div>
    return (
      <SvnWorkspace
        key={activeTab.id}
        tabId={activeTab.id}
        profile={{ ...activeTabProfile, name: activeTab.title }}
        status={activeTab.status}
        summary={activeSession.summary}
        isActive={isWorkspaceActive}
        maskConnectionAddresses={maskConnectionAddresses}
        onReconnect={() => onReconnectSession(activeTab.id)}
      />
    )
  }

  if (activeLocalTab?.kind === 'system' && activeLocalTab.view === 'network') {
    return (
      <NetworkConnectionsWorkspace
        key={activeTab?.id}
        tabId={activeTab?.id ?? ''}
        sessionRevision={activeSession?.aiSessionRevision}
        monitoringGeneration={activeSession?.monitoring?.generation}
        profileId={activeSession?.profileId}
        connected={Boolean(activeSession?.connected)}
        isActive={Boolean(isWorkspaceActive)}
        maskConnectionAddresses={maskConnectionAddresses}
        accessMode={remoteFileAccessMode}
        accessUser={activeSession?.sudoUser ?? 'root'}
        privilegeBusy={isBusy}
        onToggleAccessMode={onToggleRemoteFileAccessMode}
      />
    )
  }

  if (activeLocalTab?.kind === 'system') {
    const session = resolveMonitoringSource(activeTab?.id ?? null, sessions).session ?? activeSession
    if (activeLocalTab.view === 'processes') {
      return (
        <ProcessWorkspace
          key={`${activeTab?.id}:${activeLocalTab.processRequest?.revision}`}
          session={session}
          initialPid={activeLocalTab.processRequest?.pid}
        />
      )
    }
    return (
      <SystemInfoWorkspace
        activeProfile={activeProfile}
        activeSession={session}
        connectionStatus={activeTab?.status ?? null}
        maskConnectionAddresses={maskConnectionAddresses}
      />
    )
  }

  if (
    activeTab &&
    activeSession &&
    !activeLocalTab &&
    (activeTab.sessionType === 'rdp' || activeTab.sessionType === 'vnc')
  ) {
    return (
      <RemoteDesktopWorkspace
        key={activeTab.id}
        tab={activeTab}
        session={activeSession}
        active={Boolean(isWorkspaceActive)}
        displaySettings={activeTabProfile?.type === 'rdp' || activeTabProfile?.type === 'vnc' ? activeTabProfile : null}
        clipboardEnabled={
          (activeTabProfile?.type === 'rdp' || activeTabProfile?.type === 'vnc') &&
          Boolean(activeTabProfile.desktopClipboard)
        }
        reconnect={async () => {
          if (desktopApi) onApplySnapshot?.(await desktopApi.reconnectTab(activeTab.id))
        }}
        disconnect={async () => {
          if (desktopApi) onApplySnapshot?.(await desktopApi.disconnectTab(activeTab.id))
        }}
      />
    )
  }

  if (activeTab?.sessionType === 'local' && activeSession && !activeLocalTab) {
    return (
      <LocalTerminalWorkspace
        activeSession={activeSession}
        activeTab={activeTab}
        terminalTab={terminalActiveTab ?? activeTab}
        terminalSession={terminalActiveSession ?? activeSession}
        isActive={isWorkspaceActive}
        commandsOpen={activeView === 'command'}
        onToggleCommands={() => onActiveViewChange(activeView === 'command' ? 'file' : 'command')}
        onOpenCommandManager={onOpenCommandManager}
        commandProps={
          isWorkspaceFocusMode || !uiPreferences?.showLocalTerminalCommands
            ? undefined
            : {
                commandFolders,
                commandTemplates,
                isBusy,
                onSendTerminalCommand,
                onSaveTemporaryCommand,
                onUpdateCommand,
                paneWidth: commandPaneWidth,
                onPaneWidthChange: onCommandPaneWidthChange
              }
        }
        onCloseTab={onCloseTab}
        onRestart={onReconnectSession}
        splitRootTab={splitRootTab}
        splitPaneSessions={sessions}
        activePaneTabId={activePaneTabId}
        onClosePane={onClosePane}
        onSplitPane={onSplitPane}
        onActivatePane={onActivatePane}
        onSetPaneWeights={onSetPaneWeights}
      />
    )
  }

  if (activeTab && activeSession && !activeLocalTab) {
    return (
      <SessionWorkspace
        activeSession={activeSession}
        activeTab={activeTab}
        terminalActiveTab={terminalActiveTab ?? activeTab}
        terminalActiveSession={terminalActiveSession ?? activeSession}
        splitRootTab={splitRootTab}
        splitPaneSessions={sessions}
        activePaneTabId={activePaneTabId}
        onClosePane={onClosePane}
        onCloseTab={onCloseTab}
        onSplitPane={onSplitPane}
        onActivatePane={onActivatePane}
        onSetPaneWeights={onSetPaneWeights}
        activeView={activeView}
        onActiveViewChange={onActiveViewChange}
        filePaneMode={activeTabProfile?.filePaneMode ?? 'local'}
        onSetProfileFilePaneMode={onSetProfileFilePaneMode}
        commandPaneWidth={commandPaneWidth}
        onCommandPaneWidthChange={onCommandPaneWidthChange}
        filePanelHeight={filePanelHeight}
        onFilePanelHeightChange={onFilePanelHeightChange}
        filePanelRatio={filePanelRatio}
        onFilePanelRatioCommit={onFilePanelRatioCommit}
        filePanelSnapTarget={filePanelSnapTarget}
        onFilePanelSnapTargetCommit={onFilePanelSnapTargetCommit}
        rememberFilePanelRatio={rememberFilePanelRatio}
        sendTargets={sendTargets}
        terminalDockSendScope={terminalDockSendScope}
        terminalDockSelectedTabIds={terminalDockSelectedTabIds}
        commandFolders={commandFolders}
        commandTemplates={commandTemplates}
        isBusy={isBusy}
        localItems={localItems}
        localPath={localPath}
        localPanePath={localPanePath}
        isLocalNetworkShare={isLocalNetworkShare}
        isLocalDirectoryLoading={isLocalDirectoryLoading}
        isWorkspaceRefreshing={isWorkspaceRefreshing}
        canPasteToLocal={canPasteToLocal}
        canPasteToRemote={canPasteToRemote}
        clipboardStatusText={clipboardStatusText}
        localCutPaths={localCutPaths}
        remoteCutPaths={remoteCutPaths}
        onCopyItems={onCopyItems}
        onCutItems={onCutItems}
        onClearCutState={onClearCutState}
        onExecuteCommand={onExecuteCommand}
        onSendTerminalCommand={onSendTerminalCommand}
        onSaveTemporaryCommand={onSaveTemporaryCommand}
        onUpdateCommand={onUpdateCommand}
        onTerminalDockSendScopeChange={onTerminalDockSendScopeChange}
        onTerminalDockSelectedTabIdsChange={onTerminalDockSelectedTabIdsChange}
        onOpenCommandManager={onOpenCommandManager}
        onOpenFileTransfers={onOpenFileTransfers}
        onOpenVersionControl={onOpenRemoteVersionControl}
        onChooseUploadFiles={onChooseUploadFiles}
        onDownloadFiles={onDownloadFiles}
        onDownloadLocalNetworkFiles={onDownloadLocalNetworkFiles}
        onDropUpload={onDropUpload}
        onOpenLocalItem={onOpenLocalItem}
        onOpenLocalPath={onOpenLocalPath}
        onBackToLocalComputer={onBackToLocalComputer}
        onOpenRemoteItem={onOpenRemoteItem}
        onOpenRemotePath={onOpenRemotePath}
        onPasteIntoPane={onPasteIntoPane}
        onRequestChangePermissions={onRequestChangePermissions}
        onRequestDelete={onRequestDelete}
        onRequestNewFile={onRequestNewFile}
        onRequestNewFolder={onRequestNewFolder}
        onRequestQuickDelete={onRequestQuickDelete}
        onRequestRename={onRequestRename}
        onToggleFollowShellCwd={onToggleFollowShellCwd}
        onToggleRemoteFileAccessMode={onToggleRemoteFileAccessMode}
        remoteFileAccessMode={remoteFileAccessMode}
        isRemoteDirectoryLoading={isRemoteDirectoryLoading}
        onRefresh={onRefresh}
        onUploadFiles={onUploadFiles}
        isWorkspaceFocusMode={isWorkspaceFocusMode}
        isActive={isWorkspaceActive}
      />
    )
  }

  return (
    <HomeWorkspace
      key={activeHomeTabId ?? 'home-root'}
      suppressEntrance={suppressHomeEntrance}
      backgroundSessionsRequest={activeLocalTab?.backgroundSessionsRequest}
      folders={folders}
      commandFolders={commandFolders}
      commandTemplates={commandTemplates}
      theme={theme}
      themeConfig={themeConfig}
      customThemes={customThemes}
      uiPreferences={uiPreferences}
      locale={locale}
      maskConnectionAddresses={maskConnectionAddresses}
      overviewShowStats={overviewShowStats}
      overviewShowRecent={overviewShowRecent}
      overviewShowAllConnections={overviewShowAllConnections}
      overviewShowQuickActions={overviewShowQuickActions}
      overviewSectionOrder={overviewSectionOrder}
      onOpen={onOpenProfile}
      onConnectProfile={onConnectProfile}
      onDisconnectSession={onDisconnectSession}
      onOpenFileTransfers={onOpenFileTransfers}
      onOpenVersionControl={onOpenLocalVersionControl}
      backgroundTabs={backgroundTabs}
      sessions={sessions}
      onAttachBackgroundSession={onAttachBackgroundSession}
      onReconnectBackgroundSession={onReconnectBackgroundSession}
      onCloseBackgroundSession={onCloseBackgroundSession}
      onOpenLocalTerminal={onOpenLocalTerminal}
      onCreateConnection={onCreateConnection}
      onEditConnection={onEditConnection}
      onDeleteConnection={onDeleteConnection}
      onCreateConnectionFolder={onCreateConnectionFolder}
      onDeleteConnectionFolder={onDeleteConnectionFolder}
      onUpdateConnectionFolder={onUpdateConnectionFolder}
      onUpdateConnectionOrder={onUpdateConnectionOrder}
      onImportConnections={onImportConnections}
      onExportConnections={onExportConnections}
      onCreateCommand={onCreateCommand}
      onUpdateCommand={onUpdateCommand}
      onDeleteCommand={onDeleteCommand}
      onCreateCommandFolder={onCreateCommandFolder}
      onDeleteCommandFolder={onDeleteCommandFolder}
      onUpdateCommandFolder={onUpdateCommandFolder}
      onUpdateCommandOrder={onUpdateCommandOrder}
      onSetTheme={onSetTheme}
      onSetThemeConfig={onSetThemeConfig}
      onSetCustomThemes={onSetCustomThemes}
      onSetLocale={onSetLocale}
      onOpenLogsDirectory={onOpenLogsDirectory}
      onLaunchLocalAgent={onLaunchLocalAgent}
      isSidebarCollapsed={isSidebarCollapsed}
      isWorkspaceActive={isWorkspaceActive}
      serverManagement={serverManagement}
      profiles={profiles}
      tabBarProps={tabBarProps}
      isResizingSidebar={isResizingSidebar}
      onResizeStart={onResizeStart}
    />
  )
}

export function WorkspaceStage(props: Parameters<typeof WorkspaceStageContent>[0]) {
  return (
    <TableColumnLayoutProvider
      profileId={props.activeTab?.profileId ?? null}
      remember={props.rememberFilePanelRatio}
      api={props.desktopApi}
    >
      <WorkspaceStageContent {...props} />
    </TableColumnLayoutProvider>
  )
}

type WorkspaceStageProps = Parameters<typeof WorkspaceStage>[0]

type KeepAliveWorkspaceStageProps = WorkspaceStageProps & {
  serialInteractionsAllowed?: boolean
  fileTransferTab?: Extract<LocalTab, { kind: 'transfers' }>
  onReturnTabToHome?(tabId: string): void
  versionControlTabs?: ReactNode
  workspaceTabs: WorkspaceTab[]
  filePanelHeights: Record<string, number>
  filePanelRatios: Record<string, number>
  filePanelSnapTargets: Record<string, FilePanelSnapTarget | null>
  commandPaneWidths: Record<string, number>
  workspaceFocusModes: Record<string, boolean>
  workspaceViews: Record<string, 'file' | 'command' | 'tunnel'>
}

/**
 * Keep terminal workspaces and visited home tabs mounted while another tab is shown.
 * Home tabs retain their page, settings section, drafts and scroll position until closed.
 *
 * A terminal TUI owns state that is not reconstructible from the session
 * transcript: alternate-screen contents, cursor position, selection, scrollback
 * and pending ANSI writes. The stack only changes which surface is visible;
 * the xterm instance and its PTY event subscription stay attached to its tab.
 */
export function KeepAliveWorkspaceStage({
  serialInteractionsAllowed = true,
  fileTransferTab,
  onReturnTabToHome,
  versionControlTabs,
  workspaceTabs,
  filePanelHeights,
  filePanelRatios,
  filePanelSnapTargets,
  commandPaneWidths,
  workspaceFocusModes,
  workspaceViews,
  ...stageProps
}: KeepAliveWorkspaceStageProps) {
  const sessionWorkspaceItems = workspaceTabs.map((workspaceTab) => {
    const session = stageProps.sessions[workspaceTab.id]
    if (!session) {
      return null
    }

    const isActive =
      !stageProps.activeLocalTab && stageProps.activeTab?.id === workspaceTab.id && stageProps.activeSession !== null
    const isCurrentTab = isActive
    const tabTerminal = isCurrentTab ? (stageProps.terminalActiveTab ?? workspaceTab) : workspaceTab
    const tabTerminalSession = isCurrentTab ? (stageProps.terminalActiveSession ?? session) : session
    const tabFilePanelHeight = isCurrentTab
      ? stageProps.filePanelHeight
      : (filePanelHeights[workspaceTab.id] ?? DEFAULT_FILE_PANEL_HEIGHT)
    const tabFilePanelRatio = isCurrentTab
      ? stageProps.filePanelRatio
      : stageProps.rememberFilePanelRatio
        ? (filePanelRatios[workspaceTab.profileId] ?? DEFAULT_FILE_PANEL_RATIO)
        : DEFAULT_FILE_PANEL_RATIO
    const hasStoredFilePanelRatio = Object.prototype.hasOwnProperty.call(filePanelRatios, workspaceTab.profileId)
    const hasStoredFilePanelSnapTarget = Object.prototype.hasOwnProperty.call(
      filePanelSnapTargets,
      workspaceTab.profileId
    )
    const tabFilePanelSnapTarget = isCurrentTab
      ? stageProps.filePanelSnapTarget
      : !stageProps.rememberFilePanelRatio
        ? DEFAULT_FILE_PANEL_SNAP_TARGET
        : hasStoredFilePanelSnapTarget
          ? filePanelSnapTargets[workspaceTab.profileId]
          : hasStoredFilePanelRatio
            ? null
            : DEFAULT_FILE_PANEL_SNAP_TARGET
    const tabCommandPaneWidth = isCurrentTab
      ? stageProps.commandPaneWidth
      : (commandPaneWidths[workspaceTab.id] ?? DEFAULT_COMMAND_PANE_WIDTH)
    const tabWorkspaceFocusMode = isCurrentTab
      ? stageProps.isWorkspaceFocusMode
      : (workspaceFocusModes[workspaceTab.id] ?? false)

    return (
      <div
        key={workspaceTab.id}
        className={'workspace-content-stack__item ' + (isActive ? 'is-active' : '')}
        data-workspace-tab-id={workspaceTab.id}
        aria-hidden={!isActive}
      >
        <SerialQuickActivityContext value={isActive && serialInteractionsAllowed}>
          <WorkspaceStage
            {...stageProps}
            activeLocalTab={null}
            activeSession={session}
            activeTab={workspaceTab}
            terminalActiveTab={tabTerminal}
            terminalActiveSession={tabTerminalSession}
            splitRootTab={workspaceTab.paneRoot ? workspaceTab : undefined}
            activeView={isCurrentTab ? stageProps.activeView : (workspaceViews[workspaceTab.id] ?? 'file')}
            commandPaneWidth={tabCommandPaneWidth}
            filePanelHeight={tabFilePanelHeight}
            filePanelRatio={tabFilePanelRatio}
            filePanelSnapTarget={tabFilePanelSnapTarget}
            activePaneTabId={isCurrentTab ? stageProps.activePaneTabId : undefined}
            isWorkspaceFocusMode={tabWorkspaceFocusMode}
            isWorkspaceActive={isActive}
          />
        </SerialQuickActivityContext>
      </div>
    )
  })

  const baseKind = stageProps.activeLocalTab?.kind
  const showBaseWorkspace = baseKind
    ? baseKind === 'home' || baseKind === 'system'
    : !stageProps.activeTab || !stageProps.activeSession
  const homeTabIds = stageProps.tabBarProps.orderedTabs.flatMap((entry) =>
    entry.kind === 'local' && entry.tabKind === 'home' ? [entry.id] : []
  )
  const activeHomeId = baseKind === 'home' ? stageProps.activeHomeTabId : null
  const [initialHomeEntrancePending, setInitialHomeEntrancePending] = useState(true)
  useEffect(() => {
    if (activeHomeId && initialHomeEntrancePending) setInitialHomeEntrancePending(false)
  }, [activeHomeId, initialHomeEntrancePending])
  const [visitedHomeIds, setVisitedHomeIds] = useState<string[]>([])
  useEffect(() => {
    const openHomeIds = stageProps.tabBarProps.orderedTabs.flatMap((entry) =>
      entry.kind === 'local' && entry.tabKind === 'home' ? [entry.id] : []
    )
    setVisitedHomeIds((previous) => {
      const next = previous.filter((id) => openHomeIds.includes(id))
      if (activeHomeId && !next.includes(activeHomeId)) next.push(activeHomeId)
      return next.length === previous.length && next.every((id, index) => id === previous[index]) ? previous : next
    })
  }, [activeHomeId, stageProps.tabBarProps.orderedTabs])
  const homeWorkspaceItems = homeTabIds
    .filter((id) => id === activeHomeId || visitedHomeIds.includes(id))
    .map((id) => {
      const isActive = id === activeHomeId
      const shouldAnimateEntrance = isActive && (initialHomeEntrancePending || peekHomeTabTransition(`home:${id}`))
      return (
        <div
          key={`home:${id}`}
          className={'workspace-content-stack__item ' + (isActive ? 'is-active' : '')}
          data-workspace-tab-id={id}
          aria-hidden={!isActive}
          inert={!isActive}
        >
          <WorkspaceStage
            {...stageProps}
            activeLocalTab={{
              kind: 'home',
              backgroundSessionsRequest: stageProps.tabBarProps.orderedTabs.flatMap((entry) =>
                entry.kind === 'local' && entry.id === id ? [entry.backgroundSessionsRequest] : []
              )[0]
            }}
            activeHomeTabId={id}
            isWorkspaceActive={isActive}
            suppressHomeEntrance={!shouldAnimateEntrance}
          />
        </div>
      )
    })
  const showUncachedBaseWorkspace = showBaseWorkspace && !homeTabIds.includes(activeHomeId ?? '')

  return (
    <div className="workspace-content-stack">
      {showUncachedBaseWorkspace ? (
        <div key="base-workspace" className="workspace-content-stack__item is-active" aria-hidden="false">
          <WorkspaceStage {...stageProps} />
        </div>
      ) : null}
      {versionControlTabs}
      {fileTransferTab ? (
        <div
          className={
            'workspace-content-stack__item ' + (stageProps.activeLocalTab?.kind === 'transfers' ? 'is-active' : '')
          }
          aria-hidden={stageProps.activeLocalTab?.kind !== 'transfers'}
          inert={stageProps.activeLocalTab?.kind !== 'transfers'}
        >
          <FileTransferWorkspace
            api={stageProps.desktopApi}
            onApplySnapshot={stageProps.onApplySnapshot}
            tabs={workspaceTabs}
            sessions={stageProps.sessions}
            initialTabId={fileTransferTab.initialTabId}
            initialPath={fileTransferTab.initialPath}
            isActive={stageProps.activeLocalTab?.kind === 'transfers'}
            onBackToHome={
              fileTransferTab.fromHome && onReturnTabToHome ? () => onReturnTabToHome(fileTransferTab.id) : undefined
            }
          />
        </div>
      ) : null}
      {homeWorkspaceItems}
      {sessionWorkspaceItems}
    </div>
  )
}
