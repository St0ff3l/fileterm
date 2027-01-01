import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

function setup() {
  const refs = []
  const effects = []
  let cursor = 0
  let effectCursor = 0
  let timerId = 0
  const timers = new Map()
  const pending = []
  const dependencies = {
    react: {
      useRef(value) {
        const index = cursor++
        return (refs[index] ??= { current: value })
      },
      useEffect(effect, deps) {
        const index = effectCursor++
        const previous = effects[index]
        if (previous && deps.every((value, i) => Object.is(value, previous.deps[i]))) return
        previous?.cleanup?.()
        effects[index] = { deps, cleanup: effect() }
      }
    },
    './working-copy-sync': { nextAutoRefreshDelayMs: () => 3000 }
  }
  const exports = {}
  const source = readFileSync(
    new URL('../../src/renderer/features/version-control/use-working-copy-auto-refresh.ts', import.meta.url),
    'utf8'
  )
  vm.runInNewContext(
    ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports,
      require: (name) => dependencies[name],
      performance: { now: () => 1000 },
      window: {
        setTimeout: (fn) => {
          const id = ++timerId
          timers.set(id, fn)
          return id
        },
        clearTimeout: (id) => timers.delete(id),
        addEventListener() {},
        removeEventListener() {}
      },
      document: { hidden: false, addEventListener() {}, removeEventListener() {} }
    }
  )
  const onSync = () => new Promise((resolve) => pending.push(resolve))
  const render = (enabled) => {
    cursor = 0
    effectCursor = 0
    exports.useWorkingCopyAutoRefresh({
      enabled,
      ready: true,
      busy: false,
      paused: false,
      remote: false,
      git: true,
      onSync
    })
  }
  const tick = () => {
    const [id, fn] = timers.entries().next().value
    timers.delete(id)
    fn()
  }
  return { render, tick, timers, pending }
}

test('reactivating a page while an old refresh is pending keeps polling scheduled', async () => {
  const { render, tick, timers, pending } = setup()
  render(true)
  tick()
  assert.equal(pending.length, 1)
  render(false)
  render(true)
  pending[0](true)
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(timers.size, 1)
  tick()
  assert.equal(pending.length, 2)
})

test('polling retries if the previous request outlasts the next timer', async () => {
  const { render, tick, timers, pending } = setup()
  render(true)
  tick()
  render(false)
  render(true)
  tick()
  assert.equal(pending.length, 1)
  assert.equal(timers.size, 1)
  pending[0](true)
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(timers.size, 1)
  tick()
  assert.equal(pending.length, 2)
})

test('deactivating during a refresh leaves no timer when the old request completes', async () => {
  const { render, tick, timers, pending } = setup()
  render(true)
  tick()
  render(false)
  pending[0](true)
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(timers.size, 0)
})
