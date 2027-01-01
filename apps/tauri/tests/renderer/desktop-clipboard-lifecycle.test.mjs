import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

function setup(active = false) {
  const effects = []
  const states = []
  const writes = []
  const pending = []
  const reads = []
  const remoteReads = []
  const sent = []
  const timer = { tick: () => {} }
  const generation = { current: 1 }
  const dependencies = {
    react: {
      useEffect: (effect) => effects.push(effect),
      useRef: (current) => ({ current }),
      useState: (initial) => [initial, (value) => states.push(value)]
    },
    '../../../bridge/tauri-api': {
      getDesktopClipboardState: () => new Promise((resolve) => pending.push(resolve)),
      readDesktopClipboard: () => new Promise((resolve) => remoteReads.push(resolve))
    },
    '../../i18n': { t: {} },
    '../../lib/app-events': { APP_EVENT: {}, onAppEvent: () => () => {} }
  }
  const exports = {}
  const source = readFileSync(
    new URL('../../src/renderer/features/workspace/use-desktop-clipboard.ts', import.meta.url),
    'utf8'
  )
  vm.runInNewContext(
    ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports,
      TextEncoder,
      require: (name) => dependencies[name],
      window: {
        fileterm: {
          writeClipboardText: async (text) => writes.push(text),
          readClipboardText: () => new Promise((resolve) => reads.push(resolve))
        },
        addEventListener: () => {},
        removeEventListener: () => {},
        setInterval: (tick) => {
          timer.tick = tick
          return 1
        },
        clearInterval: () => {}
      }
    }
  )
  const control = exports.useDesktopClipboard({
    tabId: 'tab',
    isRdp: true,
    active,
    ready: true,
    connected: true,
    readOnly: false,
    syncClipboard: true,
    generation,
    canvas: { current: null },
    send: (input) => {
      sent.push(input)
      return true
    },
    action: async (run) => run(),
    onToast: () => {}
  })
  return { effects, states, writes, pending, generation, timer, reads, sent, remoteReads, control }
}

test('a background clipboard response cannot update state or the system clipboard after cleanup', async () => {
  const { effects, states, writes, pending } = setup()
  const cleanup = effects[0]()
  cleanup?.()
  pending[0]({ version: 1, text: 'old session' })
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(states.length, 0)
  assert.deepEqual(writes, [])
})

test('a response from a replaced desktop generation is ignored', async () => {
  const { effects, states, writes, pending, generation } = setup()
  effects[0]()
  generation.current = 2
  pending[0]({ version: 1, text: 'old generation' })
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(states.length, 0)
  assert.deepEqual(writes, [])
})

test('overlapping clipboard polls cannot replace a newer result with an older one', async () => {
  const { effects, states, writes, pending, timer } = setup(true)
  effects[0]()
  timer.tick()
  pending[1]({ version: 2, text: 'new' })
  await new Promise((resolve) => setImmediate(resolve))
  pending[0]({ version: 1, text: 'old' })
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(states.length, 1)
  assert.equal(states[0].text, 'new')
  assert.deepEqual(writes, ['new'])
})

test('slow clipboard responses still update while a later poll is pending', async () => {
  const { effects, states, writes, pending, timer } = setup(true)
  effects[0]()
  timer.tick()
  pending[0]({ version: 1, text: 'slow' })
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(states.length, 1)
  assert.deepEqual(writes, ['slow'])
})

test('a delayed local clipboard read cannot be sent after the session loses focus', async () => {
  const { effects, reads, sent } = setup(true)
  const cleanup = effects[1]()
  cleanup()
  reads[0]('local text')
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(sent.length, 0)
})

test('a local clipboard read is discarded when the desktop generation changes', async () => {
  const { effects, reads, sent, generation } = setup(true)
  effects[1]()
  generation.current = 2
  reads[0]('local text')
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(sent.length, 0)
})

test('a current local clipboard read is sent once', async () => {
  const { effects, reads, sent } = setup(true)
  effects[1]()
  reads[0]('local text')
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(sent.length, 1)
  assert.equal(sent[0].text, 'local text')
})

test('manual clipboard push does not send after a desktop generation change', async () => {
  const { control, generation, reads, sent } = setup(true)
  control.pushClipboard()
  generation.current = 2
  reads[0]('local text')
  await new Promise((resolve) => setImmediate(resolve))
  assert.equal(sent.length, 0)
})

test('manual clipboard receive does not write after a desktop generation change', async () => {
  const { control, generation, remoteReads, writes } = setup(true)
  control.receiveClipboard()
  generation.current = 2
  remoteReads[0]('remote text')
  await new Promise((resolve) => setImmediate(resolve))
  assert.deepEqual(writes, [])
})

test('manual clipboard operations discard results after the component unmounts', async () => {
  const { effects, control, remoteReads, writes } = setup(true)
  const unmount = effects[3]()
  control.receiveClipboard()
  unmount()
  remoteReads[0]('remote text')
  await new Promise((resolve) => setImmediate(resolve))
  assert.deepEqual(writes, [])
})
