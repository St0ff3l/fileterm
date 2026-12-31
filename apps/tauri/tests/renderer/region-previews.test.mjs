import assert from 'node:assert/strict'
import { readFileSync, readdirSync } from 'node:fs'
import test from 'node:test'

test('the region gallery indexes both clients in every theme and button shape', () => {
  const gallery = new URL('../../../../docs/quality/region-previews/', import.meta.url)
  const html = readFileSync(new URL('index.html', gallery), 'utf8')
  const ids = Array.from(html.matchAll(/data-preview-id="([^"]+)"/g), ([, id]) => id).sort()
  assert.equal(new Set(ids).size, ids.length)
  assert.ok(html.includes(`${ids.length} 个场景`))

  const versions = new URL('../../../gpui/src/visual/version_regions.json', import.meta.url)
  assert.deepEqual(
    ids.filter((id) => id.startsWith('version-')),
    Object.keys(JSON.parse(readFileSync(versions, 'utf8'))).sort()
  )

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
