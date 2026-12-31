import { useMemo, useState } from 'react'
import type { VersionControlChange } from '@fileterm/core'
import { Checkbox } from '../../components/common'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { FileIcon } from '../files/file-icon'

type Folder = { folders: Map<string, Folder>; files: VersionControlChange[] }

function tree(items: VersionControlChange[]) {
  const folder = (): Folder => ({ folders: new Map(), files: [] })
  const root = folder()
  for (const item of items) {
    const parts = item.path.split('/')
    let current = root
    for (const part of parts.slice(0, -1)) {
      let next = current.folders.get(part)
      if (!next) {
        next = folder()
        current.folders.set(part, next)
      }
      current = next
    }
    current.files.push(item)
  }
  return root
}

type Props = {
  items: VersionControlChange[]
  git: boolean
  staged: boolean
  disabled?: boolean
  viewMode?: 'list' | 'tree'
  reviewing?: string
  paths: string[]
  onSelect(paths: string[]): void
  onReview(path: string): void
  onQuickStage?(path: string): void
  onQuickUnstage?(path: string): void
  onQuickRevert?(path: string): void
  onQuickStageAll?(paths: string[]): void
  onQuickUnstageAll?(paths: string[]): void
}

export function ChangeTree({
  items,
  git,
  staged,
  disabled = false,
  viewMode = 'list',
  reviewing,
  paths,
  onSelect,
  onReview,
  onQuickStage,
  onQuickUnstage,
  onQuickRevert,
  onQuickStageAll,
  onQuickUnstageAll
}: Props) {
  const [collapsed, setCollapsed] = useState(new Set<string>())
  const root = useMemo(() => tree(items), [items])
  if (!items.length) return null
  const label = git ? (staged ? t.vcStaged : t.vcUnstaged) : t.vcChanges
  const checked = new Set(paths)
  const stageAllTargets = git
    ? items.map((item) => item.path)
    : items.filter((item) => item.status === 'unversioned').map((item) => item.path)
  const statusNames: Record<string, [string, string]> = {
    unversioned: ['?', t.svnUnversioned],
    added: ['A', t.svnAdded],
    deleted: ['D', t.svnDeleted],
    modified: ['M', t.svnModified],
    missing: ['!', t.svnMissing],
    replaced: ['R', t.svnReplaced],
    conflicted: ['C', t.svnConflicted]
  }
  const toggle = (key: string) =>
    setCollapsed((prev) => {
      const next = new Set(prev)
      if (next.has(key)) next.delete(key)
      else next.add(key)
      return next
    })

  function renderFileRow(item: VersionControlChange, level: number, showDir: boolean) {
    const status = item.conflicted ? 'conflicted' : staged ? (item.stagedStatus ?? item.status) : item.status
    const [code, title] = statusNames[status] ?? [status.slice(0, 1), status]
    const slash = item.path.lastIndexOf('/')
    const name = slash >= 0 ? item.path.slice(slash + 1) : item.path
    const dir = slash > 0 ? item.path.slice(0, slash) : ''
    return (
      <div
        key={item.path}
        className="vc-file"
        data-active={reviewing === item.path}
        style={showDir ? undefined : { paddingInlineStart: 6 + level * 8 }}
      >
        <Checkbox
          size="sm"
          checked={checked.has(item.path)}
          aria-label={git ? label + ' · ' + item.path : item.path}
          disabled={disabled}
          onChange={(event) =>
            onSelect(event.target.checked ? [...paths, item.path] : paths.filter((path) => path !== item.path))
          }
        />
        <button
          type="button"
          disabled={disabled}
          aria-label={item.path}
          title={item.path}
          onClick={() => onReview(item.path)}
        >
          <FileIcon name={item.path} size={14} />
          <span className="vc-file-name">{name}</span>
          {showDir && dir ? <span className="vc-file-dir">{dir}</span> : null}
        </button>
        <div className="vc-row-actions">
          {!staged && !['unversioned', 'ignored'].includes(status) && !(git && item.conflicted) && onQuickRevert && (
            <button
              type="button"
              disabled={disabled}
              title={t.svnRevert}
              aria-label={`${t.svnRevert} ${item.path}`}
              onClick={(event) => {
                event.stopPropagation()
                onQuickRevert(item.path)
              }}
            >
              <AppIcon name="rotate-ccw" size={11} />
            </button>
          )}
          {!staged && (git || status === 'unversioned') && onQuickStage && (
            <button
              type="button"
              disabled={disabled}
              title={git ? t.vcStage : t.svnAdd}
              aria-label={`${git ? t.vcStage : t.svnAdd} ${item.path}`}
              onClick={(event) => {
                event.stopPropagation()
                onQuickStage(item.path)
              }}
            >
              <AppIcon name="plus" size={11} />
            </button>
          )}
          {staged && git && onQuickUnstage && (
            <button
              type="button"
              disabled={disabled}
              title={t.vcUnstage}
              aria-label={`${t.vcUnstage} ${item.path}`}
              onClick={(event) => {
                event.stopPropagation()
                onQuickUnstage(item.path)
              }}
            >
              <AppIcon name="minus" size={11} />
            </button>
          )}
        </div>
        <b className="svn-badge" data-status={status} title={title}>
          {code}
        </b>
      </div>
    )
  }

  function rows(folder: Folder, prefix: string, level: number): React.ReactNode {
    const paddingInlineStart = 6 + level * 8
    return (
      <>
        {Array.from(folder.folders, ([name, node]) => {
          let display = name
          while (!node.files.length && node.folders.size === 1) {
            const [next, child] = node.folders.entries().next().value!
            display += '/' + next
            node = child
          }
          const key = prefix + display + '/'
          const expanded = !collapsed.has(key)
          return (
            <div key={key}>
              <button
                type="button"
                className="vc-dir"
                style={{ paddingInlineStart }}
                title={key}
                aria-expanded={expanded}
                onClick={() => toggle(key)}
              >
                <AppIcon name={expanded ? 'chevron-down' : 'chevron-right'} size={11} />
                <FileIcon name={display} folder expanded={expanded} size={14} />
                <span>{display}</span>
              </button>
              {expanded && rows(node, key, level + 1)}
            </div>
          )
        })}
        {folder.files.map((item) => renderFileRow(item, level, false))}
      </>
    )
  }

  return (
    <div className="vc-group">
      <div className="vc-group-header">
        <button type="button" onClick={() => toggle('')} aria-expanded={!collapsed.has('')}>
          <AppIcon name={collapsed.has('') ? 'chevron-right' : 'chevron-down'} size={11} />
          <span>{label}</span>
        </button>
        <div className="vc-row-actions">
          {staged && git && onQuickUnstageAll && (
            <button
              type="button"
              disabled={disabled}
              title={t.vcUnstage}
              aria-label={`${t.vcUnstage} · ${label}`}
              onClick={(event) => {
                event.stopPropagation()
                onQuickUnstageAll(items.map((item) => item.path))
              }}
            >
              <AppIcon name="minus" size={11} />
            </button>
          )}
          {!staged && onQuickStageAll && stageAllTargets.length > 0 && (
            <button
              type="button"
              disabled={disabled}
              title={git ? t.vcStage : t.svnAdd}
              aria-label={`${git ? t.vcStage : t.svnAdd} · ${label}`}
              onClick={(event) => {
                event.stopPropagation()
                onQuickStageAll(stageAllTargets)
              }}
            >
              <AppIcon name="plus" size={11} />
            </button>
          )}
        </div>
        <Checkbox
          size="sm"
          aria-label={label + ' · ' + t.fileEditorSelectAll}
          title={t.fileEditorSelectAll}
          disabled={disabled}
          checked={items.every((item) => checked.has(item.path))}
          indeterminate={items.some((item) => checked.has(item.path)) && !items.every((item) => checked.has(item.path))}
          onChange={(event) => onSelect(event.target.checked ? items.map((item) => item.path) : [])}
        />
        <span className={staged ? 'vc-count-badge is-accent' : 'vc-count-badge'}>{items.length}</span>
      </div>
      {!collapsed.has('') &&
        (viewMode === 'tree' ? rows(root, '', 0) : items.map((item) => renderFileRow(item, 0, true)))}
    </div>
  )
}
