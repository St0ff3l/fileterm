import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const source = readFileSync(
  new URL('../../src/renderer/features/terminal/use-network-device-paste.ts', import.meta.url),
  'utf8'
)
const exports = {}
vm.runInNewContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText, {
  exports,
  require: () => ({})
})
const { splitTerminalPaste, sendTerminalPasteLines } = exports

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
