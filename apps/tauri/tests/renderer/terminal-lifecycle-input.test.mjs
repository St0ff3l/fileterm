import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

function fixture() {
  const storage = new Map()
  const window = {
    fileterm: { platform: 'linux' },
    localStorage: { getItem: (key) => storage.get(key) ?? null, setItem: (key, value) => storage.set(key, value) }
  }
  function load(file, dependencies = {}) {
    const exports = {}
    const source = readFileSync(new URL('../../src/renderer/' + file + '.ts', import.meta.url), 'utf8')
    vm.runInNewContext(
      ts.transpileModule(source.replaceAll('import.meta.env.DEV', 'false'), {
        compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
      }).outputText,
      {
        exports,
        window,
        Element: class {},
        document: { body: { getAttribute: () => null } },
        performance: { now: () => 100 },
        console,
        require: (name) => dependencies[name]
      }
    )
    return exports
  }
  const work = load('lib/renderer-work-log')
  const calls = []
  const written = []
  const inputModes = []
  let receive
  let key
  const ref = (current) => ({ current })
  const runtime = {
    completionControllerRef: ref(null),
    terminal: {
      attachCustomKeyEventHandler(handler) {
        key = handler
      },
      onData(listener) {
        receive = listener
        return {
          dispose: () => {
            receive = undefined
          }
        }
      }
    },
    isActiveRef: ref(true),
    connectedRef: ref(true),
    connectingRef: ref(false),
    replayingTranscriptRef: ref(false),
    serialTransferBusyRef: ref(false),
    tabIdRef: ref('tab'),
    findOpenRef: ref(false),
    canClosePaneRef: ref(true),
    openFind: () => calls.push('find'),
    runCopy: () => calls.push('copy'),
    runPaste: () => calls.push('paste'),
    runSplitPane: (direction) => calls.push(direction),
    runClosePane: () => calls.push('pane'),
    runCloseTab: () => calls.push('tab'),
    applyTerminalZoom: (operation) => calls.push(operation),
    clearEphemeralHighlight: () => calls.push('highlight'),
    setContextMenu: () => {
      if (runtime.failUiUpdate) throw new Error('React update failure')
      calls.push('menu')
    },
    writeTerminalInput: (data, _onFailure, ime) => {
      written.push(data)
      inputModes.push(ime)
    },
    requestReconnect: () => calls.push('reconnect')
  }
  const compatibility = {
    handleKeyEvent: () => null,
    markDataEmitted: () => calls.push('mark-input'),
    filterCompositionData: (data) => {
      calls.push('filter-input')
      return data
    },
    isCommittedImeData: () => false,
    dispose() {}
  }
  const shortcuts = load('app/keyboard-shortcuts')
  const handlers = load('components/terminal-lifecycle-input', {
    '../app/keyboard-shortcuts': shortcuts,
    '../lib/renderer-work-log': work,
    '../xterm-adapters/terminal-responses': load('xterm-adapters/terminal-responses'),
    '../xterm-adapters/terminal-input-compat': { createTerminalInputCompatibility: () => compatibility },
    './terminal-view-utils': load('components/terminal-view-utils')
  }).registerTerminalInputHandlers(runtime)
  return {
    runtime,
    compatibility,
    calls,
    written,
    inputModes,
    handlers,
    work,
    shortcuts,
    key,
    emit: (data) => receive(data)
  }
}

