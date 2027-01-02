import { useCallback, useEffect, useRef, useState, type ReactNode } from 'react'
import type { FileTermDesktopApi, SvnEntry, SvnLog, SvnProfile, SvnResult, TabStatus } from '@fileterm/core'
import { displaySvnAddress } from '../../app/connection-profile-summary'
import { VersionControlFileIconScope } from '../../app/file-icon-theme'
import { formatTransferBytes, formatTransferDateTime } from '../../app/app-utils'
import { Button, Dialog, Input } from '../../components/common'
import { SegmentedControl } from '../../components/common/segmented-control/segmented-control'
import { joinLocalPath } from '../../hooks/file-operations-utils'
import { formatMessage, localizeConnectionErrorText, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { FileIcon } from '../files/file-icon'
import { useVersionControlTask } from '../version-control/use-version-control-task'
import { SvnScroll, WorkingCopy } from '../version-control/working-copy'
import { WorkspaceFooter } from '../version-control/workspace-footer'
import { SvnCliInstaller } from './svn-cli-installer'
import './svn-workspace.css'

type Props = {
  tabId: string
  profile: SvnProfile
  status: TabStatus
  summary: string
  isActive: boolean
  maskConnectionAddresses: boolean
  onReconnect(): void
}

export function SvnWorkspace(props: Props) {
  const { status, summary, onReconnect } = props
  if (status !== 'connected' || !window.fileterm) {
    return (
      <section className="svn-workspace svn-empty">
        <AppIcon name="svn" size={28} />
        <strong>{props.profile.name}</strong>
        {status === 'connecting' ? (
          t.hostStatusConnecting
        ) : (
          <>
            {/^(?:command error:\s*)?svn(?:\.exe)? not found\./i.test(summary) ? (
              <SvnCliInstaller missing />
            ) : (
              <div role="alert">{localizeConnectionErrorText(summary)}</div>
            )}
            <Button size="panel" onClick={onReconnect}>
              {t.reconnect}
            </Button>
          </>
        )}
      </section>
    )
  }
  return <ConnectedWorkspace key={props.tabId} {...props} api={window.fileterm} />
}

function ConnectedWorkspace({
  tabId,
  profile,
  summary,
  maskConnectionAddresses,
  isActive,
  api
}: Props & { api: FileTermDesktopApi }) {
  const [view, setView] = useState<'repository' | 'copy'>('repository')
  const [directory, setDirectory] = useState('')
  const [revision, setRevision] = useState<number>()
  const [entries, setEntries] = useState<SvnEntry[]>([])
  const [file, setFile] = useState('')
  const [logs, setLogs] = useState<SvnLog[]>([])
  const [preview, setPreview] = useState<SvnResult<'cat'>>()
  const pending = useRef<{ path: string; open: boolean } | null>(null)
  const [workingCopy, setWorkingCopy] = useState(profile.localPath ?? '')
  const [transfer, setTransfer] = useState<'checkout' | 'export'>()
  const [destination, setDestination] = useState('')
  const pickerScope = useRef({ isActive, view, transfer, revision: 0, mounted: true })
  if (
    pickerScope.current.isActive !== isActive ||
    pickerScope.current.view !== view ||
    pickerScope.current.transfer !== transfer
  ) {
    pickerScope.current = { isActive, view, transfer, revision: pickerScope.current.revision + 1, mounted: true }
  }
  useEffect(() => {
    pickerScope.current.mounted = true
    return () => {
      pickerScope.current.mounted = false
    }
  }, [])
  const pickerIsCurrent = (revision: number) =>
    pickerScope.current.mounted && pickerScope.current.isActive && pickerScope.current.revision === revision
  const { busy, showBusy, error, setError, notice, setNotice, run } = useVersionControlTask()
  const repository = view === 'repository'
  const target = file || directory
  const address = maskConnectionAddresses ? profile.name : displaySvnAddress(summary || profile.remotePath)
  const browse = useCallback(
    async (path: string, rev?: number) => {
      const result = await api.svn(tabId, { action: 'list', path, revision: rev })
      setDirectory(path)
      setRevision(rev)
      setFile('')
      setPreview(undefined)
      setEntries(
        result.entries.sort(
          (a, b) => Number(b.kind === 'dir') - Number(a.kind === 'dir') || a.name.localeCompare(b.name)
        )
      )
      setLogs([])
      setLogs((await api.svn(tabId, { action: 'log', path, revision: rev })).logs)
    },
    [api, tabId]
  )
  useEffect(() => {
    void run(() => browse(''))
    return () => {
      pending.current = null
    }
  }, [browse, run])
  useEffect(() => {
    if (!isActive) pending.current = null
  }, [isActive])

  const openCopy = async (path: string, rev?: number) => {
    await api.svn(tabId, { action: 'open', path, revision: rev })
    setNotice(t.svnExternalOpened)
  }
  const openFile = async (path: string, rev?: number) => {
    setFile(path)
    setPreview(undefined)
    setLogs([])
    const selection = { path, open: false }
    pending.current = selection
    try {
      const result = await api.svn(tabId, { action: 'cat', path, revision: rev })
      setPreview(result)
      try {
        setLogs((await api.svn(tabId, { action: 'log', path, revision: rev })).logs)
      } finally {
        if (result.external && selection.open && pending.current === selection) await openCopy(path, rev)
      }
    } finally {
      pending.current = null
    }
  }
  const openRevision = (rev?: number) =>
    run(async () => {
      if (file) {
        const path = file
        await browse(directory, rev)
        await openFile(path, rev)
      } else await browse(directory, rev)
    })
  const chooseDestination = async (mode: 'export' | 'checkout') => {
    const scopeRevision = pickerScope.current.revision
    try {
      const folder = await api.selectLocalDirectory(workingCopy || undefined)
      if (!folder || !pickerIsCurrent(scopeRevision)) return
      const name = (mode === 'checkout' ? directory : target).split('/').at(-1) || 'svn'
      setDestination(mode === 'checkout' ? folder : joinLocalPath(folder, name))
    } catch (error) {
      if (pickerIsCurrent(scopeRevision)) throw error
    }
  }
  const beginTransfer = (mode: 'export' | 'checkout') => {
    if (busy) return
    setError('')
    setDestination(mode === 'checkout' ? workingCopy : '')
    setTransfer(mode)
  }
  const completeTransfer = () =>
    run(async () => {
      if (!transfer) return
      const { output } = await api.svn(tabId, {
        action: transfer,
        path: transfer === 'checkout' ? directory : target,
        revision,
        destination
      })
      if (transfer === 'checkout') {
        setWorkingCopy(destination)
        setView('copy')
      }
      setTransfer(undefined)
      setNotice(output.trim() || destination)
    })
  const transferLabel = transfer === 'checkout' ? t.svnCheckoutTitle : t.svnExport
  const crumb = directory.split('/').filter(Boolean)
  const action = (label: string, icon: ReactNode, onClick: () => void, primary = false) => (
    <Button size="panel" variant={primary ? 'primary' : 'secondary'} icon={icon} onClick={onClick}>
      {label}
    </Button>
  )
  const pathName = target.split('/').at(-1) || profile.name
  return (
    <VersionControlFileIconScope>
      <section className="svn-workspace" aria-busy={busy} aria-label={profile.name}>
        <header className="svn-header">
          <SegmentedControl<'repository' | 'copy'>
            variant="neutral"
            ariaLabel="SVN"
            value={view}
            options={[
              { value: 'repository', label: t.svnRepository, icon: <AppIcon name="svn" size={16} /> },
              {
                value: 'copy',
                label: t.svnWorkingCopyPath,
                icon: <AppIcon name="hard-drive" size={16} />
              }
            ]}
            onChange={(next) => {
              if (busy) return
              setView(next)
              setError('')
              setNotice('')
              if (next === 'repository' && revision === undefined) void run(() => browse(directory))
            }}
          />
          <span className="svn-location" title={maskConnectionAddresses ? undefined : address}>
            {address}
          </span>
          {repository && (
            <>
              {action(t.svnExport, <AppIcon name="download" />, () => beginTransfer('export'))}
              {action(t.svnCheckout, <AppIcon name="folder" />, () => beginTransfer('checkout'), true)}
            </>
          )}
          {!repository &&
            action(
              t.svnChooseCopy,
              <AppIcon name="folder" />,
              () =>
                void run(async () => {
                  const scopeRevision = pickerScope.current.revision
                  try {
                    const path = await api.selectLocalDirectory(workingCopy || undefined)
                    if (path && pickerIsCurrent(scopeRevision)) setWorkingCopy(path)
                  } catch (error) {
                    if (pickerIsCurrent(scopeRevision)) throw error
                  }
                })
            )}
          {showBusy ? <div className="vc-progress" aria-hidden="true" /> : null}
        </header>
        {repository ? (
          <div className="svn-split">
            <main className="svn-pane">
              <div className="svn-toolbar">
                <Button
                  size="sm"
                  variant="ghost"
                  aria-label={t.svnParent}
                  title={t.svnParent}
                  disabled={!directory}
                  onClick={() => void run(() => browse(crumb.slice(0, -1).join('/'), revision))}
                >
                  <AppIcon name="arrow-up" />
                </Button>
                <nav className="svn-breadcrumb" aria-label={t.path}>
                  {['', ...crumb].map((name, index) => {
                    const path = crumb.slice(0, index).join('/')
                    return (
                      <span key={path}>
                        {index > 0 && <AppIcon name="chevron-right" size={12} />}
                        <Button
                          variant="ghost"
                          size="sm"
                          title={name || profile.name}
                          onClick={() => void run(() => browse(path, revision))}
                        >
                          {name || profile.name}
                        </Button>
                      </span>
                    )
                  })}
                </nav>
                {revision !== undefined && (
                  <Button size="sm" onClick={() => void openRevision()}>
                    {t.svnLatest}
                  </Button>
                )}
                <span className="svn-revision">{revision === undefined ? 'HEAD' : 'r' + revision}</span>
                <Button
                  size="sm"
                  variant="ghost"
                  aria-label={t.refresh}
                  title={t.refresh}
                  onClick={() => void openRevision(revision)}
                >
                  <AppIcon name="refresh" />
                </Button>
              </div>
              <div className="svn-entry svn-columns">
                <span>{t.name}</span>
                <span>{t.svnRevision}</span>
                <span>{t.svnAuthor}</span>
                <span>{t.size}</span>
                <span>{t.svnDate}</span>
              </div>
              <SvnScroll key={directory} label={t.svnRepository}>
                {entries.map((entry) => {
                  const path = directory ? directory + '/' + entry.name : entry.name
                  const folder = entry.kind === 'dir'
                  return (
                    <button
                      type="button"
                      key={entry.name}
                      className="svn-entry svn-row"
                      title={entry.name}
                      aria-pressed={path === file}
                      onClick={(event) => {
                        if (event.detail <= 1)
                          void run(() => (folder ? browse(path, revision) : openFile(path, revision)))
                      }}
                      onDoubleClick={() => {
                        if (folder) return
                        // A second click can arrive before the first click's log request completes.
                        if (pending.current?.path === path) pending.current.open = true
                        else if (file === path && preview?.external) void run(() => openCopy(path, revision))
                      }}
                    >
                      <span>
                        <FileIcon name={entry.name} folder={folder} size={15} />
                        <span>{entry.name}</span>
                      </span>
                      <span>r{entry.revision}</span>
                      <span>{entry.author || '—'}</span>
                      <span>{formatTransferBytes(entry.size) || '—'}</span>
                      <span>{formatTransferDateTime(Date.parse(entry.date))?.slice(0, 16) || '—'}</span>
                    </button>
                  )
                })}
                {!entries.length && !busy && !error && <div className="svn-empty">{t.svnEmpty}</div>}
              </SvnScroll>
            </main>
            <aside className="svn-pane">
              <div className="svn-toolbar">
                <AppIcon name={preview === undefined ? 'history' : 'eye'} size={16} />
                <strong>{preview === undefined ? t.svnHistory : t.svnPreview}</strong>
                <span className="svn-location" title={pathName}>
                  {pathName}
                </span>
                {file && (
                  <Button
                    size="sm"
                    onClick={() =>
                      preview !== undefined
                        ? setPreview(undefined)
                        : void run(async () =>
                            setPreview(await api.svn(tabId, { action: 'cat', path: file, revision }))
                          )
                    }
                  >
                    {preview === undefined ? t.svnPreview : t.svnHistory}
                  </Button>
                )}
              </div>
              <SvnScroll
                key={target + (preview === undefined ? '/log' : '/cat')}
                label={preview === undefined ? t.svnHistory : t.svnPreview}
              >
                {preview?.external ? (
                  <div className="svn-empty">{t.svnExternalPreview}</div>
                ) : preview !== undefined ? (
                  <pre>{preview.output}</pre>
                ) : (
                  <>
                    {logs.map((entry) => (
                      <button
                        type="button"
                        className="svn-log"
                        key={entry.revision}
                        title={formatMessage(t.svnViewRevision, { revision: entry.revision })}
                        onClick={() => void openRevision(entry.revision)}
                      >
                        <span>
                          <b className="svn-revision">r{entry.revision}</b>
                          <span>{entry.author || '—'}</span>
                          <time>{formatTransferDateTime(Date.parse(entry.date))?.slice(0, 16)}</time>
                        </span>
                        <span>{entry.message || t.svnNoMessage}</span>
                      </button>
                    ))}
                    {logs.length > 0 && logs.length % 100 === 0 && logs.at(-1)!.revision > 1 && (
                      <Button
                        size="panel"
                        onClick={() =>
                          void run(async () => {
                            const older = await api.svn(tabId, {
                              action: 'log',
                              path: target,
                              revision: logs.at(-1)!.revision - 1
                            })
                            if (older.logs.length) setLogs([...logs, ...older.logs])
                            else setNotice(t.svnNoHistory)
                          })
                        }
                      >
                        {t.svnOlder}
                      </Button>
                    )}
                    {!logs.length && !busy && !error && <div className="svn-empty">{t.svnNoHistory}</div>}
                  </>
                )}
              </SvnScroll>
            </aside>
          </div>
        ) : !workingCopy ? (
          <div className="svn-empty">
            <AppIcon name="folder" size={32} />
            <strong>{t.svnNoCopy}</strong>
            <span>{t.svnNoCopyHint}</span>
            <Button size="panel" variant="primary" onClick={() => beginTransfer('checkout')}>
              {t.svnCheckoutTitle}
            </Button>
          </div>
        ) : null}
        {workingCopy && (
          <WorkingCopy
            key={workingCopy}
            visible={!repository}
            {...{ api, tabId, workingCopy, busy, isActive, run, setNotice }}
          />
        )}
        <WorkspaceFooter
          error={error}
          busy={showBusy}
          status={
            showBusy
              ? t.svnBusy
              : notice || (repository ? formatMessage(t.svnItemCount, { count: entries.length }) : workingCopy)
          }
          onDismissError={() => setError('')}
        />
        {isActive && transfer && (
          <Dialog
            isOpen
            title={transferLabel}
            onClose={() => {
              if (!busy) {
                setTransfer(undefined)
                setError('')
              }
            }}
            showCloseButton={!busy}
            footer={
              <>
                <Button
                  size="panel"
                  disabled={busy}
                  onClick={() => {
                    setTransfer(undefined)
                    setError('')
                  }}
                >
                  {t.cancel}
                </Button>
                <Button
                  size="panel"
                  variant="primary"
                  loading={busy}
                  disabled={!destination.trim()}
                  onClick={() => void completeTransfer()}
                >
                  {transferLabel}
                </Button>
              </>
            }
          >
            <div className="svn-destination">
              <strong>
                {(transfer === 'checkout' ? directory : target) || profile.name} ·{' '}
                {revision === undefined ? 'HEAD' : 'r' + revision}
              </strong>
              <span>{transfer === 'checkout' ? t.svnCheckoutHint : t.svnExportHint}</span>
              <div>
                <Input
                  aria-label={t.svnDestination}
                  placeholder={t.svnDestination}
                  value={destination}
                  disabled={busy}
                  onChange={(event) => setDestination(event.target.value)}
                />
                <Button disabled={busy} onClick={() => void run(() => chooseDestination(transfer))}>
                  {t.chooseDirectory}
                </Button>
              </div>
              {error && <span role="alert">{error}</span>}
            </div>
          </Dialog>
        )}
      </section>
    </VersionControlFileIconScope>
  )
}
