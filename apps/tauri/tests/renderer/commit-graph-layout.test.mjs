import assert from 'node:assert/strict'
import test from 'node:test'
import {
  computeCommitGraph,
  filterCommitLogs,
  pairRefs
} from '../../src/renderer/features/version-control/commit-graph-layout.ts'

test('pairRefs pairs HEAD and local branches with matching remotes and orders tags last', () => {
  const refs = [
    { kind: 'head', name: 'feat/svn' },
    { kind: 'branch', name: 'main' },
    { kind: 'remote', remote: 'origin', name: 'main' },
    { kind: 'remote', remote: 'origin', name: 'feat/other' },
    { kind: 'tag', name: 'v1.0.0' }
  ]

  const withRemotes = pairRefs(refs, true)
  assert.deepEqual(withRemotes, [
    { kind: 'head', label: 'feat/svn', isHead: true },
    { kind: 'branch', label: 'main', isHead: false, remotes: ['origin'] },
    { kind: 'remote', label: 'origin/feat/other' },
    { kind: 'tag', label: 'v1.0.0' }
  ])

  const withoutRemotes = pairRefs(refs, false)
  assert.deepEqual(withoutRemotes, [
    { kind: 'head', label: 'feat/svn', isHead: true },
    { kind: 'branch', label: 'main', isHead: false },
    { kind: 'tag', label: 'v1.0.0' }
  ])

  const detached = pairRefs([{ kind: 'head', name: 'HEAD' }], true)
  assert.deepEqual(detached, [{ kind: 'head', label: 'HEAD', isHead: true }])
})

test('filterCommitLogs handles branch scopes, remote visibility, and text queries', () => {
  const logs = [
    {
      hash: 'r1',
      revision: 'r1',
      parents: ['m1'],
      refs: [{ kind: 'remote', remote: 'origin', name: 'feat/remote' }],
      author: 'alice',
      date: '2026-12-29T12:00:00Z',
      message: 'remote preview'
    },
    {
      hash: 'h1',
      revision: 'h1',
      parents: ['m1'],
      refs: [{ kind: 'head', name: 'feat/local' }],
      author: 'bob',
      date: '2026-12-29T11:00:00Z',
      message: 'local work'
    },
    {
      hash: 'm1',
      revision: 'm1',
      parents: [],
      refs: [
        { kind: 'branch', name: 'main' },
        { kind: 'remote', remote: 'origin', name: 'main' }
      ],
      author: 'carol',
      date: '2026-12-28T10:00:00Z',
      message: 'initial commit'
    }
  ]

  assert.deepEqual(
    filterCommitLogs(logs, { branchScope: 'current', showRemotes: true, query: '' }).map((x) => x.hash),
    ['h1', 'm1']
  )
  assert.deepEqual(
    filterCommitLogs(logs, { branchScope: 'branch:main', showRemotes: true, query: '' }).map((x) => x.hash),
    ['m1']
  )
  assert.deepEqual(
    filterCommitLogs(logs, { branchScope: 'all', showRemotes: false, query: '' }).map((x) => x.hash),
    ['h1', 'm1']
  )
  assert.deepEqual(
    filterCommitLogs(logs, { branchScope: 'all', showRemotes: true, query: 'feat/remote' }).map((x) => x.hash),
    ['r1']
  )
})

test('computeCommitGraph falls back to single lane for SVN', () => {
  const model = computeCommitGraph(
    [
      { revision: '10', author: 'lin', date: '2026-12-29T10:00:00Z', message: 'latest' },
      { revision: '9', author: 'lin', date: '2026-12-28T10:00:00Z', message: 'older' }
    ],
    { git: false, showRemotes: true, uncommittedCount: 3, hasFilter: false }
  )
  assert.equal(model.maxLanes, 1)
  assert.equal(model.rows.length, 2)
  assert.equal(model.rows[0].kind, 'commit')
  assert.equal(model.rows[0].col, 0)
  assert.equal(model.rows[1].col, 0)
})

test('computeCommitGraph builds multi-lane merge curves and routes uncommitted line to HEAD', () => {
  const logs = [
    {
      hash: 'remote_tip',
      revision: 'rem1',
      parents: ['merge_1'],
      refs: [{ kind: 'remote', remote: 'origin', name: 'feat/remote' }],
      author: 'alice',
      date: '2026-12-29T15:00:00Z',
      message: 'remote tip above head'
    },
    {
      hash: 'merge_1',
      revision: 'mrg1',
      parents: ['main_1', 'feat_1'],
      refs: [
        { kind: 'head', name: 'main' },
        { kind: 'remote', remote: 'origin', name: 'main' }
      ],
      author: 'bob',
      date: '2026-12-29T14:00:00Z',
      message: 'Merge PR #10'
    },
    {
      hash: 'feat_1',
      revision: 'fea1',
      parents: ['main_1'],
      refs: [],
      author: 'bob',
      date: '2026-12-29T13:00:00Z',
      message: 'feature commit'
    },
    {
      hash: 'main_1',
      revision: 'man1',
      parents: [],
      refs: [{ kind: 'tag', name: 'v1.0.0' }],
      author: 'carol',
      date: '2026-12-29T12:00:00Z',
      message: 'root commit'
    }
  ]

  const model = computeCommitGraph(logs, { git: true, showRemotes: true, uncommittedCount: 4, hasFilter: false })
  assert.equal(model.rows[0].kind, 'uncommitted')
  assert.equal(model.rows[0].count, 4)

  const remoteRow = model.rows[1]
  const headRow = model.rows[2]
  const featRow = model.rows[3]
  assert.equal(remoteRow.kind, 'commit')
  assert.equal(headRow.kind, 'commit')
  assert.equal(headRow.isHead, true)
  assert.equal(headRow.isMerge, true)
  assert.equal(featRow.col, 1)
  assert.ok(model.maxLanes >= 2)

  // Uncommitted lane avoids overlapping remote tip commit above HEAD and curves into HEAD.
  assert.notEqual(model.rows[0].col, remoteRow.col)
  assert.ok(remoteRow.segments.some((seg) => seg.kind === 'uncommitted-pass' && seg.fromCol === model.rows[0].col))
  assert.ok(
    headRow.segments.some(
      (seg) => seg.kind === 'uncommitted-in' && seg.fromCol === model.rows[0].col && seg.toCol === headRow.col
    )
  )
  // Merge row forks out to lane 1 for feat_1 and keeps lane 0 for main_1.
  assert.ok(headRow.segments.some((seg) => seg.kind === 'out' && seg.toCol === 1))
  assert.ok(headRow.continuationLanes.some((lane) => lane.col === 1))
})
