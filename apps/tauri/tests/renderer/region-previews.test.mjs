import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import test from 'node:test'

test('the region gallery indexes both clients in every theme and button shape', () => {
  const gallery = new URL('../../../../docs/quality/region-previews/', import.meta.url)
  const html = readFileSync(new URL('index.html', gallery), 'utf8')
  const ids = Array.from(html.matchAll(/data-preview-id="([^"]+)"/g), ([, id]) => id).sort()
  assert.equal(new Set(ids).size, ids.length)
  assert.ok(html.includes(`${ids.length} 个场景`))

  for (const [prefix, fixture] of [
    ['profile-', 'editor'],
    ['auth-', 'auth'],
    ['ssh-login', 'login'],
    ['home-keys-', 'key'],
    ['home-proxy-', 'proxy']
  ]) {
    const url = new URL(`../../../gpui/src/visual/${fixture}_regions.json`, import.meta.url)
    assert.deepEqual(
      ids.filter((id) => id.startsWith(prefix)),
      JSON.parse(readFileSync(url, 'utf8')).scenes.sort()
    )
  }
  const versions = new URL('../../../gpui/src/visual/version_regions.json', import.meta.url)
  assert.deepEqual(
    ids.filter((id) => id.startsWith('version-')),
    Object.keys(JSON.parse(readFileSync(versions, 'utf8'))).sort()
  )

  assert.deepEqual(
    ids.filter((id) => id.startsWith('connection-import')),
    ['', '-busy', '-create', '-invalid', '-narrow', '-none', '-overwrite', '-scroll'].map(
      (suffix) => 'connection-import' + suffix
    )
  )

  const managerStates = [
    'drawer',
    'new',
    'folder',
    'rename',
    'expanded',
    'hover',
    'menu',
    'delete',
    'failure',
    'deleting',
    'sort',
    'sorted',
    'search',
    'empty'
  ]
  for (const manager of ['connection', 'command']) {
    const prefix = `manage-${manager}-`
    assert.deepEqual(
      ids.filter((id) => id.startsWith(prefix)),
      managerStates.map((state) => prefix + state).sort()
    )
  }

  const transfers = new URL('../../../gpui/src/visual/transfer_regions.json', import.meta.url)
  const groups = JSON.parse(readFileSync(transfers, 'utf8'))
  assert.deepEqual(
    ids.filter((id) => id.startsWith('tasks-')),
    [...Object.keys(groups), 'mcp', 'cli'].map((name) => 'tasks-' + name).sort()
  )
  for (const [name, tasks] of Object.entries(groups)) {
    const rows = typeof tasks === 'string' ? groups[tasks] : tasks
    assert.ok(Array.isArray(rows) && rows.length > 0, name)
  }

  for (const theme of ['dark', 'light', 'dark-classic', 'light-classic']) {
    for (const client of ['', 'gpui/']) {
      const dir = new URL(client + theme + '/', gallery)
      const files = readdirSync(dir)
        .filter((name) => name.endsWith('.png'))
        .sort()
      // GPUI opens the live control collection through its proxy-profile thumbnail.
      const scenes = ids.filter((id) => !client || id !== 'form-control-radius')
      assert.deepEqual(files, scenes.map((id) => id + '.png').sort(), dir.pathname)
    }
  }
})
