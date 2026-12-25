import assert from 'node:assert/strict'
import test from 'node:test'
import { installLinuxRendererPulse } from '../../src/renderer/lib/linux-renderer-pulse.ts'

test('Linux pulses distinguish a stalled animation frame and pause while hidden', (t) => {
  const calls = []
  const frames = new Map()
  let tick
  let nextFrame = 0
  const page = new EventTarget()
  const doc = new EventTarget()
  const previous = { window: globalThis.window, document: globalThis.document }
  t.after(() => {
    Object.assign(globalThis, previous)
  })
  globalThis.document = doc
  globalThis.window = Object.assign(page, {
    requestAnimationFrame(callback) {
      frames.set(++nextFrame, callback)
      return nextFrame
    },
    cancelAnimationFrame: (id) => frames.delete(id),
    setInterval(callback, ms) {
      assert.equal(ms, 2000)
      tick = callback
      return 1
    },
    clearInterval: () => {
      tick = undefined
    }
  })
  const dispose = installLinuxRendererPulse((activity) => calls.push(activity))
  tick()
  tick()
  assert.equal(frames.size, 1)
  frames.get(1)()
  frames.delete(1)
  tick()
  assert.deepEqual(calls, ['pulse', 'frame-pending', 'frame-pending', 'pulse'])
  doc.hidden = true
  doc.dispatchEvent(new Event('visibilitychange'))
  tick()
  assert.equal(frames.size, 0)
  assert.deepEqual(calls.slice(4), ['hidden'])
  doc.hidden = false
  doc.dispatchEvent(new Event('visibilitychange'))
  assert.equal(calls.at(-1), 'pulse')
  dispose()
  assert.equal(frames.size, 0)
  assert.equal(tick, undefined)
  const count = calls.length
  doc.dispatchEvent(new Event('visibilitychange'))
  page.dispatchEvent(new Event('pagehide'))
  assert.equal(calls.length, count)
})
