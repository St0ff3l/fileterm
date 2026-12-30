import { useMemo, useRef, useState, type CSSProperties } from 'react'
import type { ConnectionFolder, ConnectionProfile, SessionSnapshot, WorkspaceTab } from '@fileterm/core'
import { MaterialIcon, type MaterialIconName } from '../../components/common/material-icon/material-icon'
import { AlignedLabel, SidebarAlignedLabel } from '../../components/common/icon-label/icon-label'
import { SidebarUpdateHint } from '../../components/common/sidebar-update-hint/sidebar-update-hint'
import { connectionProfileSummary } from '../../app/connection-profile-summary'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { StatusIndicator } from '../common/status-indicator'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { buildConnectionTree, type ConnectionTreeNode } from '../connections/connection-tree'
import { lastSessionTabIdForProfile } from '../../hooks/session-tab-memory'
import type { ServerManagementPage as Page } from './server-management-types'
import './server-management-sidebar.css'

function serverIcon(profile: ConnectionProfile): MaterialIconName {
  return profile.type === 'serial' ? 'usb' : 'dns'
}

export function ServerManagementSidebar({
  profiles,
  folders,
  sessions,
  workspaceTabs,
  page,
  selectedFolderId,
  activeSessionTabId,
  isVersionControlActive,
  onOpenVersionControl,
  collapsed,
  onNavigate,
  onActivateSession
}: {
  profiles: ConnectionProfile[]
  folders: ConnectionFolder[]
  sessions: Record<string, SessionSnapshot>
  workspaceTabs: WorkspaceTab[]
  page: Page
  selectedFolderId: string | null
  activeSessionTabId: string | null
  isVersionControlActive: boolean
  onOpenVersionControl?(): void
  collapsed: boolean
  onNavigate(page: Page, folderId?: string | null): void
  onActivateSession(tabId: string): void
}) {
  const connectedTabs = useMemo(
    () =>
      workspaceTabs.filter(
        (tab) => tab.sessionType !== 'local' && tab.status === 'connected' && sessions[tab.id]?.connected
      ),
    [sessions, workspaceTabs]
  )
  const tree = useMemo(() => {
    const connectedProfileIds = new Set(connectedTabs.map((tab) => tab.profileId))
    const filterConnected = (nodes: ConnectionTreeNode[]): ConnectionTreeNode[] =>
      nodes.flatMap<ConnectionTreeNode>((node) => {
        if (node.type !== 'folder') return connectedProfileIds.has(node.id) ? [node] : []
        const children = filterConnected(node.children)
        return children.length ? [{ ...node, children }] : []
      })
    return filterConnected(buildConnectionTree(profiles, folders).roots)
  }, [connectedTabs, folders, profiles])
  const treeRef = useRef<HTMLUListElement>(null)
  const navRef = useRef<HTMLElement>(null)
  const tabsByProfile = useMemo(() => {
    const grouped = new Map<string, WorkspaceTab[]>()
    connectedTabs.forEach((tab) => grouped.set(tab.profileId, [...(grouped.get(tab.profileId) ?? []), tab]))
    return grouped
  }, [connectedTabs])
  const [collapsedFolders, setCollapsedFolders] = useState<Set<string>>(
    () => new Set(folders.filter((folder) => folder.isExpanded === false).map((folder) => folder.id))
  )
  const selectProfile = (profileId: string) => {
    const profileTabs = tabsByProfile.get(profileId) ?? []
    // Reopen the terminal tab the user last used for this server.
    const rememberedTabId = lastSessionTabIdForProfile(profileId)
    const openTab = profileTabs.find((tab) => tab.id === rememberedTabId) ?? profileTabs[0]
    if (openTab) onActivateSession(openTab.id)
  }

  const renderNode = (node: ConnectionTreeNode, depth = 0) => {
    if (node.type === 'folder') {
      const expanded = !collapsedFolders.has(node.id)
      const profileCount = countProfiles(node)
      return (
        <li className="management-tree-folder" key={node.id}>
          <div className="management-tree-row" style={{ '--tree-depth': depth } as CSSProperties}>
            <button
              aria-expanded={expanded}
              aria-label={`${expanded ? t.collapse : t.expand} ${node.name}`}
              className="management-tree-expand"
              onClick={() =>
                setCollapsedFolders((current) => {
                  const next = new Set(current)
                  if (next.has(node.id)) next.delete(node.id)
                  else next.add(node.id)
                  return next
                })
              }
              type="button"
            >
              <MaterialIcon name="chevron_right" />
            </button>
            <button
              aria-current={selectedFolderId === node.id ? 'page' : undefined}
              className={`management-tree-item ${selectedFolderId === node.id ? 'is-selected' : ''}`}
              onClick={() => onNavigate('overview', node.id)}
              title={node.name}
              type="button"
            >
              <MaterialIcon name="folder" />
              {!collapsed ? (
                <>
                  <SidebarAlignedLabel className="management-tree-label">{node.name}</SidebarAlignedLabel>
                  <SidebarAlignedLabel className="management-tree-count">{profileCount}</SidebarAlignedLabel>
                </>
              ) : null}
            </button>
          </div>
          {expanded ? <ul>{node.children.map((child) => renderNode(child, depth + 1))}</ul> : null}
        </li>
      )
    }

    const profileTabs = tabsByProfile.get(node.id) ?? []
    // Highlight the server whenever any of its terminal tabs is the active one,
    // not only the first tab of the group.
    const isCurrentProfile = profileTabs.some((tab) => tab.id === activeSessionTabId)
    const hasConnectedTab = profileTabs.some((tab) => sessions[tab.id]?.connected)
    const tabCountLabel = profileTabs.length ? `${profileTabs.length} ${t.hostRailTabCount}` : null
    const accessibleLabel = [node.name, connectionProfileSummary(node), tabCountLabel].filter(Boolean).join(' · ')
    return (
      <li className="management-tree-profile" key={node.id}>
        <button
          aria-label={accessibleLabel}
          aria-current={isCurrentProfile ? 'true' : undefined}
          className={`management-tree-item ${isCurrentProfile ? 'is-current' : ''}`}
          onClick={() => selectProfile(node.id)}
          style={{ '--tree-depth': depth } as CSSProperties}
          title={accessibleLabel}
          type="button"
        >
          <MaterialIcon name={serverIcon(node)} />
          {!collapsed ? (
            <span className="management-tree-profile-copy">
              <AlignedLabel as="strong">{node.name}</AlignedLabel>
              <AlignedLabel as="small">{connectionProfileSummary(node)}</AlignedLabel>
            </span>
          ) : null}
          {!collapsed && profileTabs.length ? (
            <span aria-hidden="true" className="management-tree-profile-count">
              <AlignedLabel>{profileTabs.length}</AlignedLabel>
            </span>
          ) : null}
          {!collapsed && hasConnectedTab ? (
            <StatusIndicator aria-label={t.hostStatusConnected} status="connected" />
          ) : null}
        </button>
      </li>
    )
  }

  const navItems: Array<{
    page: Page | 'version-control'
    label: string
    icon: MaterialIconName | 'history' | 'log' | 'svn'
  }> = [
    { page: 'overview', label: t.serverDashboardTitle, icon: 'dashboard' },
    { page: 'server-topology', label: t.serverTopology, icon: 'edit_note' },
    { page: 'connection-manager', label: t.connectionManager, icon: 'settings_ethernet' },
    { page: 'proxy-manager', label: t.proxyManager, icon: 'shield' },
    { page: 'command-manager', label: t.commandManager, icon: 'terminal' },
    { page: 'ssh-key-manager', label: t.sshKeyManager, icon: 'key' },
    { page: 'background-sessions', label: t.backgroundSessions, icon: 'history' },
    { page: 'mcp-call-log', label: t.mcpCallRecordsTitle, icon: 'log' }
  ]
  if (onOpenVersionControl) navItems.push({ page: 'version-control', label: t.versionControl, icon: 'svn' })
  navItems.push({ page: 'settings', label: t.settings, icon: 'settings' })
  // A session tab in front means no management page is visible, so the nav
  // should not keep claiming one of its entries is current.
  const activePage = isVersionControlActive ? 'version-control' : activeSessionTabId ? undefined : page

  return (
    <div className="server-management-sidebar-content">
      <div className="server-management-nav-region">
        <nav ref={navRef} aria-label={t.serverManagementNavigation} className="server-management-nav">
          {navItems.map(({ page: itemPage, label, icon }) => (
            <button
              aria-current={activePage === itemPage ? 'page' : undefined}
              aria-label={label}
              className={`sidebar-nav-link ${activePage === itemPage ? 'active' : ''}`}
              key={itemPage}
              onClick={
                itemPage === 'version-control'
                  ? onOpenVersionControl
                  : () => onNavigate(itemPage, itemPage === 'overview' ? null : selectedFolderId)
              }
              title={itemPage === 'version-control' ? `${label} · ${t.localComputer}` : label}
              type="button"
            >
              {icon === 'history' ? (
                <AppIcon name="history" size={18} strokeWidth={1.4} />
              ) : icon === 'svn' ? (
                <AppIcon name="svn" size={18} strokeWidth={1.4} />
              ) : icon === 'log' ? (
                <AppIcon name="log" size={18} />
              ) : (
                <MaterialIcon name={icon} />
              )}
              {!collapsed ? (
                <SidebarAlignedLabel className="server-management-nav-label">{label}</SidebarAlignedLabel>
              ) : null}
            </button>
          ))}
        </nav>
        <VerticalScrollbar ariaLabel={t.serverManagementNavigation} scrollRef={navRef} />
      </div>

      <section aria-label={t.serverConnections} className="server-management-connections">
        {!collapsed ? <h3>{t.serverConnections}</h3> : null}
        {tree.length ? (
          <div className="server-management-tree-container">
            <ul className="server-management-tree" ref={treeRef}>
              {tree.map((node) => renderNode(node))}
            </ul>
            <VerticalScrollbar ariaLabel={t.serverConnections} scrollRef={treeRef} />
          </div>
        ) : !collapsed ? (
          <p className="server-management-empty">{t.noActiveServerConnections}</p>
        ) : null}
      </section>

      <div className="server-management-sidebar-footer">
        <SidebarUpdateHint active collapsed={collapsed} />
      </div>
    </div>
  )
}

function countProfiles(node: ConnectionTreeNode): number {
  return node.type === 'folder' ? node.children.reduce((count, child) => count + countProfiles(child), 0) : 1
}
