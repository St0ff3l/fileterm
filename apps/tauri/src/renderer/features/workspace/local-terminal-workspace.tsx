import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { useId, type ComponentProps } from 'react'
import type { SessionSnapshot, WorkspaceTab } from '@fileterm/core'
import { TerminalView } from '../../components/terminal-view'
import { t } from '../../i18n'
import { CommandCenter } from '../commands/command-center'
import { LocalTerminalFrame } from './local-terminal-frame'
import { SplitPaneLayout } from './split-pane-layout'
import './local-terminal-workspace.css'

/** A local shell is a normal workspace tab with its own PTY, not a home-page view. */
export function LocalTerminalWorkspace({
  activeTab,
  activeSession,
  terminalTab,
  terminalSession,
  isActive = true,
  commandsOpen,
  onToggleCommands,
  onOpenCommandManager,
  commandProps,
  onRestart,
  onCloseTab,
  splitRootTab,
  splitPaneSessions,
  activePaneTabId,
  onClosePane,
  onSplitPane,
  onActivatePane,
  onSetPaneWeights
}: {
  activeTab: WorkspaceTab
  activeSession: SessionSnapshot
  terminalTab: WorkspaceTab
  terminalSession: SessionSnapshot
  isActive?: boolean
  commandsOpen: boolean
  onToggleCommands(): void
  onOpenCommandManager(): void
  commandProps?: Omit<
    ComponentProps<typeof CommandCenter>,
    'activeTab' | 'localConnected' | 'sendTargets' | 'onExecute'
  >
  onRestart(tabId: string): Promise<void>
  onCloseTab(): void
  splitRootTab?: WorkspaceTab
  splitPaneSessions: Record<string, SessionSnapshot>
  activePaneTabId?: string
  onClosePane(paneTabId: string): void
  onSplitPane(paneTabId: string, direction: 'row' | 'column'): void
  onActivatePane(paneTabId: string): void
  onSetPaneWeights(panePath: number[], weights: number[]): void
}) {
  const isSplit = Boolean(splitRootTab?.paneRoot)
  const commandsId = useId()
  const targetLabel = t.localTerminalCommandTarget.replace('{target}', () => terminalTab.title)

  const commandPanel = commandProps ? (
    <div className="file-manager local-terminal-commands">
      <div className="file-tabs">
        <div className="file-tabs-left">
          <button
            aria-controls={commandsId}
            aria-expanded={commandsOpen}
            className={commandsOpen ? 'active' : ''}
            type="button"
            onClick={onToggleCommands}
          >
            <AlignedLabel alignTo="button">{t.command}</AlignedLabel>
          </button>
        </div>
        {commandsOpen ? (
          <>
            <span className="file-current-path file-pane-view-label" title={targetLabel}>
              {targetLabel}
            </span>
            <div className="file-tab-actions file-tab-actions-command">
              <button
                className="flat-button compact command-manager-launch"
                type="button"
                onClick={onOpenCommandManager}
              >
                <AlignedLabel alignTo="button">{t.commandManager}</AlignedLabel>
              </button>
            </div>
          </>
        ) : null}
      </div>
      <div className="local-terminal-command-content" id={commandsId} hidden={!commandsOpen}>
        {commandsOpen && isActive ? (
          <>
            <p className="local-terminal-command-hint">{t.localTerminalCommandHint}</p>
            <CommandCenter
              key={terminalTab.id}
              {...commandProps}
              activeTab={terminalTab}
              localConnected={terminalSession.connected}
            />
          </>
        ) : null}
      </div>
    </div>
  ) : null

  return (
    <section
      className={`local-terminal-workspace ${isSplit ? 'is-terminal-split' : ''} ${commandProps && commandsOpen ? 'has-commands' : ''}`}
      aria-label={t.localTerminal}
    >
      <LocalTerminalFrame commandPanel={commandPanel}>
        {splitRootTab?.paneRoot ? (
          <SplitPaneLayout
            rootTab={splitRootTab}
            sessions={splitPaneSessions}
            isWorkspaceActive={isActive}
            activePaneTabId={activePaneTabId}
            onClosePane={onClosePane}
            onCloseTab={onCloseTab}
            onSplitPane={onSplitPane}
            onActivatePane={onActivatePane}
            onResizeEnd={onSetPaneWeights}
            onReconnectPane={onRestart}
            closedMessage={t.localTerminalExited}
            reconnectHint={t.pressEnterToRestartLocalTerminal}
          />
        ) : (
          <TerminalView
            // A local PTY can run the same high-frequency alternate-screen
            // TUIs as SSH. Isolate its xterm lifecycle from other tabs.
            key={activeTab.id}
            profileId={activeTab.profileId}
            bootText={activeSession.terminalTranscript ?? ''}
            sessionType="local"
            sessionRevision={activeSession.aiSessionRevision}
            isActive={isActive}
            closedMessage={t.localTerminalExited}
            connected={activeSession.connected}
            connecting={activeTab.status === 'connecting'}
            onReconnect={() => onRestart(activeTab.id)}
            onSplitPane={(direction) => onSplitPane(activeTab.id, direction)}
            onCloseTab={onCloseTab}
            reconnectHint={t.pressEnterToRestartLocalTerminal}
            tabId={activeTab.id}
          />
        )}
      </LocalTerminalFrame>
    </section>
  )
}
