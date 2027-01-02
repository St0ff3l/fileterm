import React from 'react'
import { DEFAULT_VERSION_CONTROL_FILE_ICON_THEME, type ThemeVariant } from '@fileterm/core'
import { resolveFileIconTheme, VersionControlFileIconThemeProvider } from '../../../src/renderer/app/file-icon-theme'
import { SvnWorkspace } from '../../../src/renderer/features/svn/svn-workspace'
import { VersionControlWorkspace } from '../../../src/renderer/features/version-control/version-control-workspace'
import { RECENT_VC_REPOS_KEY } from '../../../src/renderer/features/version-control/recent-repos'
import regions from '../../../../gpui/src/visual/version_regions.json'

const noop = () => {}
export const svnProfile = {
  id: 'docs',
  type: 'svn' as const,
  host: 'svn.example.com',
  port: 443,
  username: 'demo',
  order: 0,
  ...regions['version-svn-repository'].profile
}

function versionScene(id: string) {
  const scene = regions[id]
  return scene.base ? { ...regions[scene.base], ...scene } : scene
}

export function versionApi(id: string) {
  const scene = versionScene(id)
  localStorage.removeItem(RECENT_VC_REPOS_KEY)
  return {
    platform: 'darwin',
    isDesktop: true,
    svnCli: async (install: boolean) => {
      if (!install) return scene.cli === 'manual' ? 'manual' : 'Homebrew'
      if (scene.cli === 'busy') return new Promise<never>(noop)
      if (scene.cli === 'failed') throw Error('Installation failed')
      return 'installed'
    },
    versionControl: async (target, _kind, { action }) => {
      if (scene.ssh && (target.tabId !== scene.ssh.id || target.expectedSessionRevision !== scene.ssh.revision)) {
        throw Error('Unexpected SSH preview session')
      }
      switch (action) {
        case 'locate':
          return { kind: scene.kind, workingCopy: scene.path }
        case 'status':
          return scene.status
        case 'compare':
          return { original: scene.diff.original, modified: scene.diff.modified }
        case 'log':
          return { logs: scene.logs }
        default:
          throw Error('Unexpected version control request: ' + action)
      }
    },
    svn: async (_tab, { action }) => {
      switch (action) {
        case 'list':
          return { entries: [...scene.entries] }
        case 'log':
          return { logs: scene.logs }
        case 'cat':
          return { output: scene.output }
        default:
          throw Error('Unexpected SVN request: ' + action)
      }
    }
  }
}

export function VersionPreview({ id, variant }: { id: string; variant: ThemeVariant }) {
  const scene = versionScene(id)
  const theme = resolveFileIconTheme(DEFAULT_VERSION_CONTROL_FILE_ICON_THEME, variant)
  return (
    <VersionControlFileIconThemeProvider value={theme}>
      {scene.kind === 'repository' ? (
        <SvnWorkspace
          tabId="docs"
          profile={svnProfile}
          status={scene.cli ? 'error' : 'connected'}
          summary={scene.summary ?? ''}
          isActive
          maskConnectionAddresses={false}
          onReconnect={noop}
        />
      ) : (
        <VersionControlWorkspace
          initialPath={scene.path}
          remoteTabId={scene.ssh?.id}
          expectedSessionRevision={scene.ssh?.revision}
          hostName={scene.ssh?.title}
          isActive
          isConnected
          maskConnectionAddresses={false}
          svnProfiles={scene.profile ? [svnProfile] : []}
          onBackToHome={scene.ssh ? undefined : noop}
          onOpenSvn={noop}
          onCreateSvn={noop}
        />
      )}
    </VersionControlFileIconThemeProvider>
  )
}
