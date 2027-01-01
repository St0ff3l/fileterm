import { AiCopilotToolActivity } from '../../../src/renderer/features/ai/ai-copilot-tool-activity'
import review from '../../../../gpui/src/visual/copilot_review.json'
import {
  DEFAULT_RESOURCE_MONITORING_METRICS,
  type ActionApprovalRequest,
  type AiToolCallProposal
} from '@fileterm/core'
import { CloseButton } from '../../../src/renderer/features/common/close-button'
import { formatAppError } from '../../../src/renderer/app/app-error-utils'
import { SerialToolbar } from '../../../src/renderer/features/serial/serial-toolbar'
import { t } from '../../../src/renderer/i18n'
import { ConfirmActionDialog } from '../../../src/renderer/components/common/confirm-action-dialog/confirm-action-dialog'
import React from 'react'
import { APP_EVENT, onAppEvent } from '../../../src/renderer/lib/app-events'
import { withParentRow } from '../../../src/renderer/app/app-utils'
import { AiCopilotPanel } from '../../../src/renderer/features/ai/ai-copilot-panel'
import { HostToolsWing } from '../../../src/renderer/features/layout/host-tools-wing'
import { SystemSidebarShell } from '../../../src/renderer/features/system/system-sidebar-shell'
import { TransferBar } from '../../../src/renderer/features/transfers/transfer-bar'
import { SessionWorkspace } from '../../../src/renderer/features/workspace/session-workspace'
import session from '../../../../gpui/src/session/fixture.json'
import regions from '../../../../gpui/src/visual/workspace_regions.json'

export const fileMenuScenes = ['workspace-file-menu', 'workspace-file-archive', 'workspace-file-upload']
const noop = () => {}
const subscribe = () => noop
const tab = session.tabs[0]
const target = { tabId: tab.id, title: tab.title, revision: 'region-preview', sshUser: 'demo' }
const provider = {
  id: 'test',
  name: 'Local',
  kind: 'openai-compatible-chat',
  model: 'first',
  models: ['first', 'second'],
  baseUrl: 'https://example.invalid',
  enabled: true,
  usable: true,
  isDefault: true,
  hasApiKey: false
}

export const workspaceApi = {
  getSnapshot: async () => session,
  onWorkspaceSnapshot: async () => noop,
  getTerminalCommandHistory: async () => [],
  compareAndSetTerminalCommandHistory: async () => true,
  getUiPreferences: async () => ({ compactTabBar: true }),
  onUiPreferencesChanged: subscribe,
  onTerminalData: subscribe,
  onTerminalState: subscribe,
  onTerminalZoomRequest: subscribe,
  onTerminalGestureZoomRequest: subscribe,
  resizeTerminal: async () => {},
  writeDiagnosticLog: async () => {},
  onActionApprovalRequest: subscribe,
  onAiStream: subscribe,
  onAiChatEvent: subscribe,
  getAiCopilotModeState: async () => ({
    mode: 'pure-conversation',
    attachTerminalContext: false,
    autoModeGuardrails: { dangerousCommandRestrictionsEnabled: true }
  }),
  listAiProviders: async () => [provider],
  listAiConversations: async () => [regions.conversation],
  getAiConversation: async () => regions.conversation,
  queryHostTool: async (_tab, _revision, query) => {
    const output = regions.tools[query.kind]
    if (!output) throw new Error('No fixture for ' + query.kind)
    return { exitCode: 0, output, timedOut: false, outputTruncated: false }
  }
}

function Tools({ saved = false }) {
  return (
    <HostToolsWing
      width={320}
      isResizing={false}
      usesCustomWindowChrome={window.fileterm?.platform !== 'darwin'}
      onResizeStart={noop}
      onClose={noop}
      target={{ ...target, hasSavedSudoPassword: saved }}
      listCache={new Map()}
    />
  )
}

function ToolReview() {
  const [busy, setBusy] = React.useState(false)
  return (
    <div
      className="workspace-preview-region"
      style={{ width: 340, containerName: 'ai-copilot', containerType: 'inline-size' }}
    >
      <AiCopilotToolActivity
        activity={{ proposal: review.proposal as AiToolCallProposal }}
        approval={review.approval as ActionApprovalRequest}
        isResolvingApproval={busy}
        onResolveApproval={() => setBusy(true)}
        onExecuteTerminalCommand={async () => {}}
      />
    </div>
  )
}

