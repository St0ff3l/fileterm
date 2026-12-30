import assert from 'node:assert/strict'
import test from 'node:test'
import {
  MAX_RECENT_VC_REPOS,
  normalizeRepoPath,
  parseRecentRepos,
  recordRecentRepo,
  removeRecentRepo,
  repoDisplayName,
  togglePinRecentRepo
} from '../../src/renderer/features/version-control/recent-repos.ts'

test('normalizeRepoPath and repoDisplayName handle POSIX and Windows paths', () => {
  assert.equal(normalizeRepoPath(' /Users/demo/repo/// '), '/Users/demo/repo')
  assert.equal(normalizeRepoPath('D:\\Projects\\Atlas\\'), 'D:\\Projects\\Atlas')
  assert.equal(normalizeRepoPath('/'), '/')
  assert.equal(normalizeRepoPath('C:\\'), 'C:\\')
  assert.equal(repoDisplayName('/Users/demo/fileterm/'), 'fileterm')
  assert.equal(repoDisplayName('D:\\Projects\\Atlas-SVN\\'), 'Atlas-SVN')
})

test('parseRecentRepos validates, deduplicates, and ignores malformed storage', () => {
  assert.deepEqual(parseRecentRepos(null), [])
  assert.deepEqual(parseRecentRepos('not-json'), [])
  assert.deepEqual(parseRecentRepos('{}'), [])

  const parsed = parseRecentRepos(
    JSON.stringify([
      { path: '/repo/a/', kind: 'git', useCount: 1, lastOpenedAt: 10 },
      { path: '/repo/a', kind: 'git', useCount: 2, lastOpenedAt: 20, pinned: true },
      { path: '/repo/b', kind: 'invalid', useCount: 1, lastOpenedAt: 30 },
      { path: '/repo/c', kind: 'svn', useCount: 3, lastOpenedAt: 15 },
      null
    ])
  )
  assert.deepEqual(parsed, [
    { path: '/repo/a', kind: 'git', pinned: true, useCount: 3, lastOpenedAt: 20 },
    { path: '/repo/c', kind: 'svn', useCount: 3, lastOpenedAt: 15 }
  ])
})

test('recordRecentRepo increments count, updates order, and preserves pinned entries on cap', () => {
  let items = []
  items = recordRecentRepo(items, { path: '/repo/pinned', kind: 'svn', now: 1 })
  items = togglePinRecentRepo(items, '/repo/pinned')

  for (let i = 1; i <= MAX_RECENT_VC_REPOS + 3; i++) {
    items = recordRecentRepo(items, { path: `/repo/p${i}`, kind: 'git', now: i + 10 })
  }

  assert.equal(items.length, MAX_RECENT_VC_REPOS)
  assert.equal(items[0].path, '/repo/pinned')
  assert.equal(items[0].pinned, true)
  assert.equal(items[1].path, `/repo/p${MAX_RECENT_VC_REPOS + 3}`)

  items = recordRecentRepo(items, { path: '/repo/pinned/', kind: 'svn', now: 999 })
  assert.equal(items[0].useCount, 2)
  assert.equal(items[0].lastOpenedAt, 999)

  items = togglePinRecentRepo(items, '/repo/pinned')
  assert.equal(items[0].pinned, undefined)

  items = removeRecentRepo(items, '/repo/pinned')
  assert.equal(
    items.some((item) => item.path === '/repo/pinned'),
    false
  )
})
