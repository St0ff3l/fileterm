import type { VersionControlChange, VersionControlResult } from '@fileterm/core'

export type WorkingCopyGroup = 'staged' | 'unstaged'

export function areVersionControlStatusesEqual(
  prev: VersionControlResult<'status'> | undefined,
  next: VersionControlResult<'status'>
): boolean {
  if (!prev) return false
  if (prev.branch !== next.branch || prev.upstream !== next.upstream) return false
  if (prev.changes.length !== next.changes.length) return false
  for (let i = 0; i < prev.changes.length; i += 1) {
    const a = prev.changes[i]
    const b = next.changes[i]
    if (
      a.path !== b.path ||
      a.status !== b.status ||
      Boolean(a.conflicted) !== Boolean(b.conflicted) ||
      Boolean(a.staged) !== Boolean(b.staged) ||
      a.stagedStatus !== b.stagedStatus ||
      Boolean(a.unstaged) !== Boolean(b.unstaged)
    ) {
      return false
    }
  }
  return true
}

export function reconcileSelectedPaths(
  paths: string[],
  group: WorkingCopyGroup,
  git: boolean,
  changes: VersionControlChange[]
): { paths: string[]; group: WorkingCopyGroup } {
  if (!paths.length) return { paths, group: 'unstaged' }
  const byPath = new Map(changes.map((item) => [item.path, item]))
  const nextPaths = paths.filter((path) => {
    const item = byPath.get(path)
    if (!item) return false
    if (!git) return true
    return group === 'staged' ? Boolean(item.staged) : Boolean(item.unstaged)
  })
  return { paths: nextPaths, group: nextPaths.length ? group : 'unstaged' }
}

export function hasChangeOnReviewSide(
  changes: VersionControlChange[],
  path: string,
  staged: boolean,
  git: boolean
): boolean {
  const item = changes.find((entry) => entry.path === path)
  if (!item) return false
  return git ? (staged ? Boolean(item.staged) : Boolean(item.unstaged)) : true
}

export function shouldRefreshHistoryAfterStatusChange(
  prev: VersionControlResult<'status'> | undefined,
  next: VersionControlResult<'status'>
): boolean {
  if (!prev) return false
  if (prev.branch !== next.branch || prev.upstream !== next.upstream) return true
  return prev.changes.some((item) => item.staged) && !next.changes.some((item) => item.staged)
}

export function nextAutoRefreshDelayMs(options: {
  remote: boolean
  git: boolean
  lastDurationMs: number
  consecutiveFailures: number
}): number {
  const base = options.remote ? (options.git ? 5000 : 8000) : options.git ? 3000 : 4000
  const floor = Math.max(base, Math.round(options.lastDurationMs * 4))
  const backoff = 2 ** Math.min(Math.max(0, options.consecutiveFailures), 3)
  return Math.min(30000, floor * backoff)
}
