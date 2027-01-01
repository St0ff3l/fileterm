import '../../../src/renderer/features/layout/app-main-workspace.css'
import React from 'react'
import { TabBar, type OrderedTabEntry } from '../../../src/renderer/features/layout/tab-bar'
import { FileTransferWorkspace } from '../../../src/renderer/features/file-transfer/file-transfer-workspace'
import { VersionControlWorkspace } from '../../../src/renderer/features/version-control/version-control-workspace'
import { TransferCenterHost } from '../../../src/renderer/features/transfers/transfer-center-host'
import { formatVersionControlTabTitle } from '../../../src/renderer/hooks/workspace-tabs-utils'
import taskGroups from '../../../../gpui/src/visual/transfer_regions.json'
import sessionFixture from '../../../../gpui/src/session/fixture.json'

const noop = () => {}
export function ToolPreview({ id }: { id: string }) {
  const tasks = id.startsWith('tasks-')
  const transfer = tasks || id.startsWith('tool-transfer-')
  const group = taskGroups[id.slice(6)]
  const transfers = typeof group === 'string' ? taskGroups[group] : group
  const [revision, advance] = React.useReducer((value: number) => value + 1, 0)
  React.useEffect(() => {
    if (!tasks) return
    const update = () => advance()
    window.addEventListener('preview-transfer-snapshot', update)
    return () => window.removeEventListener('preview-transfer-snapshot', update)
  }, [tasks])
  const snapshot =
    id === 'tasks-force' && revision === 1 ? transfers.map((task) => ({ ...task, cleanupPending: false })) : transfers
  const session = id.endsWith('-session') || id.startsWith('tool-transfer-copy-')
  const offline = id.endsWith('-offline')
  const tab = sessionFixture.tabs[0]
  const remote = sessionFixture.sessions[tab.id]
  if (id === 'tasks-mcp' || id === 'tasks-cli') {
    const cli = id === 'tasks-cli'
    const target = sessionFixture.profiles[0]
    return (
      <div
        className="fs-shell has-system-sidebar"
        style={{ '--sidebar-width': '220px', '--host-rail-width': '0px' } as React.CSSProperties}
      >
        <TransferCenterHost
          visible
          fullWidth={false}
          activeTabId={tab.id}
          activeTabStatus={cli ? 'connecting' : 'connected'}
          activeTabSource={cli ? 'cli' : 'mcp'}
          activeJumpHosts={cli ? [] : [{ ...target, id: 'jump', name: '堡垒机', host: 'jump.example.test' }]}
          activeRouteTarget={target}
          transfers={[]}
          sessionTabs={[tab]}
          isPending={cli}
          onApplySnapshot={noop}
          onError={noop}
          onHideToBackground={noop}
        />
      </div>
    )
  }
  const current: OrderedTabEntry = {
    key: 'home:tool',
    kind: 'local',
    id: 'tool',
    tabKind: transfer ? 'transfers' : 'version-control',
    title: transfer ? '文件传输' : formatVersionControlTabTitle(offline)
  }
  const orderedTabs: OrderedTabEntry[] = [current]
  if (session) orderedTabs.unshift({ key: 'session:' + tab.id, kind: 'session', tab })
  if (id.endsWith('-multiple')) orderedTabs.unshift({ ...current, key: 'home:other', id: 'other' })
  return (
    <div
      data-transfer-revision={revision}
      className={`fs-shell tool-preview ${transfer ? 'has-workspace-left-frame' : ''}`}
      style={
        {
          '--sidebar-width': '220px',
          '--brand-width': '220px',
          '--host-rail-width': '0px',
          '--workspace-shell-width': '100vw'
        } as React.CSSProperties
      }
    >
      <TabBar
        orderedTabs={orderedTabs}
        activeHomeTabId="tool"
        activeSessionTabId={null}
        isAiCopilotAvailable={false}
        isAiCopilotOpen={false}
        isWorkspaceFocusMode={false}
        onAddTab={noop}
        onActivateHome={noop}
        onActivateSession={noop}
        onCloseHomeTab={noop}
        onCloseSessionTab={noop}
        onDragEnd={noop}
        onDragEnter={noop}
        onDragStart={noop}
        onOpenTabContext={noop}
        onOpenSettings={noop}
        onToggleAiCopilot={noop}
        onToggleWindowMaximize={noop}
        onToggleWorkspaceFocus={noop}
      />
      <main className="fs-main full-width">
        <div className="workspace-stage">
          <div className="workspace-stage-transition">
            <div className="workspace-content-stack">
              <div className="workspace-content-stack__item is-active">
                {transfer ? (
                  <FileTransferWorkspace
                    api={window.fileterm}
                    tabs={session ? [tab] : []}
                    sessions={session ? sessionFixture.sessions : {}}
                    isActive
                    initialTabId={session ? tab.id : undefined}
                    initialPath={session ? remote.remotePath : undefined}
                    onBackToHome={session ? undefined : noop}
                  />
                ) : (
                  <VersionControlWorkspace
                    initialPath=""
                    isActive
                    remoteTabId={offline ? tab.id : undefined}
                    expectedSessionRevision={offline ? 'previous' : undefined}
                    hostName={offline ? `${remote.loginUser}@${remote.accessHost}` : undefined}
                    isConnected={!offline}
                    maskConnectionAddresses={false}
                    svnProfiles={[]}
                    onBackToHome={offline ? undefined : noop}
                    onOpenSvn={noop}
                    onCreateSvn={noop}
                  />
                )}
              </div>
            </div>
          </div>
        </div>
      </main>
      <div className="workspace-left-frame" aria-hidden="true" />
      <div className="terminal-right-frame is-visible" aria-hidden="true" />
      <TransferCenterHost
        visible
        fullWidth
        desktopApi={window.fileterm}
        activeTabId={null}
        activeTabStatus={null}
        activeTabSource={null}
        transfers={tasks ? [...snapshot] : []}
        sessionTabs={session ? [tab] : []}
        showAll={transfer}
        isPending={false}
        onApplySnapshot={noop}
        onError={noop}
      />
    </div>
  )
}
