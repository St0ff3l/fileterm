import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

test('only a focused RDP canvas owns native capture, and a stale release cannot turn off a later capture', async () => {
  const calls = []
  const canvas = new EventTarget()
  const window = new EventTarget()
  const document = { activeElement: null, hasFocus: () => true }
  const exports = {}
  let unmount
  let releases = 0
  const source = readFileSync(
    new URL('../../src/renderer/features/workspace/use-rdp-keyboard-capture.ts', import.meta.url),
    'utf8'
  )
  vm.runInNewContext(
    ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports,
      window,
      document,
      require: (name) =>
        name === 'react'
          ? {
              useRef: (current) => ({ current }),
              useEffect: (effect) => {
                unmount = effect()
              }
            }
          : {
              setRdpKeyboardCapture: async (_tab, _generation, capture, _mapping, released) => {
                calls.push({ capture, released })
              }
            }
    }
  )

  exports.useRdpKeyboardCapture({
    enabled: true,
    tabId: 'rdp',
    generation: 1,
    canvas: { current: canvas },
    mapWinToCtrl: false,
    releaseInput() {},
    onRelease: () => releases++,
    onError: assert.fail
  })
  await new Promise(setImmediate)
  assert.deepEqual(calls, [])

  document.activeElement = canvas
  canvas.dispatchEvent(new Event('focus'))
  await new Promise(setImmediate)
  window.dispatchEvent(new Event('blur'))
  window.dispatchEvent(new Event('focus'))
  await new Promise(setImmediate)
  assert.deepEqual(
    calls.map(({ capture }) => capture),
    [true, false, true]
  )

  calls[0].released(false)
  assert.equal(releases, 0)
  calls[2].released(false)
  assert.equal(releases, 1)

  unmount()
  await new Promise(setImmediate)
  assert.deepEqual(
    calls.map(({ capture }) => capture),
    [true, false, true, false]
  )
})
