import { useCallback, useEffect, useRef, useState } from 'react'
import type { SvnProfile, VersionControlResult, VersionControlTarget } from '@fileterm/core'
import { VersionControlFileIconScope } from '../../app/file-icon-theme'
import { Button } from '../../components/common'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { DropdownSelect } from '../common/dropdown-select'
import { PanePathBar } from '../files/file-tables'
import { useVersionControlTask } from './use-version-control-task'
import {
  loadRecentLocalRepos,
  recordRecentLocalRepo,
  removeRecentLocalRepo,
  subscribeRecentLocalRepos,
  togglePinLocalRepo,
  type RecentVersionControlRepo
} from './recent-repos'
import { RecentReposEmptySection, RecentReposMenuButton } from './recent-repos-panel'
import { WorkingCopy } from './working-copy'
import { WorkspaceFooter } from './workspace-footer'
import '../svn/svn-workspace.css'
import './version-control-workspace.css'

type Props = {
  isActive: boolean
  initialPath: string
  remoteTabId?: string
  hostName?: string
  expectedSessionRevision?: string
  isConnected: boolean
  maskConnectionAddresses: boolean
  svnProfiles: SvnProfile[]
  onOpenSvn(profile: SvnProfile): void
  onCreateSvn(): void
  onBackToHome?(): void
}

