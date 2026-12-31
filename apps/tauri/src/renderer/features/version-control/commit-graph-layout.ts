import type { VersionControlLog, VersionControlRef } from '@fileterm/core'

export const GRAPH_LANE_COUNT = 6

export interface GraphRefBadge {
  kind: 'head' | 'branch' | 'remote' | 'tag'
  label: string
  remotes?: string[]
  isHead?: boolean
}

export type GraphSegmentKind = 'pass' | 'in' | 'out' | 'uncommitted-pass' | 'uncommitted-in' | 'uncommitted-out'

export interface GraphSegment {
  fromCol: number
  toCol: number
  color: number
  kind: GraphSegmentKind
}

export interface GraphContinuationLane {
  col: number
  color: number
  dashed?: boolean
}

export interface CommitGraphUncommittedRow {
  kind: 'uncommitted'
  count: number
  col: number
  color: number
  segments: GraphSegment[]
  continuationLanes: GraphContinuationLane[]
}

export interface CommitGraphCommitRow {
  kind: 'commit'
  log: VersionControlLog
  key: string
  col: number
  color: number
  isHead: boolean
  isMerge: boolean
  badges: GraphRefBadge[]
  segments: GraphSegment[]
  continuationLanes: GraphContinuationLane[]
}

export type CommitGraphRow = CommitGraphUncommittedRow | CommitGraphCommitRow

export interface CommitGraphModel {
  rows: CommitGraphRow[]
  maxLanes: number
  branchOptions: { value: string; label: string }[]
  headBranch?: string
}

export function pairRefs(refs: VersionControlRef[] | undefined, showRemotes: boolean): GraphRefBadge[] {
  if (!refs?.length) return []
  const headBadges: GraphRefBadge[] = []
  const branchBadges: GraphRefBadge[] = []
  const matchedRemotes = new Set<number>()
  const remotes = refs.map((ref, index) => ({ ref, index })).filter(({ ref }) => ref.kind === 'remote')

  for (const ref of refs) {
    if (ref.kind !== 'head' && ref.kind !== 'branch') continue
    if (ref.kind === 'head' && ref.name === 'HEAD') {
      headBadges.push({ kind: 'head', label: 'HEAD', isHead: true })
      continue
    }
    const matching: string[] = []
    if (showRemotes) {
      for (const candidate of remotes) {
        if (candidate.ref.name === ref.name) {
          matchedRemotes.add(candidate.index)
          if (candidate.ref.remote) matching.push(candidate.ref.remote)
        }
      }
    }
    const badge: GraphRefBadge = {
      kind: ref.kind,
      label: ref.name,
      isHead: ref.kind === 'head',
      ...(matching.length ? { remotes: matching } : {})
    }
    if (ref.kind === 'head') headBadges.push(badge)
    else branchBadges.push(badge)
  }

  const standaloneRemotes: GraphRefBadge[] = []
  if (showRemotes) {
    for (const { ref, index } of remotes) {
      if (matchedRemotes.has(index)) continue
      standaloneRemotes.push({
        kind: 'remote',
        label: ref.remote ? `${ref.remote}/${ref.name}` : ref.name
      })
    }
  }

  const tagBadges: GraphRefBadge[] = refs
    .filter((ref) => ref.kind === 'tag')
    .map((ref) => ({ kind: 'tag', label: ref.name }))

  return [...headBadges, ...branchBadges, ...standaloneRemotes, ...tagBadges]
}

export function collectBranchTargets(logs: VersionControlLog[]): {
  headBranch?: string
  branches: string[]
} {
  let headBranch: string | undefined
  const set = new Set<string>()
  for (const log of logs) {
    for (const ref of log.refs ?? []) {
      if (ref.kind === 'head' && ref.name !== 'HEAD') {
        headBranch = ref.name
        set.add(ref.name)
      } else if (ref.kind === 'branch') {
        set.add(ref.name)
      }
    }
  }
  const branches = Array.from(set).sort((a, b) => {
    if (a === headBranch) return -1
    if (b === headBranch) return 1
    return a.localeCompare(b)
  })
  return { headBranch, branches }
}

function collectAncestors(logs: VersionControlLog[], seeds: VersionControlLog[]): Set<string> {
  const byKey = new Map<string, VersionControlLog>()
  for (const log of logs) byKey.set(log.hash || log.revision, log)
  const visited = new Set<string>()
  const queue: string[] = []
  for (const seed of seeds) {
    const key = seed.hash || seed.revision
    if (!visited.has(key)) {
      visited.add(key)
      queue.push(key)
    }
  }
  while (queue.length > 0) {
    const key = queue.shift()!
    const current = byKey.get(key)
    if (!current?.parents) continue
    for (const parent of current.parents) {
      if (!visited.has(parent) && byKey.has(parent)) {
        visited.add(parent)
        queue.push(parent)
      }
    }
  }
  return visited
}

