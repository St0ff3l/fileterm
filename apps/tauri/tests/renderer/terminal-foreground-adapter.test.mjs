import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const exports = {}
vm.runInNewContext(
  ts.transpileModule(
    readFileSync(new URL('../../src/renderer/xterm-adapters/terminal-foreground-adapter.ts', import.meta.url), 'utf8'),
    {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }
  ).outputText,
  { exports, Uint32Array, queueMicrotask, require: () => ({ trackRendererWork: (_phase, work) => work }) }
)

function fixture(viewportY = 0, lines) {
  const handlers = new Map()
  let reads = 0
  const ranges = []
  const data = new Uint32Array([65, 0x03ffffff, 0])
  const subscribe = (event) => (callback) => {
    handlers.set(event, callback)
    return { dispose: () => handlers.delete(event) }
  }
  const buffer = {
    viewportY,
    length: viewportY + (lines?.length ?? 1),
    getLine: (index) => {
      reads++
      return { length: 1, _line: { _data: lines ? lines[index - viewportY] : data } }
    }
  }
  const adapter = exports.registerTerminalForegroundAdapter({
    rows: lines?.length ?? 1,
    buffer: { active: buffer, onBufferChange: subscribe('buffer') },
    onWriteParsed: subscribe('parsed'),
    onScroll: subscribe('scroll'),
    onResize: subscribe('resize'),
    refresh: (start, end) => ranges.push([start, end])
  })
  return { adapter, handlers, data, reads: () => reads, refreshes: () => ranges.length, ranges }
}

test('foreground updates refresh only the affected viewport range after scrolling', () => {
  const lines = [0, 0x03ffffff, 0, 0x03ffffff, 0].map((fg) => new Uint32Array([65, fg, 0]))
  const f = fixture(120, lines)
  f.handlers.get('parsed')()
  f.handlers.get('parsed')()
  lines[2][1] = 0x03ffffff
  f.handlers.get('parsed')()
  assert.deepEqual(f.ranges, [
    [1, 3],
    [2, 2]
  ])
  f.adapter.dispose()
})

test('a parsed batch supersedes its scroll scans without waiting for animation frames', async () => {
  const f = fixture()
  for (let index = 0; index < 1000; index++) f.handlers.get('scroll')()
  assert.equal(f.reads(), 0)
  f.handlers.get('parsed')()
  assert.equal(f.data[1], 0)
  await Promise.resolve()
  assert.equal(f.reads(), 1)
  assert.equal(f.refreshes(), 1)
  f.adapter.dispose()
})

test('scroll, resize and buffer changes coalesce, and disposal cancels pending scans', async () => {
  const f = fixture()
  for (const event of ['scroll', 'resize', 'buffer']) f.handlers.get(event)()
  await Promise.resolve()
  assert.equal(f.reads(), 1)
  assert.equal(f.data[1], 0)
  f.handlers.get('scroll')()
  f.adapter.dispose()
  await Promise.resolve()
  assert.equal(f.reads(), 1)
  assert.equal(f.handlers.size, 0)
})
