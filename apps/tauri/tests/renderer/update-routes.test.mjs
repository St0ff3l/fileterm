import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const source = new URL('../../src/renderer/features/settings/settings-modal/panels/update-routes.ts', import.meta.url)
const api = {}
vm.runInNewContext(
  ts.transpileModule(readFileSync(source, 'utf8'), {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
  }).outputText,
  { exports: api, URL }
)

test('adding a proxy is additive and normalizes duplicate and built-in addresses', () => {
  const first = api.addRoute({ selected: 'github', custom: [] }, ' https://A.example/proxy/ ')
  const second = api.addRoute(first, 'https://b.example/')
  assert.deepEqual([...second.custom], ['https://a.example/proxy', 'https://b.example'])
  assert.equal(second.selected, 'github')
  assert.equal(api.addRoute(second, 'https://b.example:443/'), 'duplicate')
  assert.equal(api.addRoute(second, 'https://gh-proxy.com/'), 'duplicate')
  for (const bad of [
    'http://a.example',
    'https://x@y.example',
    'https://a.example/?token=x',
    'https://localhost',
    'https://127.0.0.1',
    'https://a.example/https://github.com'
  ])
    assert.equal(api.addRoute(first, bad), 'invalid')
})
test('removing an unrelated route preserves selection, removing the active one selects auto', () => {
  const custom = ['https://a.example', 'https://b.example']
  const prefs = { selected: custom[1], custom }
  const next = api.removeRoute(prefs, custom[0])
  assert.equal(next.selected, custom[1])
  assert.deepEqual([...next.custom], [custom[1]])
  assert.equal(api.removeRoute(next, custom[1]).selected, 'auto')
  assert.equal(prefs.custom.length, 2)
})

test('only gh-proxy is preset and can be removed and restored without affecting custom routes', () => {
  const proxy = 'https://gh-proxy.com'
  const prefs = { selected: 'github', custom: [] }
  assert.deepEqual([...api.availableRoutes(prefs)], ['github', proxy])
  const added = api.addRoute(prefs, 'https://ghfast.top/')
  assert.deepEqual([...added.custom], ['https://ghfast.top'])
  const next = api.removeRoute({ ...added, selected: proxy }, proxy)
  assert.equal(next.selected, 'auto')
  const saved = JSON.parse(JSON.stringify(next))
  assert.deepEqual([...api.availableRoutes(saved)], ['github', 'https://ghfast.top'])
  assert.equal(api.removeRoute(saved, 'github'), saved)
  const restored = api.addRoute(saved, 'https://GH-PROXY.COM/')
  assert.deepEqual([...api.availableRoutes(restored)], ['github', proxy, 'https://ghfast.top'])
  assert.deepEqual([...restored.custom], [...added.custom])
  assert.equal(api.addRoute(restored, proxy), 'duplicate')
  assert.deepEqual([...api.availableRoutes(prefs)], ['github', proxy])
})