export function filterCommitLogs(
  logs: VersionControlLog[],
  options: { branchScope: string; showRemotes: boolean; query: string }
): VersionControlLog[] {
  let scoped = logs
  const { branchScope, showRemotes, query } = options
  if (branchScope === 'current') {
    const headSeeds = logs.filter((log) => log.refs?.some((ref) => ref.kind === 'head'))
    if (headSeeds.length > 0) {
      const keep = collectAncestors(logs, headSeeds)
      scoped = logs.filter((log) => keep.has(log.hash || log.revision))
    }
  } else if (branchScope.startsWith('branch:')) {
    const target = branchScope.slice('branch:'.length)
    const branchSeeds = logs.filter((log) =>
      log.refs?.some((ref) => (ref.kind === 'head' || ref.kind === 'branch') && ref.name === target)
    )
    if (branchSeeds.length > 0) {
      const keep = collectAncestors(logs, branchSeeds)
      scoped = logs.filter((log) => keep.has(log.hash || log.revision))
    } else {
      scoped = []
    }
  } else if (!showRemotes) {
    const localSeeds = logs.filter((log) =>
      log.refs?.some((ref) => ref.kind === 'head' || ref.kind === 'branch' || ref.kind === 'tag')
    )
    if (localSeeds.length > 0) {
      const keep = collectAncestors(logs, localSeeds)
      scoped = logs.filter((log) => keep.has(log.hash || log.revision))
    }
  }

  const trimmed = query.trim().toLowerCase()
  if (!trimmed) return scoped
  return scoped.filter((log) => {
    if (log.message.toLowerCase().includes(trimmed)) return true
    if (log.author.toLowerCase().includes(trimmed)) return true
    if (log.revision.toLowerCase().includes(trimmed)) return true
    if (log.hash?.toLowerCase().includes(trimmed)) return true
    if (
      log.refs?.some((ref) => {
        const label = ref.remote ? `${ref.remote}/${ref.name}` : ref.name
        return label.toLowerCase().includes(trimmed)
      })
    ) {
      return true
    }
    return false
  })
}

