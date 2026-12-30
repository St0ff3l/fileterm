import { useMemo } from 'react'
import type { SvnProfile } from '@fileterm/core'
import type { AppViewModel } from '../layout/app-view-model'
import { VersionControlWorkspace } from '../version-control/version-control-workspace'

/** Keep the selected repository and draft in each tab, including when its SSH session disappears. */
export function VersionControlTabs({ model }: { model: AppViewModel }) {
  const { desktopApi, workspace, maskConnectionAddresses, sessionSecurity } = model.shell
  const { localTabs, activeLocalTab, visibleWorkspaceTabs, openProfile, openCreateSvnConnection, returnTabToHome } =
    model.workspace
  const svnProfiles = useMemo(
    () => workspace.profiles.filter((profile) => profile.type === 'svn'),
    [workspace.profiles]
  )
  if (!desktopApi?.isDesktop) return null

  return localTabs
    .filter((tab) => tab.kind === 'version-control')
    .map(({ id, initialPath, fromHome, remote }) => {
      const isActive = activeLocalTab?.id === id && !sessionSecurity.isLocked
      const source = remote && visibleWorkspaceTabs.find((tab) => tab.id === remote.tabId)
      const session = remote && workspace.sessions[remote.tabId]
      // The same tab ID may acquire a different connection after reconnect. Never
      // update its expected revision or convert a missing remote target to local.
      const isConnected =
        !remote ||
        Boolean(
          source?.sessionType === 'ssh' &&
          source.status === 'connected' &&
          session?.connected &&
          session.sshConnectionId === remote.expectedSessionRevision
        )
      return (
        <div
          key={id}
          className={`workspace-content-stack__item ${isActive ? 'is-active' : ''}`}
          data-workspace-tab-id={id}
          aria-hidden={!isActive}
          inert={!isActive}
        >
          <VersionControlWorkspace
            isActive={isActive}
            initialPath={initialPath}
            remoteTabId={remote?.tabId}
            hostName={remote && maskConnectionAddresses ? 'SSH' : remote?.hostName}
            expectedSessionRevision={remote?.expectedSessionRevision}
            isConnected={isConnected}
            maskConnectionAddresses={maskConnectionAddresses}
            svnProfiles={svnProfiles}
            onOpenSvn={(profile: SvnProfile) => void openProfile(profile.id)}
            onCreateSvn={openCreateSvnConnection}
            onBackToHome={fromHome && !remote ? () => returnTabToHome(id) : undefined}
          />
        </div>
      )
    })
}
