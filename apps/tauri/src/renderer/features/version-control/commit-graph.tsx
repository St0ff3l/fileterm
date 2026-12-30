import { useEffect, useMemo, useRef, useState } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import type { VersionControlLog } from '@fileterm/core'
import { formatTransferDateTime } from '../../app/app-utils'
import { Button, Checkbox, Input } from '../../components/common'
import { formatMessage, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { DropdownSelect } from '../common/dropdown-select'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { computeCommitGraph, filterCommitLogs, type GraphRefBadge, type GraphSegment } from './commit-graph-layout'
import './commit-graph.css'

const ROW_HEIGHT = 26
const ROW_CY = ROW_HEIGHT / 2
const LANE_STEP = 14
const LANE_PAD = 10
const LOAD_MORE_ROW_HEIGHT = 34
const LOAD_MORE_THRESHOLD_PX = 260

const laneColor = (color: number) => `var(--vc-lane-${color})`
const laneX = (col: number) => LANE_PAD + col * LANE_STEP + LANE_STEP / 2

function segmentPath(seg: GraphSegment): string {
  const x1 = laneX(seg.fromCol)
  const x2 = laneX(seg.toCol)
  if (seg.kind === 'pass' || seg.kind === 'uncommitted-pass') {
    return `M ${x1} 0 L ${x1} ${ROW_HEIGHT}`
  }
  if (seg.kind === 'in' || seg.kind === 'uncommitted-in') {
    if (seg.fromCol === seg.toCol) return `M ${x1} 0 L ${x1} ${ROW_CY}`
    return `M ${x1} 0 C ${x1} ${ROW_CY}, ${x2} 0, ${x2} ${ROW_CY}`
  }
  if (seg.fromCol === seg.toCol) return `M ${x1} ${ROW_CY} L ${x1} ${ROW_HEIGHT}`
  return `M ${x1} ${ROW_CY} C ${x1} ${ROW_HEIGHT}, ${x2} ${ROW_CY}, ${x2} ${ROW_HEIGHT}`
}

function RefBadge({ badge, lane }: { badge: GraphRefBadge; lane: number }) {
  const isLocal = badge.kind === 'head' || badge.kind === 'branch'
  return (
    <span
      className={`vc-ref-badge vc-ref-badge--${badge.kind}`}
      data-lane={lane}
      title={badge.remotes?.length ? `${badge.label} (${badge.remotes.join(', ')})` : badge.label}
    >
      <span className="vc-ref-main">
        <AppIcon name={isLocal ? 'svn' : badge.kind === 'remote' ? 'cloud' : 'tag'} size={11} />
        <span>{badge.label}</span>
      </span>
      {badge.remotes?.length ? <span className="vc-ref-remote">{badge.remotes.join(', ')}</span> : null}
    </span>
  )
}

type Props = {
  logs: VersionControlLog[]
  git: boolean
  uncommittedCount: number
  hasMore?: boolean
  loadingMore?: boolean
  onLoadMore?(): void
  onOpenChanges(): void
}

export function CommitGraph({
  logs,
  git,
  uncommittedCount,
  hasMore = false,
  loadingMore = false,
  onLoadMore,
  onOpenChanges
}: Props) {
  const [branchScope, setBranchScope] = useState('all')
  const [showRemotes, setShowRemotes] = useState(true)
  const [query, setQuery] = useState('')
  const [expandedKeys, setExpandedKeys] = useState<Set<string>>(() => new Set())
  const [copiedHash, setCopiedHash] = useState<string>()
  const scrollRef = useRef<HTMLDivElement>(null)
  const copyTimerRef = useRef<number | undefined>(undefined)

  useEffect(
    () => () => {
      if (copyTimerRef.current !== undefined) window.clearTimeout(copyTimerRef.current)
    },
    []
  )

  const filtered = useMemo(
    () =>
      git
        ? filterCommitLogs(logs, { branchScope, showRemotes, query })
        : filterCommitLogs(logs, { branchScope: 'all', showRemotes: true, query }),
    [git, logs, branchScope, showRemotes, query]
  )
  const hasFilter = branchScope !== 'all' || query.trim().length > 0
  const model = useMemo(
    () => computeCommitGraph(filtered, { git, showRemotes, uncommittedCount, hasFilter }),
    [filtered, git, showRemotes, uncommittedCount, hasFilter]
  )
  const allBranches = useMemo(
    () =>
      git
        ? computeCommitGraph(logs, { git: true, showRemotes: true, uncommittedCount: 0, hasFilter: false })
            .branchOptions
        : [],
    [git, logs]
  )
  const graphWidth = Math.max(44, model.maxLanes * LANE_STEP + LANE_PAD * 2)
  const showFooterRow = hasMore && model.rows.length > 0

  const rowVirtualizer = useVirtualizer({
    count: model.rows.length + (showFooterRow ? 1 : 0),
    getScrollElement: () => scrollRef.current,
    estimateSize: (index) => {
      if (index >= model.rows.length) return LOAD_MORE_ROW_HEIGHT
      const row = model.rows[index]
      return row?.kind === 'commit' && expandedKeys.has(row.key) ? 116 : ROW_HEIGHT
    },
    getItemKey: (index) => {
      if (index >= model.rows.length) return '__load_more__'
      const row = model.rows[index]
      return row.kind === 'uncommitted' ? '__uncommitted__' : row.key
    },
    overscan: 12
  })

  const toggleExpanded = (key: string) => {
    setExpandedKeys((prev) => {
      const next = new Set(prev)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })
  }

  const copyHash = (value: string) => {
    void navigator.clipboard?.writeText(value)
    setCopiedHash(value)
    if (copyTimerRef.current !== undefined) window.clearTimeout(copyTimerRef.current)
    copyTimerRef.current = window.setTimeout(() => setCopiedHash(undefined), 1500)
  }

  const branchSelectOptions = useMemo(
    () => [{ value: 'all', label: t.vcAllBranches }, { value: 'current', label: t.vcCurrentBranch }, ...allBranches],
    [allBranches]
  )

  const trailingLanes = model.rows.length > 0 ? model.rows[model.rows.length - 1].continuationLanes : []

  return (
    <div className="vc-graph" style={{ '--vc-graph-col-width': `${graphWidth}px` } as React.CSSProperties}>
      {logs.length > 0 && (
        <div className="vc-graph-toolbar">
          {git && (
            <>
              <span className="vc-graph-toolbar-label">{t.vcBranches}</span>
              <DropdownSelect
                forceCustomMenu
                className="vc-graph-branch-select"
                menuWidth="auto"
                ariaLabel={t.vcBranches}
                value={branchScope}
                options={branchSelectOptions}
                onChange={setBranchScope}
              />
              <label className="vc-graph-remote-toggle">
                <Checkbox size="sm" checked={showRemotes} onChange={(event) => setShowRemotes(event.target.checked)} />
                <span>{t.vcShowRemoteBranches}</span>
              </label>
            </>
          )}
          <span className="vc-spacer" />
          <div className="vc-graph-filter">
            <Input
              sizeVariant="sm"
              prefix={<AppIcon name="search" size={12} />}
              aria-label={t.vcFilterCommits}
              placeholder={t.vcFilterCommits}
              value={query}
              onChange={(event) => setQuery(event.target.value)}
              onKeyDown={(event) => {
                if (event.key === 'Escape') setQuery('')
              }}
            />
          </div>
        </div>
      )}
      {model.rows.length > 0 && (
        <div className="vc-graph-head" aria-hidden="true">
          <span>{t.vcGraph}</span>
          <span>{t.vcDescription}</span>
          <span className="vc-graph-col-date">{t.svnDate}</span>
          <span className="vc-graph-col-author">{t.svnAuthor}</span>
          <span className="vc-graph-col-hash">{t.vcCommitHash}</span>
        </div>
      )}
      <div className="svn-scroll vc-graph-scroll">
        <div
          className="svn-scroll-body"
          ref={scrollRef}
          onScroll={(event) => {
            if (!hasMore || loadingMore || hasFilter || !onLoadMore) return
            const el = event.currentTarget
            if (el.scrollHeight - el.scrollTop - el.clientHeight < LOAD_MORE_THRESHOLD_PX) {
              onLoadMore()
            }
          }}
        >
          {model.rows.length === 0 ? (
            <div className="svn-empty">
              <AppIcon name={logs.length ? 'search' : 'history'} size={24} />
              {logs.length ? t.vcNoMatches : t.svnNoHistory}
            </div>
          ) : (
            <div className="vc-graph-list" style={{ height: `${rowVirtualizer.getTotalSize()}px` }}>
              {rowVirtualizer.getVirtualItems().map((virtualItem) => {
                const isFooter = virtualItem.index >= model.rows.length
                if (isFooter) {
                  return (
                    <div
                      key={virtualItem.key}
                      className="vc-graph-virtual-item"
                      data-index={virtualItem.index}
                      ref={rowVirtualizer.measureElement}
                      style={{ transform: `translateY(${virtualItem.start}px)` }}
                    >
                      <div className="vc-graph-more-row">
                        <svg
                          className="vc-graph-rails"
                          width={graphWidth}
                          viewBox={`0 0 ${graphWidth} 100`}
                          preserveAspectRatio="none"
                          aria-hidden="true"
                        >
                          {trailingLanes.map((lane, idx) => (
                            <line
                              key={idx}
                              x1={laneX(lane.col)}
                              y1={0}
                              x2={laneX(lane.col)}
                              y2={100}
                              stroke={lane.dashed ? 'var(--text-muted)' : laneColor(lane.color)}
                              strokeWidth={lane.dashed ? 1.5 : 1.75}
                              strokeDasharray={lane.dashed ? '3 2' : undefined}
                              vectorEffect="non-scaling-stroke"
                            />
                          ))}
                        </svg>
                        <div className="vc-graph-more-cell">
                          {loadingMore ? (
                            <span className="vc-graph-loading-more">{t.vcLoadingMore}</span>
                          ) : (
                            <Button size="sm" variant="ghost" className="vc-graph-load-more-btn" onClick={onLoadMore}>
                              {t.vcLoadMoreCommits}
                            </Button>
                          )}
                        </div>
                      </div>
                    </div>
                  )
                }

                const row = model.rows[virtualItem.index]
                if (row.kind === 'uncommitted') {
                  const cx = laneX(row.col)
                  return (
                    <div
                      key={virtualItem.key}
                      className="vc-graph-virtual-item"
                      data-index={virtualItem.index}
                      ref={rowVirtualizer.measureElement}
                      style={{ transform: `translateY(${virtualItem.start}px)` }}
                    >
                      <div
                        className="vc-graph-row vc-graph-row--uncommitted"
                        role="button"
                        tabIndex={0}
                        onClick={onOpenChanges}
                        onKeyDown={(event) => {
                          if (event.key === 'Enter' || event.key === ' ') {
                            event.preventDefault()
                            onOpenChanges()
                          }
                        }}
                      >
                        <svg className="vc-graph-svg" width={graphWidth} height={ROW_HEIGHT} aria-hidden="true">
                          {row.segments.map((seg, idx) => (
                            <path
                              key={idx}
                              d={segmentPath(seg)}
                              fill="none"
                              stroke="var(--text-muted)"
                              strokeWidth={1.5}
                              strokeDasharray="3 2"
                              strokeLinecap="round"
                            />
                          ))}
                          <circle
                            cx={cx}
                            cy={ROW_CY}
                            r={3.5}
                            fill="var(--surface-panel)"
                            stroke="var(--text-muted)"
                            strokeWidth={1.6}
                          />
                        </svg>
                        <span className="vc-graph-desc">
                          <span className="vc-graph-subject vc-graph-uncommitted-label">
                            {formatMessage(t.vcUncommittedChanges, { count: row.count })}
                          </span>
                        </span>
                        <span className="vc-graph-col-date vc-graph-muted">—</span>
                        <span className="vc-graph-col-author vc-graph-muted">—</span>
                        <span className="vc-graph-col-hash vc-graph-muted">*</span>
                      </div>
                    </div>
                  )
                }

                const { log } = row
                const raw = (log.message || '').trim()
                const lines = raw ? raw.split(/\r?\n/) : []
                const subject = lines[0] || t.svnNoMessage
                const hasBody = lines.slice(1).join('\n').trim().length > 0
                const expanded = expandedKeys.has(row.key)
                const cx = laneX(row.col)
                const color = laneColor(row.color)
                const fullHash = log.hash || (git ? log.revision : `r${log.revision}`)
                const shortHash = git ? log.revision : `r${log.revision}`
                const dateText = formatTransferDateTime(Date.parse(log.date))
                return (
                  <div
                    key={virtualItem.key}
                    className="vc-graph-virtual-item"
                    data-index={virtualItem.index}
                    ref={rowVirtualizer.measureElement}
                    style={{ transform: `translateY(${virtualItem.start}px)` }}
                  >
                    <div className="svn-log vc-graph-entry" data-expanded={expanded || undefined}>
                      <div
                        className="vc-graph-row"
                        role="button"
                        tabIndex={0}
                        aria-expanded={expanded}
                        onClick={() => toggleExpanded(row.key)}
                        onKeyDown={(event) => {
                          if (event.key === 'Enter' || event.key === ' ') {
                            event.preventDefault()
                            toggleExpanded(row.key)
                          }
                        }}
                      >
                        <svg className="vc-graph-svg" width={graphWidth} height={ROW_HEIGHT} aria-hidden="true">
                          {row.segments.map((seg, idx) => {
                            const dashed = seg.kind.startsWith('uncommitted')
                            return (
                              <path
                                key={idx}
                                d={segmentPath(seg)}
                                fill="none"
                                stroke={dashed ? 'var(--text-muted)' : laneColor(seg.color)}
                                strokeWidth={dashed ? 1.5 : 1.75}
                                strokeDasharray={dashed ? '3 2' : undefined}
                                strokeLinecap="round"
                              />
                            )
                          })}
                          {row.isHead ? (
                            <>
                              <circle
                                cx={cx}
                                cy={ROW_CY}
                                r={4.5}
                                fill="var(--surface-panel)"
                                stroke={color}
                                strokeWidth={2}
                              />
                              <circle cx={cx} cy={ROW_CY} r={1.6} fill={color} />
                            </>
                          ) : row.isMerge ? (
                            <circle
                              cx={cx}
                              cy={ROW_CY}
                              r={4}
                              fill="var(--surface-panel)"
                              stroke={color}
                              strokeWidth={1.8}
                            />
                          ) : (
                            <circle
                              cx={cx}
                              cy={ROW_CY}
                              r={3.5}
                              fill={color}
                              stroke="var(--surface-panel)"
                              strokeWidth={1}
                            />
                          )}
                        </svg>
                        <span className="vc-graph-desc">
                          {row.badges.map((badge, idx) => (
                            <RefBadge key={`${badge.kind}:${badge.label}:${idx}`} badge={badge} lane={row.color} />
                          ))}
                          <span className="vc-graph-subject" title={raw || subject}>
                            {subject}
                          </span>
                          {hasBody && !expanded ? (
                            <span className="vc-graph-more" aria-hidden="true">
                              …
                            </span>
                          ) : null}
                        </span>
                        <time className="vc-graph-col-date">{dateText?.slice(0, 16) || '—'}</time>
                        <span className="vc-graph-col-author" title={log.author || '—'}>
                          {log.author || '—'}
                        </span>
                        <span className="vc-graph-col-hash svn-revision">{shortHash}</span>
                      </div>
                      {expanded && (
                        <div className="vc-graph-detail-row">
                          <svg
                            className="vc-graph-rails"
                            width={graphWidth}
                            viewBox={`0 0 ${graphWidth} 100`}
                            preserveAspectRatio="none"
                            aria-hidden="true"
                          >
                            {row.continuationLanes.map((lane, idx) => (
                              <line
                                key={idx}
                                x1={laneX(lane.col)}
                                y1={0}
                                x2={laneX(lane.col)}
                                y2={100}
                                stroke={lane.dashed ? 'var(--text-muted)' : laneColor(lane.color)}
                                strokeWidth={lane.dashed ? 1.5 : 1.75}
                                strokeDasharray={lane.dashed ? '3 2' : undefined}
                                vectorEffect="non-scaling-stroke"
                              />
                            ))}
                          </svg>
                          <div className="vc-graph-detail">
                            <div className="vc-graph-detail-meta">
                              <span className="vc-graph-detail-hash-group">
                                <span className="vc-graph-detail-hash">{fullHash}</span>
                                <Button
                                  size="sm"
                                  variant="ghost"
                                  className="vc-graph-copy-btn"
                                  title={copiedHash === fullHash ? t.vcHashCopied : t.vcCopyHash}
                                  aria-label={t.vcCopyHash}
                                  onClick={(event) => {
                                    event.stopPropagation()
                                    copyHash(fullHash)
                                  }}
                                >
                                  <AppIcon name={copiedHash === fullHash ? 'check' : 'copy'} size={12} />
                                </Button>
                              </span>
                              <span className="vc-graph-detail-item">{log.author || '—'}</span>
                              {dateText ? <time className="vc-graph-detail-item">{dateText}</time> : null}
                              {log.parents && log.parents.length > 0 ? (
                                <span className="vc-graph-detail-item">
                                  {t.vcParents}:{' '}
                                  <code>{log.parents.map((parent) => parent.slice(0, 7)).join(', ')}</code>
                                </span>
                              ) : null}
                            </div>
                            <pre className="vc-graph-detail-msg">{raw || t.svnNoMessage}</pre>
                          </div>
                        </div>
                      )}
                    </div>
                  </div>
                )
              })}
            </div>
          )}
        </div>
        <VerticalScrollbar scrollRef={scrollRef} ariaLabel={t.svnHistory} />
      </div>
    </div>
  )
}