function Copilot({ activeSession }) {
  return (
    <AiCopilotPanel
      activeTab={tab}
      rootTab={tab}
      activeSession={activeSession}
      onClose={noop}
      onResizeStart={noop}
      onOpenSettings={noop}
    />
  )
}

export function WorkspacePreview({ id }) {
  const [error, setError] = React.useState(
    id === 'workspace-log-saved'
      ? `${t.sessionLogSaved}: /demo/session.log`
      : id === 'workspace-log-failed'
        ? formatAppError(t.sessionLogSaveFailed, 'Session disconnected', 'zhCN')
        : null
  )
  React.useEffect(
    () => (id === 'workspace-history-conflict' ? onAppEvent(APP_EVENT.commandHistoryError, setError) : undefined),
    [id]
  )
  const [height, setHeight] = React.useState(id === 'workspace-sftp' ? 320 : 216)
  if (id.startsWith('workspace-serial-')) {
    return <SerialToolbar tabId={tab.id} profileId={tab.profileId} revision="preview" connected />
  }
  if (id.startsWith('workspace-close-')) {
    const [title, description] = id.endsWith('-connecting')
      ? [t.closeShortcutConnectingTitle, t.closeShortcutConnectingDescription]
      : id.endsWith('-last')
        ? [t.closeShortcutLastActiveTitle, t.closeShortcutLastActiveDescription]
        : [t.closeShortcutActiveTitle, t.closeShortcutActiveDescription]
    return (
      <ConfirmActionDialog
        title={title}
        description={description.replace('{name}', tab.title)}
        initialFocus="none"
        confirmLabel={t.closeShortcutCloseTab}
        onClose={noop}
        onConfirm={noop}
      />
    )
  }
  const connecting = id === 'workspace-connecting'
  const compact = id === 'workspace-compact'
  const expanded = id === 'workspace-ai'
  const pair = id === 'workspace-split' || id === 'workspace-send-split' || id.startsWith('workspace-pane-')
  const split = pair || id === 'workspace-nested'
  const root = {
    ...tab,
    status: connecting ? 'connecting' : 'connected',
    paneRoot: split ? (pair ? regions.pair : regions.nested) : undefined
  }
  const current = {
    ...session.sessions[tab.id],
    aiSessionRevision: target.revision,
    ...(id.startsWith('workspace-paste-') ? { deviceMode: 'network-device' } : {}),
    ...(id === 'workspace-sftp'
      ? { remoteCapabilities: { ...session.sessions[tab.id].remoteCapabilities, ...regions.sftp } }
      : {}),
    ...(id === 'workspace-process-tip'
      ? {
          systemMetrics: {
            ...session.sessions[tab.id].systemMetrics,
            topProcesses: session.sessions[tab.id].systemMetrics.topProcesses.map((process, i) =>
              i ? process : { ...process, command: regions.longCommand }
            )
          }
        }
      : {}),
    ...(connecting
      ? { connected: false, remoteFiles: [], systemMetrics: undefined, terminalTranscript: '连接主机...\r\n' }
      : {})
  }
  const child = (id) => ({ ...current, terminalTranscript: 'demo@dev-server:' + id + '$ ', aiSessionRevision: id })
  const panes = { [tab.id]: current, right: child('right'), bottom: child('bottom') }
  const common = { className: 'workspace-preview-region is-compact-tabbar' }
  if (id.startsWith('tools-tmux-attach') || id.startsWith('tools-containers-auth-'))
    return (
      <div
        {...common}
        style={{
          '--window-tabbar-height': '36px',
          display: 'flex',
          justifyContent: 'flex-end',
          background: 'var(--surface-canvas)',
          width: '100vw',
          height: '100vh'
        }}
      >
        <Tools saved={id.startsWith('tools-containers-auth-')} />
      </div>
    )
  if (id.startsWith('tools-'))
    return (
      <div {...common} style={{ '--window-tabbar-height': '36px', display: 'flex', width: 320, height: 808 }}>
        <Tools />
      </div>
    )
  if (id.startsWith('copilot-review-')) return <ToolReview />
  if (id.startsWith('copilot-'))
    return (
      <div
        {...common}
        style={{
          '--window-tabbar-height': '36px',
          position: 'relative',
          width: 368,
          height: 780,
          '--ai-copilot-panel-width': '368px'
        }}
      >
        <Copilot activeSession={current} />
      </div>
    )
  const active = split ? { ...tab, id: 'right' } : root
  const menu = fileMenuScenes.includes(id)
  const workspace = (
    <div
      className={menu ? 'is-compact-tabbar' : common.className}
      style={{
        '--window-tabbar-height': '36px',
        width: expanded ? 1608 : 1280,
        height: 720,
        display: 'flex',
        overflow: 'hidden',
        background: 'var(--surface-sidebar)'
      }}
    >
      <div style={{ width: compact ? 44 : 220, flexShrink: 0 }}>
        <SystemSidebarShell
          activeProfile={session.profiles[0]}
          activeTabId={tab.id}
          activeSession={current}
          connectionStatus={root.status}
          collapsed={compact}
          showResourceMeters
          visibleMetrics={DEFAULT_RESOURCE_MONITORING_METRICS}
          isResizing={false}
          onMonitoringSnapshot={noop}
          onOpenSystemInfo={noop}
          onResizeStart={noop}
          onRestoreWidth={noop}
          onToggleCollapsed={noop}
        />
      </div>
      <div
        style={{
          flex: 1,
          minWidth: 0,
          marginRight: expanded ? 0 : 12,
          position: id.startsWith('workspace-log-') ? 'relative' : undefined
        }}
      >
        {error && (
          <div className="status-message" role="alert">
            <span className="status-message-text">{error}</span>
            <CloseButton
              className="status-message-close"
              aria-label={t.closeTab}
              onClick={() => setError(null)}
              size="compact"
            />
          </div>
        )}
        <SessionWorkspace
          activeTab={root}
          splitRootTab={root}
          splitPaneSessions={panes}
          activePaneTabId={active.id}
          terminalActiveTab={active}
          activeSession={current}
          terminalActiveSession={panes[active.id]}
          isWorkspaceRefreshing={connecting}
          activeView={id.startsWith('workspace-send-') ? 'command' : 'file'}
          filePaneMode="local"
          filePanelHeight={height}
          filePanelRatio={id === 'workspace-sftp' ? (320 / 720) * 100 : 30}
          filePanelSnapTarget={id === 'workspace-sftp' ? null : 'disk-header'}
          onFilePanelHeightChange={setHeight}
          onOpenVersionControl={menu ? noop : undefined}
          localItems={withParentRow(session.localPath, session.localFiles)}
          localPath={session.localPath}
          localPanePath={session.localPath}
          localCutPaths={[]}
          remoteCutPaths={[]}
          remoteFileAccessMode="user"
          commandPaneWidth={300}
          commandFolders={[]}
          commandTemplates={[]}
          onCommandPaneWidthChange={noop}
          onSendTerminalCommand={async (command) => {
            if (id !== 'workspace-send-split') return
            if (command === 'unavailable') {
              setError(t.commandNoAvailableTargets)
              throw new Error(t.commandNoAvailableTargets)
            }
            await new Promise<void>((resolve) => {
              window.addEventListener('preview-send-complete', () => resolve(), { once: true })
            })
          }}
          terminalDockSendScope="current"
          terminalDockSelectedTabIds={[]}
          sendTargets={[{ tabId: tab.id, index: 2, title: tab.title, isCurrent: true }]}
        />
      </div>
      {expanded && (
        <>
          <div
            style={{
              position: 'relative',
              width: 368,
              height: 780,
              marginTop: -36,
              '--ai-copilot-panel-width': '368px'
            }}
          >
            <Copilot activeSession={current} />
          </div>
          <div style={{ display: 'flex', width: 320, height: 808, marginLeft: 8, marginTop: -64 }}>
            <Tools />
          </div>
        </>
      )}
    </div>
  )
  if (!menu && id !== 'workspace-background-pending') return workspace
  return (
    <div {...common} style={{ width: 1280 }}>
      {workspace}
      <TransferBar
        activeCount={0}
        activeTabId={tab.id}
        activeTabStatus={root.status}
        isPending={id === 'workspace-background-pending'}
        onOpen={noop}
      />
    </div>
  )
}
