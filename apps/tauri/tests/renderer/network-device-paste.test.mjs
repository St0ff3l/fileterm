import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const source = readFileSync(
  new URL('../../src/renderer/features/terminal/use-network-device-paste.ts', import.meta.url),
  'utf8'
)
let now = 0
const exports = {}
vm.runInNewContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText, {
  exports,
  performance: { now: () => now },
  require: () => ({})
})
const { deviceReply, splitTerminalPaste, sendTerminalPasteLines } = exports

test('line paste preserves blank lines and does not add a final Enter', async () => {
  const events = []
  const text = 'first\r\n\r\n中文\rlast'
  assert.deepEqual(Array.from(splitTerminalPaste(text)), ['first\r', '\r', '中文\r', 'last'])
  assert.deepEqual(Array.from(splitTerminalPaste('first\n')), ['first\r'])
  await sendTerminalPasteLines(
    text,
    async (line) => events.push(line),
    () => true,
    async () => events.push('wait')
  )
  assert.deepEqual(events, ['first\r', 'wait', '\r', 'wait', '中文\r', 'wait', 'last'])
})

test('line paste cannot send remaining lines after a failed write or a session change during the delay', async () => {
  const sent = []
  await assert.rejects(
    sendTerminalPasteLines(
      'first\nsecond',
      async (line) => {
        sent.push(line)
        throw new Error('write failed')
      },
      () => true
    ),
    /write failed/
  )
  assert.deepEqual(sent, ['first\r'])

  let current = true
  sent.length = 0
  await sendTerminalPasteLines(
    'first\nsecond',
    async (line) => sent.push(line),
    () => current,
    async () => {
      current = false
    }
  )
  assert.deepEqual(sent, ['first\r'])
})

test('device prompt recognizer handles IOS, VRP and Comware views without treating replies as prompts', () => {
  for (const prompt of ['SW-1>', 'SW-1#', 'SW-1(config-if)#', '<SW-1>', '[~SW-1]', '[*SW-1]']) {
    assert.equal(deviceReply(prompt).prompt, 'SW-1')
  }
  for (const output of ['[OK]', 'Interface up >', 'SW-1#show', 'SW-1#\r\nstill working']) {
    assert.equal(deviceReply(output).prompt, '')
  }
})

function pasteFixture(chunks) {
  const lines = []
  let observe
  let disposed = false
  const run = sendTerminalPasteLines(
    'first\r\nsecond',
    async (line) => {
      lines.push(line)
      if (lines.length === 1) observe('first\r\n')
    },
    () => true,
    async () => {
      now += 250
      if (chunks.length) observe(chunks.shift())
    },
    {
      prompt: 'SW-1',
      subscribe(listener) {
        observe = listener
        return () => {
          disposed = true
        }
      }
    }
  )
  return { lines, run, disposed: () => disposed }
}

test('prompt mode waits through split ANSI, unrelated output and mode changes', async () => {
  const chunks = ['<OTHER>', 'working\r\n\x1b[3', '2m[SW-1-Gigabit', 'Ethernet0/0/1]\x1b[0m']
  const fixture = pasteFixture(chunks)
  await fixture.run
  assert.equal(chunks.length, 0)
  assert.deepEqual(fixture.lines, ['first\r', 'second'])
  assert.ok(fixture.disposed())
})

test('prompt mode stops on errors, paging, questions, skipped output or timeout', async () => {
  for (const chunks of [
    ['--Mo', 're--'],
    ['  ---- More ----'],
    ['Proceed? [Y/N]:'],
    ['[confirm]'],
    ['Password:'],
    ['% Inval', 'id input detected\r\nSW-1#'],
    ['Error: Unrecognized command\r\n<SW-1>'],
    ['[FileTerm: window display skipped 20 bytes]\r\nSW-1#'],
    ['<OTHER>'],
    []
  ]) {
    const fixture = pasteFixture(chunks)
    await assert.rejects(fixture.run, /Device prompt unavailable/)
    assert.deepEqual(fixture.lines, ['first\r'])
    assert.ok(fixture.disposed())
  }
})
