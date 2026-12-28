import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

function load(path, globals = {}) {
  const exports = {}
  vm.runInNewContext(
    ts.transpileModule(readFileSync(new URL(path, import.meta.url), 'utf8'), {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    { exports, ...globals }
  )
  return exports
}

const tabs = [
  { key: 'home:start', kind: 'local', id: 'start', tabKind: 'home' },
  { key: 'session:nas', kind: 'session', tab: { id: 'nas' } },
  { key: 'home:files', kind: 'local', id: 'files', tabKind: 'transfers' }
]

function fixture(platform, entries = tabs, activeKey = entries[0]?.key, storage = new Map()) {
  const listeners = []
  const activated = []
  const state = { modal: false, backdrop: false, remoteCanvasFocused: false, remoteInputs: 0 }
  let cleanup
  const window = {
    localStorage: {
      getItem: (key) => storage.get(key) ?? null,
      setItem: (key, value) => storage.set(key, value),
      removeItem: (key) => storage.delete(key)
    },
    fileterm: { platform },
    addEventListener(type, handler, capture) {
      listeners.push({ type, handler, capture })
    },
    removeEventListener(type, handler, capture) {
      const index = listeners.findIndex(
        (entry) => entry.type === type && entry.handler === handler && entry.capture === capture
      )
      if (index >= 0) listeners.splice(index, 1)
    }
  }
  const shortcuts = load('../../src/renderer/app/keyboard-shortcuts.ts', { window })
  const { useWorkspaceTabShortcuts } = load('../../src/renderer/features/layout/use-workspace-tab-shortcuts.ts', {
    window,
    document: {
      querySelector: (selector) =>
        (selector.includes('aria-modal') && state.modal) ||
        (selector.includes('.modal-backdrop') && state.backdrop) ||
        (selector.endsWith('canvas:focus') && state.remoteCanvasFocused)
          ? {}
          : null
    },
    require: (name) =>
      name === '../../app/keyboard-shortcuts'
        ? shortcuts
        : {
            useEffect: (effect) => {
              cleanup = effect()
            }
          }
  })
  useWorkspaceTabShortcuts({
    tabs: entries,
    activeKey,
    onAddTab: () => activated.push('new'),
    onClose: () => activated.push('close'),
    onQuit: () => activated.push('quit'),
    onActivateHome: (id) => activated.push(`home:${id}`),
    onActivateSession: (id) => activated.push(`session:${id}`)
  })
  const fire = (key, options = {}) => {
    const event = {
      key,
      ctrlKey: false,
      metaKey: false,
      altKey: false,
      shiftKey: false,
      isComposing: false,
      defaultPrevented: false,
      repeat: false,
      type: 'keydown',
      propagationStopped: false,
      preventDefault() {
        this.defaultPrevented = true
      },
      stopPropagation() {
        this.propagationStopped = true
      },
      ...options
    }
    for (const { type, handler, capture } of listeners) {
      if (type === event.type && capture) handler(event)
    }
    if (!event.propagationStopped) state.remoteInputs++
    return event
  }
  return { fire, activated, state, window, shortcuts, cleanup: () => cleanup?.(), listeners }
}

test('Ctrl+Tab cycles in displayed order on every platform, wraps and never reaches xterm', () => {
  for (const platform of ['darwin', 'win32', 'linux']) {
    const { fire, activated, state } = fixture(platform)
    for (let i = 0; i < 3; i++) {
      assert.equal(fire('Tab', { ctrlKey: true, repeat: i > 0 }).defaultPrevented, true)
    }
    fire('Tab', { ctrlKey: true, shiftKey: true })
    assert.deepEqual(activated, ['session:nas', 'home:files', 'home:start', 'home:files'])
    assert.equal(state.remoteInputs, 0)
  }
})

test('Chrome platform aliases only match the intended modifiers', () => {
  for (const platform of ['win32', 'linux']) {
    const { fire, activated } = fixture(platform)
    fire('PageUp', { ctrlKey: true })
    fire('PageDown', { ctrlKey: true })
    assert.deepEqual(activated, ['home:files', 'home:start'])
    assert.equal(fire('ArrowRight', { metaKey: true, altKey: true }).defaultPrevented, false)
  }
  const { fire, activated } = fixture('darwin')
  fire('ArrowLeft', { metaKey: true, altKey: true })
  fire('ArrowRight', { metaKey: true, altKey: true })
  assert.deepEqual(activated, ['home:files', 'home:start'])
  assert.equal(fire('PageDown', { ctrlKey: true }).defaultPrevented, false)
})

test('number selection uses platform modifiers and only the supplied visible tab group', () => {
  for (const platform of ['darwin', 'win32', 'linux']) {
    const { fire, activated } = fixture(platform, [tabs[1], tabs[0], tabs[2]], tabs[1].key)
    const modifier =
      platform === 'darwin' ? { metaKey: true } : platform === 'win32' ? { altKey: true } : { ctrlKey: true }
    fire('2', modifier)
    fire('9', modifier)
    fire('1', modifier)
    assert.equal(fire('8', modifier).defaultPrevented, true)
    assert.deepEqual(activated, ['home:start', 'home:files', 'session:nas'])
    assert.equal(fire('0', modifier).defaultPrevented, false)
    if (platform === 'win32') assert.equal(fire('2', { ctrlKey: true }).defaultPrevented, false)
    assert.equal(fire('2', platform === 'darwin' ? { ctrlKey: true } : { metaKey: true }).defaultPrevented, false)
  }
})

test('terminal, OS and extended modifier combinations retain their existing owners', () => {
  for (const platform of ['darwin', 'win32', 'linux']) {
    const { fire, activated } = fixture(platform)
    for (const [key, modifiers] of [
      ['Tab', {}],
      ['Tab', { altKey: true }],
      ['Tab', { metaKey: true }],
      ['Tab', { ctrlKey: true, altKey: true }],
      ['Tab', { ctrlKey: true, metaKey: true }],
      ['w', { ctrlKey: true }],
      ['d', { metaKey: true }],
      ['+', { ctrlKey: true, shiftKey: true }],
      ['PageDown', { ctrlKey: true, shiftKey: true }],
      ['1', { ctrlKey: true, altKey: true }]
    ]) {
      assert.equal(fire(key, modifiers).defaultPrevented, false)
    }
    assert.deepEqual(activated, [])
  }
})

test('modal and lock dialogs, composition and already handled events block tab switching', () => {
  const { fire, activated, state } = fixture('darwin')
  state.modal = true
  fire('Tab', { ctrlKey: true })
  state.modal = false
  fire('Tab', { ctrlKey: true, isComposing: true })
  fire('Tab', { ctrlKey: true, defaultPrevented: true })
  assert.deepEqual(activated, [])
})

test('focused RDP capture takes priority over Windows tab shortcuts', () => {
  const { fire, activated, state } = fixture('win32')
  state.remoteCanvasFocused = true
  assert.equal(fire('2', { altKey: true }).defaultPrevented, false)
  assert.deepEqual(activated, [])
  state.remoteCanvasFocused = false
  assert.equal(fire('2', { altKey: true }).defaultPrevented, true)
  assert.deepEqual(activated, ['session:nas'])
})

test('single and empty tab lists avoid redundant activation, and unmount removes the handler', () => {
  const single = fixture('linux', [tabs[0]])
  assert.equal(single.fire('Tab', { ctrlKey: true }).defaultPrevented, true)
  assert.deepEqual(single.activated, [])
  single.cleanup()
  assert.equal(single.listeners.filter((e) => e.type === 'keydown').length, 0)
  assert.equal(single.fire('Tab', { ctrlKey: true }).defaultPrevented, false)
  const empty = fixture('linux', [])
  assert.equal(empty.fire('Tab', { ctrlKey: true }).defaultPrevented, false)
  assert.equal(empty.fire('T', { ctrlKey: true, shiftKey: true }).defaultPrevented, true)
  assert.deepEqual(empty.activated, ['new'])
  empty.cleanup()
  assert.equal(empty.listeners.filter((e) => e.type === 'keydown').length, 0)
})

test('tab chords cannot be mistaken for double modifier taps, even when tracker registers later', () => {
  let now = 1000
  const { createTerminalModifierTapTracker } = load('../../src/renderer/features/terminal/terminal-modifier-tap.ts', {
    Date: { now: () => now }
  })
  for (const modifier of ['Control', 'Meta']) {
    const { fire, window } = fixture('darwin')
    const tracker = createTerminalModifierTapTracker()
    let doubleTaps = 0
    window.addEventListener('keydown', tracker.keyDown, true)
    window.addEventListener(
      'keyup',
      (event) => {
        if (tracker.keyUp(event)) doubleTaps++
      },
      true
    )
    const modifiers = modifier === 'Control' ? { ctrlKey: true } : { metaKey: true }
    const tap = (chord) => {
      fire(modifier, modifiers)
      if (chord) fire(modifier === 'Control' ? 'Tab' : '2', modifiers)
      fire(modifier, { type: 'keyup' })
      now += 100
    }
    tap(true)
    tap(true)
    assert.equal(doubleTaps, 0)
    tap(false)
    tap(true)
    assert.equal(doubleTaps, 0)
    tap(false)
    tap(false)
    assert.equal(doubleTaps, 1)
    tap(false)
    tracker.reset()
    tap(false)
    assert.equal(doubleTaps, 1)
  }
})

test('macOS tab keys work before xterm and leave native menu actions alone', () => {
  const { fire, activated, state } = fixture('darwin')
  const cmd = { metaKey: true }
  for (const key of ['w', 'q', ',', '.']) {
    assert.equal(fire(key, cmd).defaultPrevented, false)
  }
  assert.equal(fire('t', cmd).propagationStopped, true)
  assert.equal(fire('t', { ...cmd, repeat: true }).defaultPrevented, true)
  fire('<', cmd)
  fire('.', { ...cmd, shiftKey: true, code: 'Period' })
  fire('>', cmd)
  assert.deepEqual(activated, ['new', 'home:files', 'home:start', 'session:nas'])
  state.modal = true
  assert.equal(fire('t', cmd).defaultPrevented, false)
  state.modal = false
  state.backdrop = true
  assert.equal(fire('t', cmd).defaultPrevented, false)
  state.backdrop = false
  state.remoteCanvasFocused = true
  for (const key of ['t', '>', '2']) assert.equal(fire(key, cmd).defaultPrevented, false)
  assert.equal(fixture('web').fire('t', { ctrlKey: true, shiftKey: true }).defaultPrevented, false)
})

test('old group preferences survive migration and an open workspace observes changes in a separate window', () => {
  const storage = new Map([
    ['fileterm.tab-shortcuts.newTab', 'shift'],
    ['fileterm.tab-shortcuts.adjacent', 'off']
  ])
  const { fire, activated, listeners } = fixture('darwin', tabs, undefined, storage)
  const settings = fixture('darwin', tabs, undefined, storage).shortcuts
  const notify = () => listeners.find((e) => e.type === 'storage').handler({ key: 'fileterm.shortcuts' })
  const cmd = { metaKey: true }
  assert.equal(fire('t', cmd).defaultPrevented, false)
  assert.equal(fire('T', { ...cmd, shiftKey: true }).defaultPrevented, true)
  assert.equal(fire('ArrowRight', { ...cmd, altKey: true }).defaultPrevented, false)
  assert.equal(settings.saveShortcut('next', 'Shift+Meta+L'), null)
  assert.equal(settings.saveShortcut('newTab', 'Meta+T'), null)
  assert.equal(settings.saveShortcut('cycleNext', ''), null)
  notify()
  assert.equal(fire('Tab', { ctrlKey: true }).defaultPrevented, false)
  fire('L', { ...cmd, shiftKey: true })
  assert.equal(fire('ArrowLeft', { ...cmd, altKey: true }).defaultPrevented, false)
  fire('t', cmd)
  assert.deepEqual(activated, ['new', 'session:nas', 'new'])
  const restored = fixture('darwin', tabs, undefined, storage)
  assert.equal(restored.shortcuts.shortcutLabel('next'), '⇧⌘L')
  assert.equal(restored.shortcuts.shortcutLabel('previous'), '')
})

test('shortcuts tolerate inaccessible storage without pretending a write succeeded', () => {
  const { fire, activated, window, shortcuts } = fixture('darwin')
  window.localStorage.getItem = () => {
    throw new Error('disabled')
  }
  window.localStorage.setItem = window.localStorage.getItem
  assert.throws(() => shortcuts.saveShortcut('numbers', ''), /disabled/)
  fire('2', { metaKey: true })
  assert.deepEqual(activated, ['session:nas'])
})

test('custom shortcuts reject duplicate chords, number ranges and reserved terminal keys', () => {
  const { fire, shortcuts, activated } = fixture('win32')
  const { saveShortcut, shortcutLabel, shortcutFromEvent } = shortcuts
  assert.equal(saveShortcut('zoomReset', 'Ctrl+Shift+Minus'), 'zoomOut')
  assert.equal(shortcutLabel('zoomReset'), 'Ctrl+0')
  assert.equal(saveShortcut('newTab', 'Ctrl+Shift+0'), 'zoomReset')
  assert.equal(saveShortcut('newTab', 'Alt+7'), 'numbers')
  assert.equal(saveShortcut('numbers', 'Ctrl+3'), 'invalid')
  assert.equal(saveShortcut('newTab', 'Ctrl+W'), 'invalid')
  assert.equal(saveShortcut('newTab', 'T'), 'invalid')
  assert.equal(saveShortcut('newTab', 'Ctrl+2'), null)
  assert.equal(saveShortcut('numbers', 'Ctrl+1–9'), 'newTab')
  assert.equal(shortcutFromEvent({ key: '%', code: 'Digit5', ctrlKey: true, shiftKey: true }, true), 'Ctrl+Shift+1–9')
  assert.equal(saveShortcut('numbers', 'Ctrl+Shift+1–9'), null)
  fire('@', { code: 'Digit2', ctrlKey: true, shiftKey: true })
  fire('(', { code: 'Digit9', ctrlKey: true, shiftKey: true })
  fire('2', { ctrlKey: true })
  assert.deepEqual(activated, ['session:nas', 'home:files', 'new'])
})

test('workspace close and additional quit use the existing handlers, with remote and native priority', () => {
  for (const platform of ['darwin', 'linux', 'win32']) {
    const { fire, activated, state, shortcuts } = fixture(platform)
    const { saveShortcut } = shortcuts
    const combo = { ctrlKey: true, shiftKey: true }
    assert.equal(saveShortcut('quit', 'Ctrl+Shift+Q'), null)
    assert.equal(saveShortcut('close', 'Ctrl+Shift+K'), null)
    assert.equal(saveShortcut('find', platform === 'darwin' ? 'Meta+Q' : 'Alt+F4'), 'quit')
    assert.equal(fire('F4', { altKey: true }).defaultPrevented, false)
    assert.equal(fire('q', { metaKey: true }).defaultPrevented, false)
    assert.equal(fire('W', combo).defaultPrevented, false)
    state.remoteCanvasFocused = true
    assert.equal(fire('Q', combo).defaultPrevented, false)
    state.remoteCanvasFocused = false
    assert.equal(fire('K', { ...combo, target: { closest: (s) => s === '.xterm' } }).defaultPrevented, false)
    assert.equal(fire('K', { ...combo, target: { closest: (s) => s === '[data-shortcut]' } }).defaultPrevented, false)
    for (const extra of [
      { isComposing: true },
      { keyCode: 229 },
      { getModifierState: () => true },
      { key: 'Dead', code: 'KeyK' }
    ]) {
      assert.equal(fire('K', { ...combo, ...extra }).defaultPrevented, false)
    }
    fire('K', combo)
    fire('Q', combo)
    fire('Q', { ...combo, repeat: true })
    assert.deepEqual(activated, ['close', 'quit'])
  }
})