export function computeCommitGraph(
  logs: VersionControlLog[],
  options: { git: boolean; showRemotes: boolean; uncommittedCount: number; hasFilter: boolean }
): CommitGraphModel {
  const { headBranch, branches } = options.git ? collectBranchTargets(logs) : { headBranch: undefined, branches: [] }
  const branchOptions = branches.map((name) => ({ value: `branch:${name}`, label: name }))

  if (!logs.length) {
    return { rows: [], maxLanes: 1, branchOptions, headBranch }
  }

  const hasGraphTopology = options.git && logs.some((log) => typeof log.hash === 'string' && Array.isArray(log.parents))
  if (!hasGraphTopology) {
    const rows: CommitGraphCommitRow[] = logs.map((log, index) => {
      const segments: GraphSegment[] = []
      const continuationLanes: GraphContinuationLane[] = []
      if (index > 0) segments.push({ fromCol: 0, toCol: 0, color: 0, kind: 'in' })
      if (index < logs.length - 1) {
        segments.push({ fromCol: 0, toCol: 0, color: 0, kind: 'out' })
        continuationLanes.push({ col: 0, color: 0 })
      }
      return {
        kind: 'commit',
        log,
        key: log.hash || log.revision,
        col: 0,
        color: 0,
        isHead: false,
        isMerge: false,
        badges: options.git ? pairRefs(log.refs, options.showRemotes) : [],
        segments,
        continuationLanes
      }
    })
    return { rows, maxLanes: 1, branchOptions, headBranch }
  }

  const activeLanes: Array<{ expectedHash: string; color: number } | null> = []
  let nextColor = 0
  let maxLanes = 1
  let headRowIndex = -1

  const allocateLane = (expectedHash: string, color: number): number => {
    const emptyIndex = activeLanes.findIndex((lane) => lane === null)
    if (emptyIndex >= 0) {
      activeLanes[emptyIndex] = { expectedHash, color }
      return emptyIndex
    }
    activeLanes.push({ expectedHash, color })
    return activeLanes.length - 1
  }

  const trimLanes = () => {
    while (activeLanes.length > 0 && activeLanes[activeLanes.length - 1] === null) {
      activeLanes.pop()
    }
  }

  const commitRows: CommitGraphCommitRow[] = logs.map((log, index) => {
    const key = log.hash || log.revision
    const parents = log.parents ?? []
    const isHead = !!log.refs?.some((ref) => ref.kind === 'head')
    if (isHead && headRowIndex < 0) headRowIndex = index

    const matching: number[] = []
    for (let i = 0; i < activeLanes.length; i++) {
      if (activeLanes[i]?.expectedHash === key) matching.push(i)
    }

    let col: number
    let color: number
    if (matching.length > 0) {
      col = matching[0]
      color = activeLanes[col]!.color
    } else {
      color = nextColor++ % GRAPH_LANE_COUNT
      col = allocateLane(key, color)
    }

    const segments: GraphSegment[] = []
    const matchSet = new Set(matching)

    for (let k = 0; k < activeLanes.length; k++) {
      const lane = activeLanes[k]
      if (!lane) continue
      if (k === col) {
        if (matchSet.has(k)) {
          segments.push({ fromCol: col, toCol: col, color: lane.color, kind: 'in' })
        }
      } else if (matchSet.has(k)) {
        segments.push({ fromCol: k, toCol: col, color: lane.color, kind: 'in' })
        activeLanes[k] = null
      } else {
        segments.push({ fromCol: k, toCol: k, color: lane.color, kind: 'pass' })
      }
    }

    if (parents.length === 0) {
      activeLanes[col] = null
    } else {
      const firstParent = parents[0]
      const existingFirst = activeLanes.findIndex((lane, idx) => idx !== col && lane?.expectedHash === firstParent)
      if (existingFirst >= 0) {
        segments.push({ fromCol: col, toCol: existingFirst, color, kind: 'out' })
        activeLanes[col] = null
      } else {
        activeLanes[col] = { expectedHash: firstParent, color }
        segments.push({ fromCol: col, toCol: col, color, kind: 'out' })
      }

      for (let pIdx = 1; pIdx < parents.length; pIdx++) {
        const parentHash = parents[pIdx]
        const existing = activeLanes.findIndex((lane) => lane?.expectedHash === parentHash)
        if (existing >= 0) {
          const targetColor = activeLanes[existing]!.color
          segments.push({ fromCol: col, toCol: existing, color: targetColor, kind: 'out' })
        } else {
          const branchColor = nextColor++ % GRAPH_LANE_COUNT
          const targetCol = allocateLane(parentHash, branchColor)
          segments.push({ fromCol: col, toCol: targetCol, color: branchColor, kind: 'out' })
        }
      }
    }

    const rowMax = Math.max(col + 1, activeLanes.length, ...segments.map((seg) => Math.max(seg.fromCol, seg.toCol) + 1))
    if (rowMax > maxLanes) maxLanes = rowMax

    trimLanes()
    const continuationLanes: GraphContinuationLane[] = []
    for (let k = 0; k < activeLanes.length; k++) {
      const lane = activeLanes[k]
      if (lane) continuationLanes.push({ col: k, color: lane.color })
    }

    return {
      kind: 'commit',
      log,
      key,
      col,
      color,
      isHead,
      isMerge: parents.length > 1,
      badges: pairRefs(log.refs, options.showRemotes),
      segments,
      continuationLanes
    }
  })

  const rows: CommitGraphRow[] = [...commitRows]
  if (options.git && options.uncommittedCount > 0 && !options.hasFilter && headRowIndex >= 0) {
    const headRow = commitRows[headRowIndex]
    const headCol = headRow.col
    let headColOccupiedAbove = false
    let maxColAbove = -1
    for (let i = 0; i < headRowIndex; i++) {
      const above = commitRows[i]
      if (above.col === headCol) headColOccupiedAbove = true
      if (above.col > maxColAbove) maxColAbove = above.col
      for (const seg of above.segments) {
        if (seg.fromCol === headCol || seg.toCol === headCol) headColOccupiedAbove = true
        maxColAbove = Math.max(maxColAbove, seg.fromCol, seg.toCol)
      }
    }
    const uncommittedCol = headColOccupiedAbove ? maxColAbove + 1 : headCol
    maxLanes = Math.max(maxLanes, uncommittedCol + 1)

    for (let i = 0; i < headRowIndex; i++) {
      const above = commitRows[i]
      above.segments.push({
        fromCol: uncommittedCol,
        toCol: uncommittedCol,
        color: headRow.color,
        kind: 'uncommitted-pass'
      })
      above.continuationLanes.push({ col: uncommittedCol, color: headRow.color, dashed: true })
    }
    headRow.segments.push({
      fromCol: uncommittedCol,
      toCol: headCol,
      color: headRow.color,
      kind: 'uncommitted-in'
    })

    const uncommittedRow: CommitGraphUncommittedRow = {
      kind: 'uncommitted',
      count: options.uncommittedCount,
      col: uncommittedCol,
      color: headRow.color,
      segments: [
        {
          fromCol: uncommittedCol,
          toCol: uncommittedCol,
          color: headRow.color,
          kind: 'uncommitted-out'
        }
      ],
      continuationLanes: [{ col: uncommittedCol, color: headRow.color, dashed: true }]
    }
    rows.unshift(uncommittedRow)
  }

  return { rows, maxLanes, branchOptions, headBranch }
}
