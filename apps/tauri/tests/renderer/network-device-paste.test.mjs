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
const bridge = {}
const diagnostics = []
vm.runInNewContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText, {
  exports,
  performance: { now: () => now },
  AbortController,
  window: { fileterm: bridge },
  setTimeout(resolve, delay) {
    now += delay
    resolve()
  },
  require: () => ({
    useCallback: (fn) => fn,
    useState: () => [null, () => {}],
    useRef: (current) => ({ current }),
    useEffect: () => {},
    DIAGNOSTIC_SCOPES: { devicePaste: 'terminal:device-paste' },
    writeDiagnosticLog: (...args) => diagnostics.push(args),
    t: {}
  })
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
  for (const [reason, ...chunks] of [
    ['pager', '--Mo', 're--'],
    ['pager', '  ---- More ----'],
    ['interactive', 'Proceed? [Y/N]:'],
    ['interactive', '[confirm]'],
    ['interactive', 'Password:'],
    ['cli-error', '% Inval', 'id input detected\r\nSW-1#'],
    ['cli-error', '% Too many parameters.\r\n<SW-1>'],
    ['cli-error', '% Wrong para', "meter found at '^' position.\r\n[SW-1]"],
    ['cli-error', 'Error: Unrecognized command\r\n<SW-1>'],
    ['output-gap', '[FileTerm: window display skipped 20 bytes]\r\nSW-1#'],
    ['prompt-timeout', '<OTHER>'],
    ['prompt-timeout', 'SW-1-backup#'],
    ['prompt-timeout', '<SW>'],
    ['prompt-timeout']
  ]) {
    const fixture = pasteFixture(chunks)
    assert.equal(await fixture.run, reason)
    assert.deepEqual(fixture.lines, ['first\r'])
    assert.ok(fixture.disposed())
  }
})

test('line diagnostics count acknowledged writes without recording clipboard, prompt, response or error text', async () => {
  const terminal = {
    buffer: { active: { getLine: () => ({ translateToString: () => 'private-name#' }) } },
    focus() {},
    writeln() {}
  }
  const paste = exports.useNetworkDevicePaste({
    protocol: 'ssh',
    enabled: true,
    tabId: 'tab',
    revision: 'rev',
    canSend: () => true,
    terminalRef: { current: terminal }
  })
  let observe
  bridge.onTerminalData = (listener) => {
    observe = listener
    return () => {
      observe = undefined
    }
  }
  bridge.writeTerminal = async () => {
    observe({ tabId: 'other', chunk: '--More--' })
    observe({ tabId: 'tab', chunk: 'private response\r\nPassword:' })
  }
  for (const [outcome, count] of [
    ['interactive', 1],
    ['write-failed', 0]
  ]) {
    paste.interceptPaste('private command\nsecond')
    paste.resolvePaste('lines', true)
    await new Promise(setImmediate)
    assert.equal(observe, undefined)
    assert.equal(diagnostics.length, 1)
    const [level, scope, message] = diagnostics.pop()
    assert.equal(level, 'WARN')
    assert.equal(scope, 'terminal:device-paste')
    assert.ok(message.includes('outcome=' + outcome + ' written_lines=' + count + ' elapsed_ms='))
    assert.doesNotMatch(message, /private|Password|second/)
    bridge.writeTerminal = async () => {
      throw new Error('private error')
    }
  }
})
