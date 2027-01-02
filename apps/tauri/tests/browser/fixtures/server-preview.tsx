import React from 'react'
import { HostRail } from '../../../src/renderer/features/layout/host-rail'
import { ServerManagementOverview } from '../../../src/renderer/features/server-management/server-management-overview'
import { ServerTopologyPage } from '../../../src/renderer/features/server-management/server-topology-page'
import { TOPOLOGY_STORAGE_KEY } from '../../../src/renderer/features/server-management/server-topology-model'
import { hydrateServerInsights } from '../../../src/renderer/features/server-management/server-insights-store'
import '../../../src/renderer/features/workspace/home-workspace.css'
import data from '../../../../gpui/src/visual/server_regions.json'
import batchFilter from '../../../../gpui/src/visual/server_batch_filter.json'

const noop = () => {}
const subscribe = () => noop
export const serverApi = {
  platform: 'win32',
  isDesktop: true,
  getUiPreferences: async () => ({
    localTerminalShells: { win32: 'pwsh.exe' },
    autoCheckUpdates: true,
    updateChannel: 'beta'
  }),
  getUiStateItem: async (key) =>
    key === 'server-management.insights.v1'
      ? JSON.stringify(data.config)
      : key === 'server-management.connection-history.v1'
        ? JSON.stringify(data.history)
        : null,
  listImportedFonts: async () => [],
  listLocalTerminalShells: async () => data.shells,
  getSecuritySettings: async () => data.security,
  onSecuritySettingsChanged: subscribe,
  onUpdateStatus: subscribe,
  onUiPreferencesChanged: subscribe
}
export const updatePreviews = data.updates

const common = {
  profiles: data.profiles,
  workspaceTabs: [],
  sessions: {},
  folders: [],
  commandFolders: [],
  commandTemplates: [],
  maskConnectionAddresses: false,
  selectedFolderId: null,
  onSelectFolder: noop,
  onConnectProfile: noop,
  onDisconnectSession: noop,
  onActivateSession: noop,
  onCreateConnection: noop,
  onEditConnection: noop,
  onDeleteConnection: noop,
  onUpdateConnectionOrder: noop
}
export function ServerPreview({ id, settings }) {
  const overview = id === 'server-overview' || id === 'server-list' || id === 'server-batch-filter-selected'
  const props =
    id === 'server-batch-filter-selected'
      ? {
          ...common,
          profiles: batchFilter.profiles,
          workspaceTabs: batchFilter.tabs,
          sessions: batchFilter.sessions,
          onOpenVersionControl: noop
        }
      : common
  const topology = id.startsWith('server-topology')
  React.useEffect(() => {
    void hydrateServerInsights()
  }, [])
  if (topology) localStorage.setItem(TOPOLOGY_STORAGE_KEY, JSON.stringify(data.board))
  return (
    <div
      className="workspace-preview-region is-compact-tabbar"
      style={{
        display: 'grid',
        width: 1280,
        height: 756,
        gridTemplateColumns: '220px 1fr',
        gridTemplateRows: '0 756px 0'
      }}
    >
      <HostRail
        collapsed={false}
        isResizing={false}
        width={220}
        onToggleCollapsed={noop}
        onResizeStart={noop}
        onWidthChange={noop}
        management={{
          ...props,
          activeSessionTabId: null,
          page: overview ? 'overview' : topology ? 'server-topology' : 'settings',
          navigate: noop
        }}
      />
      <div className="home-workspace is-management-mode" style={{ gridColumn: 2, gridRow: 2, height: '100%' }}>
        <main className="home-main-content">
          <div className={'home-content-body scrollbar-scroll ' + (overview ? 'is-server-management-overview' : '')}>
            <div className="page-transition">
              {overview ? (
                <ServerManagementOverview {...props} />
              ) : topology ? (
                <ServerTopologyPage {...common} />
              ) : (
                settings
              )}
            </div>
          </div>
          <footer className="home-footer">
            <div className="footer-copyright">© 2026 FileTerm Team. MIT Licensed.</div>
          </footer>
        </main>
      </div>
    </div>
  )
}