test('custom terminal keys update live, consume handled events once and preserve shell input', () => {
  const f = fixture()
  const press = (key, extra = {}) => {
    const event = {
      key,
      code: 'Key' + key,
      ctrlKey: true,
      shiftKey: true,
      type: 'keydown',
      preventDefault() {
        this.defaultPrevented = true
      },
      stopPropagation() {
        this.stopped = true
      },
      ...extra
    }
    const pass = f.key(event)
    assert.equal(Boolean(event.defaultPrevented), !pass)
    assert.equal(Boolean(event.stopped), !pass)
    return pass
  }
  for (const key of ['C', 'V', 'W', 'F']) assert.equal(press(key, { shiftKey: false }), true)
  for (const [action, key] of Object.entries({
    copy: 'G',
    paste: 'H',
    find: 'J',
    splitVertical: 'K',
    splitHorizontal: 'L',
    zoomIn: 'M',
    zoomOut: 'N',
    zoomReset: 'O',
    close: 'P'
  })) {
    assert.equal(f.shortcuts.saveShortcut(action, 'Ctrl+Shift+' + key), null)
    assert.equal(press(key), false)
  }
  assert.equal(press('C'), true)
  assert.equal(press('W'), true)
  assert.equal(press('P', { repeat: true }), false)
  f.runtime.canClosePaneRef.current = false
  assert.equal(press('P'), false)
  assert.equal(f.shortcuts.saveShortcut('find', ''), null)
  assert.equal(press('J'), true)
  assert.deepEqual(f.calls, ['copy', 'paste', 'find', 'row', 'column', 'in', 'out', 'reset', 'pane', 'tab'])
  f.handlers.dispose()
})

test('only committed IME data is tagged for SSH input compatibility', () => {
  const f = fixture()
  f.compatibility.isCommittedImeData = (data) => data === '中文'
  f.emit('a')
  f.emit('中文')
  f.emit('\x1b[A')
  assert.deepEqual(f.written, ['a', '中文', '\x1b[A'])
  assert.deepEqual(f.inputModes, [undefined, true, undefined])
  f.handlers.dispose()
})

test('parser query replies bypass React setters and IME filters, including in background terminals', () => {
  const f = fixture()
  f.runtime.failUiUpdate = true
  f.compatibility.filterCompositionData = () => null
  const replies = ['\x1b[12;34R', '\x1b[?1;2c', '\x1b]11;rgb:0000/0000/0000\x07', '\x1bP1$r0m\x1b\\']
  replies.forEach(f.emit)
  f.runtime.isActiveRef.current = false
  replies.forEach(f.emit)
  assert.deepEqual(f.written, [...replies, ...replies])
  assert.deepEqual(f.calls, [])
  assert.equal(f.work.getRendererWorkSnapshot().phases['terminal-input'].calls, replies.length * 2)
  f.handlers.dispose()
})

test('ordinary keyboard data and focus reports keep their existing UI and active-tab rules', () => {
  const f = fixture()
  f.emit('\x1b[A')
  assert.deepEqual(f.calls, ['mark-input', 'filter-input', 'highlight', 'menu'])
  f.calls.length = 0
  f.emit('\x1b[I')
  assert.deepEqual(f.calls, ['mark-input', 'filter-input'])
  f.runtime.isActiveRef.current = false
  f.emit('private user input')
  assert.deepEqual(f.written, ['\x1b[A', '\x1b[I'])
  f.handlers.dispose()
})

test('query replies respect serial ownership, disconnection and replay, with startup ConPTY replies preserved', () => {
  const f = fixture()
  const reply = '\x1b[12;34R'
  f.runtime.serialTransferBusyRef.current = true
  f.emit(reply)
  f.runtime.serialTransferBusyRef.current = false
  f.runtime.connectedRef.current = false
  f.emit(reply)
  f.runtime.connectedRef.current = true
  f.runtime.replayingTranscriptRef.current = true
  f.emit(reply)
  assert.deepEqual(f.written, [])
  f.runtime.connectedRef.current = false
  f.runtime.connectingRef.current = true
  f.emit(reply)
  assert.deepEqual(f.written, [reply], 'the initial connecting PTY query must still be answered')
  f.handlers.dispose()
})

test('an input callback failure retains its named phase without retaining terminal input', () => {
  const f = fixture()
  f.runtime.failUiUpdate = true
  assert.throws(() => f.emit('private input'), /React update failure/)
  const snapshot = f.work.getRendererWorkSnapshot()
  assert.equal(snapshot.recentFailures[0].phase, 'terminal-input')
  assert.ok(!JSON.stringify(snapshot).includes('private'))
  f.handlers.dispose()
})
