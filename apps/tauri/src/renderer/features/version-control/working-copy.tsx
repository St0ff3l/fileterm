import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { lazy, Suspense, useCallback, useEffect, useLayoutEffect, useRef, useState, type ReactNode } from 'react'
import type {
  FileTermDesktopApi,
  FileComparison,
  VersionControlTarget,
  VersionControlKind,
  VersionControlResult
} from '@fileterm/core'
import { ChangeTree } from './change-tree'
import { CommitGraph } from './commit-graph'
import { useWorkingCopyAutoRefresh, type AutoRefreshReason } from './use-working-copy-auto-refresh'
import {
  areVersionControlStatusesEqual,
  hasChangeOnReviewSide,
  reconcileSelectedPaths,
  shouldRefreshHistoryAfterStatusChange,
  type WorkingCopyGroup
} from './working-copy-sync'
import { FileIcon } from '../files/file-icon'
import { Button, Input, Textarea } from '../../components/common'
import { formatMessage, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { ConfirmActionDialog } from '../common/confirm-action-dialog'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import '../svn/svn-workspace.css'
import './version-control-workspace.css'

const ChangeDiff = lazy(async () => ({ default: (await import('./change-diff')).ChangeDiff }))
type Review = { title: string; staged: boolean; comparison?: FileComparison; output?: string }
export function SvnScroll({ label, children }: { label: string; children: ReactNode }) {
  const ref = useRef<HTMLDivElement>(null)
  return (
    <div className="svn-scroll">
      <div className="svn-scroll-body" ref={ref}>
        {children}
      </div>
      <VerticalScrollbar scrollRef={ref} ariaLabel={label} />
    </div>
  )
}

type Props = {
  api: FileTermDesktopApi
  workingCopy: string
  isActive: boolean
  visible: boolean
  busy: boolean
  locked?: boolean
  run(operation: () => Promise<void>): Promise<void>
  setNotice(value: string): void
  onError?(value: string): void
} & (
  | { tabId: string; target?: never; kind?: never; host?: never }
  | { tabId?: never; target: VersionControlTarget; kind: VersionControlKind; host: string }
)

type Confirmation = 'delete' | 'commit' | 'revert' | 'push'
type Group = WorkingCopyGroup

export function WorkingCopy({
  api,
  tabId,
  target,
  kind,
  host,
  workingCopy,
  isActive,
  visible,
  busy,
  locked = false,
  run,
  setNotice,
  onError
}: Props) {
  const [state, setState] = useState<VersionControlResult<'status'>>()
  const [paths, setPaths] = useState<string[]>([])
  const [group, setGroup] = useState<Group>('unstaged')
  const [filter, setFilter] = useState('')
  const [width, setWidth] = useState(304)
  const [treeMode, setTreeMode] = useState(false)
  const [split, setSplit] = useState(true)
  const [wrap, setWrap] = useState(true)
  const [stats, setStats] = useState<[number, number]>()
  const messageRef = useRef<HTMLTextAreaElement>(null)
  const recordStats = useCallback((added: number, removed: number) => setStats([added, removed]), [])
  const resize = (width: number) => setWidth(Math.max(255, Math.min(540, width)))
  const [message, setMessage] = useState('')
  useLayoutEffect(() => {
    const el = messageRef.current
    if (!el) return
    el.style.height = 'auto'
    el.style.height = `${Math.min(112, Math.max(26, el.scrollHeight))}px`
  }, [message])
  const [diff, setDiff] = useState<Review>()
  const [logState, setLogState] = useState<{ logs: VersionControlResult<'log'>['logs']; hasMore: boolean }>()
  const [loadingMore, setLoadingMore] = useState(false)
  const loadingMoreRef = useRef(false)
  const logReqIdRef = useRef(0)
  const statusVersionRef = useRef(0)
  const busyRef = useRef(busy)
  const stateRef = useRef(state)
  const diffRef = useRef(diff)
  const logStateRef = useRef(logState)
  const pathsRef = useRef(paths)
  const groupRef = useRef(group)
  const logs = logState?.logs
  useEffect(() => {
    busyRef.current = busy
    stateRef.current = state
    diffRef.current = diff
    logStateRef.current = logState
    pathsRef.current = paths
    groupRef.current = group
  }, [busy, state, diff, logState, paths, group])
  const clearLogs = useCallback(() => {
    logReqIdRef.current += 1
    loadingMoreRef.current = false
    setLoadingMore(false)
    setLogState(undefined)
  }, [])
  const [confirm, setConfirm] = useState<Confirmation>()
  const [confirmPaths, setConfirmPaths] = useState<string[]>()
  const [deletedPath, setDeletedPath] = useState('')
  const git = kind === 'git'
  const changes = state?.changes
  const checked = new Set(paths)
  const selected = changes?.filter((item) => checked.has(item.path)) ?? []
  const staged = changes?.filter((item) => item.staged) ?? []
  const commitPaths = git ? staged.map((item) => item.path) : paths
  const conflict = changes?.some((item) => item.conflicted)
  const canCommit = git
    ? !conflict && !!staged.length
    : selected.length > 0 &&
      selected.every((item) => !item.conflicted && ['modified', 'added', 'deleted', 'replaced'].includes(item.status))
  const canAdd =
    selected.length > 0 && (git ? group === 'unstaged' : selected.every((item) => item.status === 'unversioned'))
  const canDelete = selected.every(
    (item) => !item.conflicted && ['modified', 'missing'].includes(item.status) && item.path !== '.'
  )
  const canRevert =
    selected.length > 0 &&
    group === 'unstaged' &&
    selected.every((item) => !['unversioned', 'ignored'].includes(item.status) && !(git && item.conflicted))
  const compare = useCallback(
    async (path: string, staged: boolean) => {
      clearLogs()
      try {
        const comparison = target
          ? await api.versionControl(target, kind, { action: 'compare', path, staged })
          : await api.svn(tabId, { action: 'compare', workingCopy, path })
        if (
          path !== diff?.title ||
          comparison.original !== diff.comparison?.original ||
          comparison.modified !== diff.comparison?.modified
        )
          setStats(undefined)
        setDiff({ title: path, staged, comparison })
      } catch (reason) {
        setDiff(undefined)
        throw reason
      }
    },
    [api, kind, target, tabId, workingCopy, diff, clearLogs]
  )
  const refresh = useCallback(
    async (preview = false) => {
      statusVersionRef.current += 1
      const result = target
        ? await api.versionControl(target, kind, { action: 'status' })
        : await api.svn(tabId, { action: 'status', workingCopy })
      statusVersionRef.current += 1
      setState(result)
      setPaths([])
      setGroup('unstaged')
      clearLogs()
      const first = result.changes.find(
        (item) => item.path !== '.' && item.status !== 'unversioned' && !item.conflicted
      )
      if (preview && first) await compare(first.path, 'staged' in first && !!first.staged)
      else if (!preview) setDiff(undefined)
    },
    [api, tabId, workingCopy, target, kind, compare, clearLogs]
  )
  const remoteTarget = Boolean(target?.tabId)
  const syncStatus = useCallback(
    async (reason: AutoRefreshReason): Promise<boolean> => {
      if (busyRef.current || locked) return false
      const version = statusVersionRef.current
      const result = target
        ? await api.versionControl(target, kind, { action: 'status' })
        : await api.svn(tabId, { action: 'status', workingCopy })
      if (version !== statusVersionRef.current || busyRef.current) return false
      const prevState = stateRef.current
      const statusChanged = !areVersionControlStatusesEqual(prevState, result)
      if (statusChanged) {
        setState(result)
        const nextSelection = reconcileSelectedPaths(pathsRef.current, groupRef.current, git, result.changes)
        if (
          nextSelection.group !== groupRef.current ||
          nextSelection.paths.length !== pathsRef.current.length ||
          nextSelection.paths.some((path, index) => path !== pathsRef.current[index])
        ) {
          setPaths(nextSelection.paths)
          setGroup(nextSelection.group)
        }
      }
      if (logStateRef.current) {
        if (
          target &&
          statusChanged &&
          shouldRefreshHistoryAfterStatusChange(prevState, result) &&
          !loadingMoreRef.current
        ) {
          const reqId = logReqIdRef.current
          const limit = Math.max(200, logStateRef.current.logs.length)
          try {
            const res = await api.versionControl(target, kind, { action: 'log', limit, skip: 0 })
            if (logReqIdRef.current === reqId && version === statusVersionRef.current && logStateRef.current) {
              setLogState({ logs: res.logs, hasMore: !!res.hasMore })
            }
          } catch {
            // Ignore transient background history refresh errors.
          }
        }
        return true
      }
      const activeDiff = diffRef.current
      if (activeDiff?.comparison) {
        if (!hasChangeOnReviewSide(result.changes, activeDiff.title, activeDiff.staged, git)) {
          setDiff(undefined)
          setStats(undefined)
        } else if (statusChanged || reason !== 'poll' || !remoteTarget) {
          try {
            const comparison = target
              ? await api.versionControl(target, kind, {
                  action: 'compare',
                  path: activeDiff.title,
                  staged: activeDiff.staged
                })
              : await api.svn(tabId, { action: 'compare', workingCopy, path: activeDiff.title })
            if (
              version === statusVersionRef.current &&
              !logStateRef.current &&
              diffRef.current?.title === activeDiff.title &&
              diffRef.current?.staged === activeDiff.staged &&
              (comparison.original !== activeDiff.comparison.original ||
                comparison.modified !== activeDiff.comparison.modified)
            ) {
              setStats(undefined)
              setDiff({ title: activeDiff.title, staged: activeDiff.staged, comparison })
            }
          } catch {
            // Ignore transient file-save read failures during background sync.
          }
        }
      }
      return true
    },
    [api, tabId, workingCopy, target, kind, git, locked, remoteTarget]
  )
  useWorkingCopyAutoRefresh({
    enabled: isActive && visible,
    ready: Boolean(state),
    busy,
    paused: locked || Boolean(confirm),
    remote: remoteTarget,
    git,
    onSync: syncStatus
  })
  const loaded = useRef(false)
  useEffect(() => {
    if (!visible) loaded.current = false
    if (!visible || busy || loaded.current) return
    loaded.current = true
    void run(() => refresh(true))
  }, [visible, busy, run, refresh])

  const showHistory = () =>
    run(async () => {
      if (!target) return
      const reqId = ++logReqIdRef.current
      loadingMoreRef.current = false
      setLoadingMore(false)
      const res = await api.versionControl(target, kind, { action: 'log', limit: 200, skip: 0 })
      if (logReqIdRef.current === reqId) {
        setLogState({ logs: res.logs, hasMore: !!res.hasMore })
      }
    })
  const loadMoreHistory = useCallback(async () => {
    if (!target || !logState?.hasMore || loadingMoreRef.current) return
    const reqId = logReqIdRef.current
    const skip = logState.logs.length
    loadingMoreRef.current = true
    setLoadingMore(true)
    try {
      const res = await api.versionControl(target, kind, { action: 'log', limit: 200, skip })
      if (logReqIdRef.current !== reqId) return
      setLogState((prev) => {
        if (!prev) return prev
        const seen = new Set(prev.logs.map((entry) => entry.hash || entry.revision))
        const appended = res.logs.filter((entry) => {
          const key = entry.hash || entry.revision
          if (seen.has(key)) return false
          seen.add(key)
          return true
        })
        return {
          logs: appended.length ? [...prev.logs, ...appended] : prev.logs,
          hasMore: !!res.hasMore && appended.length > 0
        }
      })
    } catch (reason) {
      if (logReqIdRef.current === reqId) onError?.(String(reason))
    } finally {
      if (logReqIdRef.current === reqId) {
        loadingMoreRef.current = false
        setLoadingMore(false)
      }
    }
  }, [api, kind, target, logState, onError])
  const showDiff = (targets: string[], staged: boolean) =>
    run(async () => {
      setDiff(undefined)
      clearLogs()
      const { output } = target
        ? await api.versionControl(target, kind, { action: 'diff', paths: targets, staged })
        : await api.svn(tabId, { action: 'diff', workingCopy, paths: targets })
      setDiff({ title: targets.length === 1 ? targets[0] : t.vcChanges, output, staged })
    })
  const change = (action: Confirmation | 'add' | 'update' | 'unstage', overridePaths?: string[]) =>
    run(async () => {
      statusVersionRef.current += 1
      setConfirm(undefined)
      setConfirmPaths(undefined)
      const activePaths = overridePaths ?? paths
      const selectedPaths = action === 'delete' && !activePaths.length ? [deletedPath] : activePaths
      const result = target
        ? await api.versionControl(
            target,
            kind,
            action === 'commit'
              ? { action, paths: commitPaths, message }
              : action === 'push'
                ? { action, branch: state?.branch ?? '', upstream: state?.upstream ?? '' }
                : action === 'update'
                  ? { action }
                  : { action, paths: selectedPaths }
          )
        : action === 'commit'
          ? await api.svn(tabId, { action, workingCopy, paths, message })
          : action === 'update'
            ? await api.svn(tabId, { action, workingCopy })
            : action === 'push' || action === 'unstage'
              ? undefined
              : await api.svn(tabId, { action, workingCopy, paths: selectedPaths })
      if (!result) return
      if (action === 'commit') setMessage('')
      setDeletedPath('')
      const outcome = result.output.trim() || t.svnDone
      setNotice(outcome)
      try {
        await refresh()
      } catch (cause) {
        throw new Error(formatMessage(t.svnRefreshFailed, { outcome, reason: String(cause) }))
      }
    })

  const choose = (nextGroup: Group, paths: string[]) => {
    setPaths(paths)
    setGroup(paths.length ? nextGroup : 'unstaged')
  }
  const matched = changes?.filter((item) => item.path.toLowerCase().includes(filter.toLowerCase())) ?? []
  const renderGroup = (inIndex: boolean) => {
    const name = inIndex ? 'staged' : 'unstaged'
    return (
      <ChangeTree
        git={git}
        staged={inIndex}
        viewMode={treeMode ? 'tree' : 'list'}
        items={git ? matched.filter((item) => item[name]) : matched}
        disabled={locked}
        reviewing={diff?.staged === inIndex ? diff.title : undefined}
        paths={group === name ? paths : []}
        onSelect={(paths) => choose(name, paths)}
        onReview={(path) => void run(() => compare(path, inIndex))}
        onQuickStage={(path) => void change('add', [path])}
        onQuickUnstage={(path) => void change('unstage', [path])}
        onQuickStageAll={(all) => void change('add', all)}
        onQuickUnstageAll={(all) => void change('unstage', all)}
        onQuickRevert={(path) => {
          if (busy || locked) return
          setConfirmPaths([path])
          setConfirm('revert')
        }}
      />
    )
  }
  const commitLabel = git ? t.vcCommitStaged : t.svnCommit
  const confirmLabel =
    confirm === 'delete'
      ? t.svnDelete
      : confirm === 'revert'
        ? t.svnRevert
        : confirm === 'push'
          ? t.vcPush
          : commitLabel
  const upstream = state?.upstream
  return (
    <div
      className="svn-split svn-copy vc-copy"
      hidden={!visible}
      style={{ '--vc-width': width + 'px' } as React.CSSProperties}
    >
      <main className="svn-pane vc-nav">
        <div className="vc-bar">
          {git ? <AppIcon name="svn" size={14} /> : <FileIcon name={workingCopy} folder expanded size={14} />}
          <strong title={git ? state?.branch : workingCopy}>
            {git
              ? state?.branch
              : target
                ? workingCopy.split(/[\\/]/).filter(Boolean).at(-1) || workingCopy
                : workingCopy}
          </strong>
          <Button
            className="vc-bar-icon-btn"
            size="sm"
            variant="ghost"
            aria-pressed={treeMode}
            title={treeMode ? t.vcListView : t.vcTreeView}
            aria-label={t.vcTreeView}
            onClick={() => setTreeMode((prev) => !prev)}
          >
            <AppIcon name="list-tree" size={13} />
          </Button>
          <Button
            className="vc-bar-icon-btn"
            size="sm"
            variant="ghost"
            title={t.refresh}
            aria-label={t.refresh}
            disabled={locked}
            onClick={() => void run(() => refresh(true))}
          >
            <AppIcon name="refresh" size={13} />
          </Button>
          <Button
            className="vc-bar-icon-btn"
            size="sm"
            variant="ghost"
            aria-label={git ? t.vcPull : t.svnUpdate}
            disabled={locked || !changes || (git && !upstream)}
            title={git ? t.vcPull + ' · ' + t.vcPullHint : t.svnUpdate}
            onClick={() => void change('update')}
          >
            <AppIcon name="download" size={13} />
          </Button>
          {git && (
            <Button
              className="vc-bar-icon-btn"
              size="sm"
              variant="ghost"
              title={t.vcPush}
              aria-label={t.vcPush}
              disabled={locked || !upstream}
              onClick={() => {
                if (busy || locked) return
                setConfirm('push')
              }}
            >
              <AppIcon name="upload" size={13} />
            </Button>
          )}
        </div>
        <div className="vc-commit-composer">
          <Textarea
            ref={messageRef}
            aria-label={t.svnCommitMessage}
            placeholder={`${t.svnCommitMessage} (${t.vcCommitShortcutHint})`}
            rows={1}
            disabled={locked}
            value={message}
            onChange={(event) => setMessage(event.target.value)}
            onKeyDown={(event) => {
              if (
                (event.metaKey || event.ctrlKey) &&
                event.key === 'Enter' &&
                !busy &&
                !locked &&
                canCommit &&
                message.trim()
              ) {
                event.preventDefault()
                setConfirmPaths(undefined)
                setConfirm('commit')
              }
            }}
          />
          <Button
            className="vc-commit-submit"
            size="sm"
            variant="primary"
            disabled={locked || !canCommit || !message.trim()}
            icon={<AppIcon name={git ? 'check' : 'upload'} size={13} />}
            onClick={() => {
              if (busy || locked) return
              setConfirmPaths(undefined)
              setConfirm('commit')
            }}
          >
            {commitLabel}
          </Button>
        </div>
        <div className="vc-search">
          <Input
            sizeVariant="sm"
            prefix={<AppIcon name="search" size={13} />}
            aria-label={t.filterFiles}
            placeholder={t.filterFiles}
            value={filter}
            onChange={(event) => {
              setFilter(event.target.value)
              choose('unstaged', [])
            }}
            onKeyDown={(event) => {
              if (event.key === 'Escape') setFilter('')
            }}
          />
        </div>
        {conflict && (
          <InlineNotice tone="error" className="svn-conflict" role="alert">
            {t.vcConflictHint}
          </InlineNotice>
        )}
        <SvnScroll label={t.vcChanges}>
          {git && renderGroup(true)}
          {renderGroup(false)}
          {changes && !matched.length && (
            <div className="svn-empty">
              <AppIcon name={changes.length ? 'search' : 'check'} size={24} />
              {changes.length ? t.vcNoMatches : t.vcClean}
            </div>
          )}
        </SvnScroll>
        <div className="vc-selection-bar">
          <div className="vc-actions">
            <span>{formatMessage(t.svnSelected, { count: paths.length })}</span>
            {git && group === 'staged' ? (
              <Button
                size="sm"
                variant="ghost"
                disabled={locked || !paths.length}
                onClick={() => void change('unstage')}
              >
                {t.vcUnstage}
              </Button>
            ) : (
              <Button size="sm" variant="ghost" disabled={locked || !canAdd} onClick={() => void change('add')}>
                {git ? t.vcStage : t.svnAdd}
              </Button>
            )}
            {!git && (
              <Button
                size="sm"
                variant="ghost"
                disabled={locked || !changes || !canDelete}
                onClick={() => {
                  if (busy || locked) return
                  setConfirmPaths(undefined)
                  setConfirm('delete')
                }}
              >
                {t.svnDelete}
              </Button>
            )}
            <Button
              size="sm"
              variant="ghost"
              disabled={locked || !canRevert}
              onClick={() => {
                if (busy || locked) return
                setConfirmPaths(undefined)
                setConfirm('revert')
              }}
            >
              {t.svnRevert}
            </Button>
          </div>
        </div>
      </main>
      <div
        className="vc-grip"
        role="separator"
        aria-label={t.resizeSidebar}
        aria-orientation="vertical"
        tabIndex={0}
        aria-valuenow={width}
        aria-valuemin={255}
        aria-valuemax={540}
        onPointerDown={(event) => {
          if (event.button === 0) {
            event.preventDefault()
            event.currentTarget.setPointerCapture(event.pointerId)
          }
        }}
        onPointerMove={(event) => {
          if (event.currentTarget.hasPointerCapture(event.pointerId))
            resize(event.clientX - event.currentTarget.parentElement!.getBoundingClientRect().left)
        }}
        onKeyDown={(event) => {
          if (event.key === 'ArrowLeft' || event.key === 'ArrowRight') {
            event.preventDefault()
            resize(width + (event.key === 'ArrowRight' ? 12 : -12))
          }
        }}
        onDoubleClick={() => setWidth(304)}
      />
      <aside className="svn-pane vc-inspector">
        <div className="vc-bar">
          <button type="button" className="vc-tab" aria-pressed={!logs} onClick={clearLogs}>
            {t.svnDifference}
          </button>
          {target && (
            <button
              type="button"
              className="vc-tab"
              aria-pressed={!!logs}
              disabled={locked}
              onClick={() => void showHistory()}
            >
              {t.svnHistory}
            </button>
          )}
          <span className="vc-spacer" />
          {!logs && (
            <>
              <Button
                className="vc-bar-text-btn"
                size="sm"
                variant="ghost"
                icon={<AppIcon name="code" size={12} />}
                aria-pressed={!!diff?.output}
                disabled={
                  locked ||
                  !changes?.length ||
                  (group !== 'staged' && selected.some((item) => item.status === 'unversioned'))
                }
                onClick={() =>
                  void showDiff(
                    paths,
                    group === 'staged' || (!!staged.length && !paths.length && !changes?.some((c) => c.unstaged))
                  )
                }
              >
                {t.vcPatch}
              </Button>
              <span className="vc-bar-divider" aria-hidden="true" />
              <Button
                className="vc-bar-icon-btn"
                size="sm"
                variant="ghost"
                aria-pressed={split}
                title={t.vcSplit}
                aria-label={t.vcSplit}
                disabled={!diff?.comparison}
                onClick={() => setSplit(!split)}
              >
                <AppIcon name="compare-split" size={13} />
              </Button>
              <Button
                className="vc-bar-icon-btn"
                size="sm"
                variant="ghost"
                aria-pressed={wrap}
                title={t.fileEditorWordWrap}
                aria-label={t.fileEditorWordWrap}
                disabled={!diff?.comparison}
                onClick={() => setWrap(!wrap)}
              >
                <AppIcon name="word-wrap" size={13} />
              </Button>
            </>
          )}
        </div>
        {!logs && diff && (
          <div className="vc-review-path">
            <FileIcon name={diff.title} size={15} />
            <strong title={diff.title}>{diff.title}</strong>
            {git && <span>{diff.staged ? t.vcStaged : t.vcUnstaged}</span>}
            <span className="vc-spacer" />
            {diff.comparison && stats && (
              <>
                <b className="vc-added">+{stats[0]}</b>
                <b className="vc-removed">−{stats[1]}</b>
              </>
            )}
          </div>
        )}
        {logState ? (
          <CommitGraph
            logs={logState.logs}
            git={git}
            uncommittedCount={changes?.length ?? 0}
            hasMore={logState.hasMore}
            loadingMore={loadingMore}
            onLoadMore={() => void loadMoreHistory()}
            onOpenChanges={clearLogs}
          />
        ) : diff?.comparison ? (
          <Suspense fallback={<div className="svn-empty">{t.vcBusy}</div>}>
            <ChangeDiff
              path={diff.title}
              {...diff.comparison}
              split={split}
              wrap={wrap}
              isActive={isActive && visible}
              onStats={recordStats}
            />
          </Suspense>
        ) : (
          <SvnScroll key={diff?.title} label={t.svnDifference}>
            {diff?.output ? (
              <Diff output={diff.output} />
            ) : (
              <div className="svn-empty">
                <AppIcon name="code" size={26} />
                {busy ? t.vcBusy : diff ? t.svnNoDiff : t.svnDiffHint}
              </div>
            )}
          </SvnScroll>
        )}
      </aside>
      {isActive && visible && confirm && (
        <ConfirmActionDialog
          title={confirmLabel}
          confirmLabel={confirmLabel}
          confirmVariant={confirm === 'commit' || confirm === 'push' ? 'primary' : 'danger'}
          isSubmitting={busy}
          confirmDisabled={confirm === 'delete' && !paths.length && !deletedPath.trim()}
          onClose={() => {
            setConfirm(undefined)
            setConfirmPaths(undefined)
          }}
          onConfirm={() => void change(confirm, confirmPaths)}
          description={
            <div className="svn-confirm">
              <strong>
                {host ?? t.vcLocal} · {workingCopy}
              </strong>
              {git && (
                <strong>
                  {state?.branch}
                  {confirm === 'push' && ' → ' + upstream}
                </strong>
              )}
              {confirm === 'commit'
                ? git
                  ? t.vcStagedHint
                  : t.svnCommitHint
                : confirm === 'revert'
                  ? git
                    ? t.vcRestoreHint
                    : t.svnRevertHint
                  : confirm === 'push'
                    ? t.vcPushHint
                    : t.svnDeleteHint}
              {confirm === 'delete' && !paths.length ? (
                <Input
                  aria-label={t.svnDeletePath}
                  placeholder={t.svnDeletePath}
                  value={deletedPath}
                  onChange={(event) => setDeletedPath(event.target.value)}
                />
              ) : (
                confirm !== 'push' && (
                  <SvnScroll label={t.vcChanges}>
                    {(confirmPaths ?? (confirm === 'commit' ? commitPaths : paths)).map((path) => (
                      <div key={path}>{path}</div>
                    ))}
                  </SvnScroll>
                )
              )}
              {confirm === 'commit' && <strong>{message}</strong>}
            </div>
          }
        />
      )}
    </div>
  )
}

function Diff({ output }: { output: string }) {
  return (
    <pre>
      {output.length > 256 * 1024
        ? output
        : Array.from(output.matchAll(/[^\n]*\n|[^\n]+$/g), ([line], index) => {
            const kind = line.startsWith('@@')
              ? 'hunk'
              : line.startsWith('+') && !line.startsWith('+++ ')
                ? 'added'
                : line.startsWith('-') && !line.startsWith('--- ')
                  ? 'removed'
                  : undefined
            return (
              <span key={index} data-diff={kind}>
                {line}
              </span>
            )
          })}
    </pre>
  )
}
