import type { VersionControlKind } from '@fileterm/core'

export const RECENT_VC_REPOS_KEY = 'fileterm:version-control:recent-paths:v1'
export const MAX_RECENT_VC_REPOS = 12

export interface RecentVersionControlRepo {
  path: string
  kind: VersionControlKind
  pinned?: boolean
  useCount: number
  lastOpenedAt: number
}

export function normalizeRepoPath(value: string): string {
  const trimmed = value.trim()
  if (!trimmed) return ''
  if (trimmed === '/' || /^[A-Za-z]:[/\\]?$/.test(trimmed)) {
    return trimmed
  }
  return trimmed.replace(/[/\\]+$/, '')
}

export function repoDisplayName(path: string): string {
  const normalized = normalizeRepoPath(path)
  if (!normalized) return ''
  const parts = normalized.split(/[/\\]/).filter(Boolean)
  return parts.at(-1) || normalized
}

export function sortRecentRepos(items: RecentVersionControlRepo[]): RecentVersionControlRepo[] {
  return [...items].sort((a, b) => {
    const pinDiff = Number(Boolean(b.pinned)) - Number(Boolean(a.pinned))
    if (pinDiff !== 0) return pinDiff
    if (b.lastOpenedAt !== a.lastOpenedAt) return b.lastOpenedAt - a.lastOpenedAt
    return b.useCount - a.useCount
  })
}

export function parseRecentRepos(raw: string | null): RecentVersionControlRepo[] {
  if (!raw) return []
  let parsed: unknown
  try {
    parsed = JSON.parse(raw)
  } catch {
    return []
  }
  if (!Array.isArray(parsed)) return []

  const byPath = new Map<string, RecentVersionControlRepo>()
  for (const entry of parsed) {
    if (!entry || typeof entry !== 'object') continue
    const candidate = entry as Record<string, unknown>
    if (typeof candidate.path !== 'string') continue
    const path = normalizeRepoPath(candidate.path)
    if (!path) continue
    if (candidate.kind !== 'git' && candidate.kind !== 'svn') continue
    const useCount =
      typeof candidate.useCount === 'number' && Number.isFinite(candidate.useCount) && candidate.useCount > 0
        ? Math.floor(candidate.useCount)
        : 1
    const lastOpenedAt =
      typeof candidate.lastOpenedAt === 'number' && Number.isFinite(candidate.lastOpenedAt) ? candidate.lastOpenedAt : 0
    const pinned = candidate.pinned === true
    const existing = byPath.get(path)
    if (existing) {
      byPath.set(path, {
        path,
        kind:
          candidate.lastOpenedAt !== undefined && lastOpenedAt >= existing.lastOpenedAt
            ? candidate.kind
            : existing.kind,
        pinned: existing.pinned || pinned,
        useCount: existing.useCount + useCount,
        lastOpenedAt: Math.max(existing.lastOpenedAt, lastOpenedAt)
      })
    } else {
      byPath.set(path, { path, kind: candidate.kind, ...(pinned ? { pinned: true } : {}), useCount, lastOpenedAt })
    }
  }
  return trimRecentRepos(sortRecentRepos(Array.from(byPath.values())))
}

function trimRecentRepos(sorted: RecentVersionControlRepo[]): RecentVersionControlRepo[] {
  const pinned = sorted.filter((item) => item.pinned).slice(0, MAX_RECENT_VC_REPOS)
  const unpinnedBudget = Math.max(0, MAX_RECENT_VC_REPOS - pinned.length)
  const unpinned = sorted.filter((item) => !item.pinned).slice(0, unpinnedBudget)
  return [...pinned, ...unpinned]
}

export function recordRecentRepo(
  items: RecentVersionControlRepo[],
  { path: rawPath, kind, now = Date.now() }: { path: string; kind: VersionControlKind; now?: number }
): RecentVersionControlRepo[] {
  const path = normalizeRepoPath(rawPath)
  if (!path) return items
  let matched = false
  const next = items.map((item) => {
    if (normalizeRepoPath(item.path) !== path) return item
    matched = true
    return {
      ...item,
      path,
      kind,
      useCount: item.useCount + 1,
      lastOpenedAt: now
    }
  })
  if (!matched) {
    next.push({ path, kind, useCount: 1, lastOpenedAt: now })
  }
  return trimRecentRepos(sortRecentRepos(next))
}

export function togglePinRecentRepo(items: RecentVersionControlRepo[], rawPath: string): RecentVersionControlRepo[] {
  const path = normalizeRepoPath(rawPath)
  if (!path) return items
  const next = items.map((item) => {
    if (normalizeRepoPath(item.path) !== path) return item
    if (item.pinned) {
      const { pinned: _pinned, ...rest } = item
      return rest
    }
    return { ...item, pinned: true }
  })
  return trimRecentRepos(sortRecentRepos(next))
}

export function removeRecentRepo(items: RecentVersionControlRepo[], rawPath: string): RecentVersionControlRepo[] {
  const path = normalizeRepoPath(rawPath)
  if (!path) return items
  return items.filter((item) => normalizeRepoPath(item.path) !== path)
}

const listeners = new Set<() => void>()

function emitChange() {
  for (const listener of listeners) listener()
}

export function loadRecentLocalRepos(): RecentVersionControlRepo[] {
  try {
    return parseRecentRepos(window.localStorage.getItem(RECENT_VC_REPOS_KEY))
  } catch {
    return []
  }
}

export function saveRecentLocalRepos(items: RecentVersionControlRepo[]): void {
  try {
    window.localStorage.setItem(RECENT_VC_REPOS_KEY, JSON.stringify(items))
  } catch {
    // Ignore unavailable or quota-exceeded storage gracefully.
  }
  emitChange()
}

export function subscribeRecentLocalRepos(listener: () => void): () => void {
  listeners.add(listener)
  const onStorage = (event: StorageEvent) => {
    if (event.key === RECENT_VC_REPOS_KEY || event.key === null) listener()
  }
  window.addEventListener('storage', onStorage)
  return () => {
    listeners.delete(listener)
    window.removeEventListener('storage', onStorage)
  }
}

export function recordRecentLocalRepo(path: string, kind: VersionControlKind): RecentVersionControlRepo[] {
  const next = recordRecentRepo(loadRecentLocalRepos(), { path, kind })
  saveRecentLocalRepos(next)
  return next
}

export function togglePinLocalRepo(path: string): RecentVersionControlRepo[] {
  const next = togglePinRecentRepo(loadRecentLocalRepos(), path)
  saveRecentLocalRepos(next)
  return next
}

export function removeRecentLocalRepo(path: string): RecentVersionControlRepo[] {
  const next = removeRecentRepo(loadRecentLocalRepos(), path)
  saveRecentLocalRepos(next)
  return next
}
