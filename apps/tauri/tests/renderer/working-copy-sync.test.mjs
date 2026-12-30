import assert from 'node:assert/strict'
import test from 'node:test'
import * as sync from '../../src/renderer/features/version-control/working-copy-sync.ts'

test('areVersionControlStatusesEqual compares branch, upstream, and change metadata', () => {
  const base = {
    branch: 'main',
    upstream: 'origin/main',
    changes: [
      { path: 'a.ts', status: 'modified', conflicted: false, staged: true, stagedStatus: 'modified', unstaged: false }
    ]
  }
  assert.equal(sync.areVersionControlStatusesEqual(undefined, base), false)
  assert.equal(
    sync.areVersionControlStatusesEqual(base, {
      ...base,
      changes: [{ ...base.changes[0] }]
    }),
    true
  )
  assert.equal(sync.areVersionControlStatusesEqual(base, { ...base, branch: 'feat' }), false)
  assert.equal(sync.areVersionControlStatusesEqual(base, { ...base, upstream: undefined }), false)
  assert.equal(
    sync.areVersionControlStatusesEqual(base, {
      ...base,
      changes: [{ ...base.changes[0], unstaged: true }]
    }),
    false
  )
  assert.equal(
    sync.areVersionControlStatusesEqual(base, {
      ...base,
      changes: [{ ...base.changes[0], stagedStatus: 'added' }]
    }),
    false
  )
})

test('reconcileSelectedPaths keeps only still-matching selections on the same side', () => {
  const changes = [
    { path: 'a.ts', status: 'modified', conflicted: false, staged: false, unstaged: true },
    { path: 'b.ts', status: 'added', conflicted: false, staged: true, unstaged: false }
  ]
  assert.deepEqual(sync.reconcileSelectedPaths(['a.ts', 'b.ts', 'missing.ts'], 'unstaged', true, changes), {
    paths: ['a.ts'],
    group: 'unstaged'
  })
  assert.deepEqual(sync.reconcileSelectedPaths(['a.ts'], 'staged', true, changes), {
    paths: [],
    group: 'unstaged'
  })
  assert.deepEqual(sync.reconcileSelectedPaths(['a.ts', 'b.ts', 'missing.ts'], 'unstaged', false, changes), {
    paths: ['a.ts', 'b.ts'],
    group: 'unstaged'
  })
})

test('hasChangeOnReviewSide checks staged and unstaged presence for Git and existence for SVN', () => {
  const changes = [{ path: 'a.ts', status: 'modified', conflicted: false, staged: true, unstaged: false }]
  assert.equal(sync.hasChangeOnReviewSide(changes, 'a.ts', true, true), true)
  assert.equal(sync.hasChangeOnReviewSide(changes, 'a.ts', false, true), false)
  assert.equal(sync.hasChangeOnReviewSide(changes, 'a.ts', false, false), true)
  assert.equal(sync.hasChangeOnReviewSide(changes, 'b.ts', false, false), false)
})

test('shouldRefreshHistoryAfterStatusChange detects branch, upstream, and external commit transitions', () => {
  const withStaged = {
    branch: 'main',
    upstream: 'origin/main',
    changes: [{ path: 'a.ts', status: 'modified', conflicted: false, staged: true, unstaged: false }]
  }
  const clean = { branch: 'main', upstream: 'origin/main', changes: [] }
  assert.equal(sync.shouldRefreshHistoryAfterStatusChange(undefined, clean), false)
  assert.equal(sync.shouldRefreshHistoryAfterStatusChange(withStaged, clean), true)
  assert.equal(sync.shouldRefreshHistoryAfterStatusChange(clean, withStaged), false)
  assert.equal(sync.shouldRefreshHistoryAfterStatusChange(clean, { ...clean, branch: 'dev' }), true)
  assert.equal(sync.shouldRefreshHistoryAfterStatusChange(clean, { ...clean, upstream: undefined }), true)
})

test('nextAutoRefreshDelayMs applies base interval, duration floor, backoff, and 30s cap', () => {
  assert.equal(
    sync.nextAutoRefreshDelayMs({ remote: false, git: true, lastDurationMs: 20, consecutiveFailures: 0 }),
    3000
  )
  assert.equal(
    sync.nextAutoRefreshDelayMs({ remote: false, git: false, lastDurationMs: 20, consecutiveFailures: 0 }),
    4000
  )
  assert.equal(
    sync.nextAutoRefreshDelayMs({ remote: true, git: true, lastDurationMs: 20, consecutiveFailures: 0 }),
    5000
  )
  assert.equal(
    sync.nextAutoRefreshDelayMs({ remote: true, git: false, lastDurationMs: 20, consecutiveFailures: 0 }),
    8000
  )
  assert.equal(
    sync.nextAutoRefreshDelayMs({ remote: false, git: true, lastDurationMs: 1200, consecutiveFailures: 0 }),
    4800
  )
  assert.equal(
    sync.nextAutoRefreshDelayMs({ remote: false, git: true, lastDurationMs: 20, consecutiveFailures: 2 }),
    12000
  )
  assert.equal(
    sync.nextAutoRefreshDelayMs({ remote: true, git: false, lastDurationMs: 2000, consecutiveFailures: 5 }),
    30000
  )
})