export function VersionControlWorkspace({
  isActive,
  initialPath,
  remoteTabId,
  hostName,
  expectedSessionRevision,
  isConnected,
  maskConnectionAddresses,
  svnProfiles,
  onOpenSvn,
  onCreateSvn,
  onBackToHome
}: Props) {
  const api = window.fileterm
  const [path, setPath] = useState(initialPath)
  const pathRevision = useRef(0)
  const [repo, setRepo] = useState<VersionControlResult<'locate'>>()
  const { busy, showBusy, error, notice, run, setNotice, setError } = useVersionControlTask()
  const remote = remoteTabId !== undefined || expectedSessionRevision !== undefined
  const [recentRepos, setRecentRepos] = useState<RecentVersionControlRepo[]>(() =>
    remote ? [] : loadRecentLocalRepos()
  )
  useEffect(() => {
    if (remote) {
      setRecentRepos([])
      return
    }
    setRecentRepos(loadRecentLocalRepos())
    return subscribeRecentLocalRepos(() => setRecentRepos(loadRecentLocalRepos()))
  }, [remote])
  const host = remote ? (maskConnectionAddresses || !hostName ? 'SSH' : 'SSH · ' + hostName) : t.vcLocal
  const connected = isConnected && (!remote || (!!remoteTabId && !!expectedSessionRevision))
  const source = JSON.stringify([connected, remoteTabId, expectedSessionRevision])
  const sourceRef = useRef({ source, revision: 0 })
  if (sourceRef.current.source !== source) {
    sourceRef.current = { source, revision: sourceRef.current.revision + 1 }
  }
  const visibilityRef = useRef({ active: isActive, mounted: true })
  visibilityRef.current.active = isActive
  useEffect(() => {
    visibilityRef.current.mounted = true
    return () => {
      visibilityRef.current.mounted = false
    }
  }, [])
  const [pendingInitialPath, setPendingInitialPath] = useState<string>()
  const editing = repo && path !== repo.workingCopy
  const target = useCallback(
    (workingCopy: string): VersionControlTarget => {
      if (!remote) return { workingCopy }
      if (!connected || !remoteTabId || !expectedSessionRevision) throw new Error(t.vcDisconnected)
      return { workingCopy, tabId: remoteTabId, expectedSessionRevision }
    },
    [connected, remote, remoteTabId, expectedSessionRevision]
  )

  const open = useCallback(
    async (directory: string, options?: { silentIfNotRepo?: boolean }) => {
      if (!api || !directory || !connected) return
      const revision = sourceRef.current.revision
      const pathRequest = ++pathRevision.current
      setPath(directory)
      try {
        const found = await api.versionControl(target(directory), 'detect', { action: 'locate' })
        if (sourceRef.current.revision !== revision || pathRevision.current !== pathRequest) return
        setRepo(found)
        setPath(found.workingCopy)
        if (!remote) {
          recordRecentLocalRepo(found.workingCopy, found.kind)
        }
      } catch (cause) {
        if (sourceRef.current.revision !== revision || pathRevision.current !== pathRequest) return
        if (
          options?.silentIfNotRepo &&
          !remote &&
          /no git repository or svn working copy|not a git repository|is not a working copy/i.test(String(cause))
        ) {
          return
        }
        throw cause
      }
    },
    [api, connected, remote, target]
  )
  useEffect(() => {
    setPendingInitialPath(connected && initialPath ? initialPath : undefined)
  }, [initialPath, connected, remoteTabId, expectedSessionRevision])
  useEffect(() => {
    if (!pendingInitialPath || !connected || busy) return
    setPendingInitialPath(undefined)
    void run(() => open(pendingInitialPath, { silentIfNotRepo: !remote }))
  }, [pendingInitialPath, connected, busy, remote, open, run])
  const choose = () =>
    run(async () => {
      const revision = sourceRef.current.revision
      const pathRequest = pathRevision.current
      const isCurrent = () =>
        visibilityRef.current.mounted &&
        visibilityRef.current.active &&
        sourceRef.current.revision === revision &&
        pathRevision.current === pathRequest
      try {
        const folder = await api?.selectLocalDirectory(path || undefined)
        if (folder && isCurrent()) await open(folder)
      } catch (error) {
        if (isCurrent()) throw error
      }
    })
  return (
    <VersionControlFileIconScope>
      <section className="svn-workspace vc-workspace" aria-busy={busy} aria-label={t.versionControl}>
        <header className="vc-source">
          {onBackToHome ? (
            <>
              <Button
                size="sm"
                variant="ghost"
                className="vc-back-home-btn"
                icon={<AppIcon name="home" size={13} />}
                title={t.backToHome}
                onClick={onBackToHome}
              >
                {t.backToHome}
              </Button>
              <span className="vc-source-divider" aria-hidden="true" />
            </>
          ) : null}
          <strong title={host}>
            <AppIcon name={remote ? 'server' : 'hard-drive'} size={15} />
            <span>{host}</span>
          </strong>
          <PanePathBar
            label={repo?.kind === 'git' ? 'Git' : repo ? 'SVN' : 'Git / SVN'}
            disabled={!connected}
            value={path}
            onChange={(value) => {
              pathRevision.current += 1
              setPath(value)
            }}
            onSubmit={(event) => {
              event.preventDefault()
              void run(() => open(path))
            }}
            action={
              <div className="pane-path-bar-actions vc-path-actions">
                {editing && (
                  <button
                    type="button"
                    className="vc-path-action"
                    onClick={() => {
                      pathRevision.current += 1
                      setPath(repo.workingCopy)
                      setError('')
                    }}
                  >
                    <AlignedLabel alignTo="button">{t.cancel}</AlignedLabel>
                  </button>
                )}
                {!remote && (
                  <RecentReposMenuButton
                    items={recentRepos}
                    activePath={repo?.workingCopy}
                    disabled={!connected}
                    onSelect={(dir) => void run(() => open(dir))}
                    onTogglePin={(dir) => void togglePinLocalRepo(dir)}
                    onRemove={(dir) => void removeRecentLocalRepo(dir)}
                  />
                )}
                {!remote && (
                  <button type="button" className="vc-path-action" onClick={() => void choose()}>
                    <AppIcon name="folder" size={12} />
                    <AlignedLabel alignTo="button">{t.chooseDirectory}</AlignedLabel>
                  </button>
                )}
                <button
                  type="submit"
                  className="vc-path-action vc-path-action--open"
                  data-accent={editing ? 'true' : undefined}
                  disabled={!path || !connected}
                >
                  <AlignedLabel alignTo="button">{t.open}</AlignedLabel>
                </button>
              </div>
            }
          />
          {!remote && repo?.kind !== 'git' && (
            <div className="file-tab-actions">
              {svnProfiles.length > 0 && (
                <DropdownSelect
                  forceCustomMenu
                  className="vc-svn-list"
                  menuWidth="auto"
                  ariaLabel={t.svnRepositoryConnection}
                  placeholder={t.svnRepositoryConnection}
                  value=""
                  options={svnProfiles.map(({ id, name, group }) => ({
                    value: id,
                    label: group ? group + ' / ' + name : name
                  }))}
                  onChange={(id) => {
                    const profile = svnProfiles.find((item) => item.id === id)
                    if (profile) onOpenSvn(profile)
                  }}
                />
              )}
              <Button size="sm" variant="ghost" icon={<AppIcon name="plus" size={13} />} onClick={onCreateSvn}>
                {t.vcCreateSvn}
              </Button>
            </div>
          )}
          {showBusy ? <div className="vc-progress" aria-hidden="true" /> : null}
        </header>
        {!connected ? (
          <div className="svn-empty" role="alert">
            <AppIcon name="server" size={24} />
            {t.vcDisconnected}
          </div>
        ) : repo && api ? (
          <WorkingCopy
            key={repo.kind + repo.workingCopy}
            api={api}
            target={target(repo.workingCopy)}
            kind={repo.kind}
            host={host}
            workingCopy={repo.workingCopy}
            visible
            isActive={isActive}
            busy={busy}
            locked={!!editing}
            run={run}
            setNotice={setNotice}
            onError={setError}
          />
        ) : (
          <div className="svn-empty">
            <div className="vc-empty-icon">
              <AppIcon name="svn" size={24} />
            </div>
            <strong>{t.vcOpen}</strong>
            <span>{remote ? t.vcRemoteHint : t.vcOpenHint}</span>
            {!remote && (
              <Button size="panel" variant="primary" onClick={() => void choose()}>
                {t.chooseDirectory}
              </Button>
            )}
            {!remote && (
              <RecentReposEmptySection
                items={recentRepos}
                onSelect={(dir) => void run(() => open(dir))}
                onTogglePin={(dir) => void togglePinLocalRepo(dir)}
                onRemove={(dir) => void removeRecentLocalRepo(dir)}
              />
            )}
          </div>
        )}
        <WorkspaceFooter
          error={error}
          busy={showBusy}
          status={
            showBusy ? t.vcBusy : editing ? t.vcSwitchHint : notice || (repo ? host + ' · ' + repo.workingCopy : host)
          }
          onDismissError={() => setError('')}
        />
      </section>
    </VersionControlFileIconScope>
  )
}
