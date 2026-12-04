import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

test('manager sort notifies matching subscribers in the same window and across windows', () => {
  const exports = {}
  const window = new EventTarget()
  const storage = new Map()
  const notifications = []
  const cleanups = []
  const source = readFileSync(new URL('../../src/renderer/hooks/use-manager-sort.ts', import.meta.url), 'utf8')
  vm.runInNewContext(
    ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports,
      window,
      CustomEvent,
      localStorage: { getItem: (key) => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, value) },
      require(name) {
        if (name === '../i18n') return { t: { managerSort: 'Sort by' } }
        return {
          useCallback: (callback) => callback,
          useSyncExternalStore(subscribe, snapshot) {
            const subscriber = cleanups.length
            cleanups.push(subscribe(() => notifications.push([subscriber, snapshot()])))
            return snapshot()
          }
        }
      }
    }
  )
  const bind = (key) => exports.useManagerSort(key, 'Manual', [['name', 'Name']])
  const manager = bind('connection-sort')
  bind('connection-sort')
  bind('key-sort')

  manager.headerProps.onChange('name-asc')
  assert.deepEqual(notifications.splice(0), [
    [0, 'name-asc'],
    [1, 'name-asc']
  ])

  storage.set('connection-sort', 'name-desc')
  window.dispatchEvent(Object.assign(new Event('storage'), { key: 'connection-sort' }))
  assert.deepEqual(notifications, [
    [0, 'name-desc'],
    [1, 'name-desc']
  ])

  cleanups.forEach((cleanup) => cleanup())
})
