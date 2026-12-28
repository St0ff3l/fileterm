const storageKey = 'fileterm.shortcuts'
const range = '1–9'

export function defaultShortcuts(platform?: string) {
  const mac = platform === 'darwin'
  const win = platform === 'win32'
  return {
    newTab: mac ? 'Meta+T' : win || platform === 'linux' ? 'Ctrl+Shift+T' : '',
    numbers: (mac ? 'Meta+' : win ? 'Alt+' : 'Ctrl+') + range,
    anglePrevious: mac ? 'Shift+Meta+Comma' : '',
    angleNext: mac ? 'Shift+Meta+Period' : '',
    previous: mac ? 'Alt+Meta+ArrowLeft' : 'Ctrl+PageUp',
    next: mac ? 'Alt+Meta+ArrowRight' : 'Ctrl+PageDown',
    cycleNext: 'Ctrl+Tab',
    cyclePrevious: 'Ctrl+Shift+Tab',
    close: mac ? 'Meta+W' : 'Ctrl+Shift+W',
    quit: mac ? 'Meta+Q' : win || platform === 'linux' ? 'Alt+F4' : '',
    copy: mac ? 'Meta+C' : 'Ctrl+Shift+C',
    paste: mac ? 'Meta+V' : 'Ctrl+Shift+V',
    find: mac ? 'Meta+F' : win ? 'Ctrl+Alt+F' : 'Ctrl+Shift+F',
    splitVertical: mac ? 'Meta+D' : 'Alt+Shift+Equal',
    splitHorizontal: mac ? 'Shift+Meta+D' : 'Alt+Shift+Minus',
    zoomIn: mac ? 'Meta+Equal' : 'Ctrl+Shift+Equal',
    zoomOut: mac ? 'Meta+Minus' : 'Ctrl+Shift+Minus',
    zoomReset: mac ? 'Meta+0' : 'Ctrl+0'
  }
}

type Bindings = ReturnType<typeof defaultShortcuts>
export type ShortcutAction = keyof Bindings
const actions = Object.keys(defaultShortcuts()) as ShortcutAction[]
const modifiers = ['Ctrl', 'Alt', 'Shift', 'Meta']
const specialKeys: Record<string, string> = {
  Equal: '+',
  Minus: '-',
  Comma: ',',
  Period: '.',
  Slash: '/',
  Backslash: '\\',
  Semicolon: ';',
  Quote: "'",
  Backquote: '~',
  BracketLeft: '[',
  BracketRight: ']',
  ArrowLeft: '←',
  ArrowRight: '→',
  ArrowUp: '↑',
  ArrowDown: '↓'
}
const aliases: Record<string, string> = {
  '+': 'Equal',
  '=': 'Equal',
  '-': 'Minus',
  _: 'Minus',
  ')': '0',
  NumpadAdd: 'Equal',
  NumpadSubtract: 'Minus'
}

function supportedKey(key: string) {
  return (
    /^[A-Z0-9]$|^F(?:[1-9]|1[0-2])$/.test(key) ||
    Object.hasOwn(specialKeys, key) ||
    ['Tab', 'PageUp', 'PageDown', 'Home', 'End', 'Insert', 'Space', 'Enter'].includes(key)
  )
}

export function shortcutDigit(event: KeyboardEvent) {
  return /^(Digit|Numpad)[1-9]$/.test(event.code) ? event.code.slice(-1) : /^[1-9]$/.test(event.key) ? event.key : ''
}

export function shortcutFromEvent(event: KeyboardEvent, numbers = false): string {
  if (
    event.isComposing ||
    event.keyCode === 229 ||
    event.getModifierState?.('AltGraph') ||
    event.key === 'Process' ||
    event.key === 'Dead'
  )
    return ''
  if (!event.ctrlKey && !event.metaKey && !event.altKey && !/^F\d+$/.test(event.key)) return ''
  const parts = []
  if (event.ctrlKey) parts.push('Ctrl')
  if (event.altKey) parts.push('Alt')
  let key = event.code || event.key
  if (/^Key[A-Z]$|^(Digit|Numpad)\d$/.test(key)) key = key.slice(-1)
  else if (key === '<' || key === '>') key = key === '<' ? 'Comma' : 'Period'
  else if (/^[a-z]$/.test(key)) key = key.toUpperCase()
  else key = aliases[key] ?? key
  if (!supportedKey(key) || (numbers && !shortcutDigit(event))) return ''
  if (event.shiftKey || event.key === '<' || event.key === '>') parts.push('Shift')
  if (event.metaKey) parts.push('Meta')
  return [...parts, numbers ? range : key].join('+')
}

export function formatShortcut(binding: string) {
  if (binding === 'Shift+Meta+Comma') return '⌘<'
  if (binding === 'Shift+Meta+Period') return '⌘>'
  const parts = binding.split('+')
  const key = parts.pop()!
  const suffix = specialKeys[key] ?? key
  if (parts.includes('Meta')) {
    const symbols: Record<string, string> = { Ctrl: '⌃', Alt: '⌥', Shift: '⇧', Meta: '⌘' }
    return parts.map((part) => symbols[part]).join('') + suffix
  }
  return [...parts, suffix].join('+')
}

export function isNativeShortcut(action: ShortcutAction, platform?: string) {
  return action === 'quit' || (platform === 'darwin' && ['close', 'copy', 'paste'].includes(action))
}

function validBinding(action: ShortcutAction, binding: string, platform?: string) {
  if (!binding) return !isNativeShortcut(action, platform)
  const parts = binding.split('+')
  const key = parts.pop()!
  if (action === 'numbers' ? key !== range : !supportedKey(key)) return false
  if (parts.join('+') !== modifiers.filter((part) => parts.includes(part)).join('+')) return false
  if (!parts.some((part) => part !== 'Shift') && !/^F\d+$/.test(key)) return false
  if (parts.includes('Meta') && platform !== 'darwin') return false
  // Keep native editing, the remote shell and remote keyboard release shortcuts available.
  return ![
    'Ctrl+W',
    'Ctrl+C',
    'Ctrl+V',
    'Ctrl+X',
    'Ctrl+A',
    'Ctrl+Z',
    'Ctrl+Y',
    'Ctrl+F',
    'Meta+X',
    'Meta+A',
    'Meta+Z',
    'Shift+Meta+Z',
    'Meta+Tab',
    'Meta+Space',
    'Alt+Tab',
    'Alt+Shift+Tab',
    'Ctrl+Alt+Tab',
    'Ctrl+Alt+Shift+Tab',
    'F12'
  ].includes(binding)
}

// Include keyboard-layout aliases in conflict checks as well as dispatch.
function expand(binding: string) {
  if (!binding) return []
  if (binding.endsWith(range)) return Array.from('123456789', (digit) => binding.replace(range, digit))
  if (['Meta+Equal', 'Meta+Minus', 'Meta+0'].includes(binding)) return [binding, 'Shift+' + binding]
  if (binding === 'Ctrl+0') return [binding, 'Ctrl+Shift+0']
  return [binding]
}

function readOverrides(platform?: string): Partial<Bindings> {
  try {
    const storage = window.localStorage
    const saved = storage.getItem(storageKey)
    if (saved) return JSON.parse(saved) ?? {}
    const legacy = (name: string) => storage.getItem('fileterm.tab-shortcuts.' + name)
    const overrides: Partial<Bindings> = {}
    if (legacy('newTab') === 'off') overrides.newTab = ''
    else if (platform === 'darwin' && legacy('newTab') === 'shift') overrides.newTab = 'Shift+Meta+T'
    if (legacy('numbers') === 'off') overrides.numbers = ''
    if (legacy('cycle') === 'off') overrides.cycleNext = overrides.cyclePrevious = ''
    if (legacy('adjacent') === 'off') overrides.previous = overrides.next = ''
    if (legacy('angles') === 'off') overrides.anglePrevious = overrides.angleNext = ''
    return overrides
  } catch {
    return {}
  }
}

function resolveBindings(platform?: string) {
  const defaults = defaultShortcuts(platform)
  const bindings = { ...defaults }
  const overrides = readOverrides(platform)
  const owners = new Map<string, ShortcutAction>()
  for (const action of actions) {
    const custom = overrides[action]
    if (defaults[action] && typeof custom === 'string' && validBinding(action, custom, platform))
      bindings[action] = custom
    if (isNativeShortcut(action, platform) && defaults[action]) owners.set(defaults[action], action)
  }
  for (const action of actions) {
    for (const key of expand(bindings[action])) owners.set(key, action)
  }
  return { platform, bindings, defaults, owners }
}

// A single key event can visit the workspace, multiple panes and xterm. Read storage only on changes.
let cached: ReturnType<typeof resolveBindings> | undefined
if (typeof window !== 'undefined') {
  window.addEventListener?.('storage', (event) => {
    if (!event.key || event.key === storageKey || event.key.startsWith('fileterm.tab-shortcuts.')) cached = undefined
  })
}

function shortcuts(platform?: string) {
  if (!cached || cached.platform !== platform) cached = resolveBindings(platform)
  return cached
}

export function shortcutLabel(action: ShortcutAction, platform = window.fileterm?.platform) {
  return formatShortcut(shortcuts(platform).bindings[action])
}

export function shortcutAction(event: KeyboardEvent, platform = window.fileterm?.platform) {
  const chord = shortcutFromEvent(event)
  if (!chord) return
  const { owners, defaults } = shortcuts(platform)
  const action = owners.get(chord)
  // Native accelerators remain reserved even when an additional shortcut is configured.
  if (action === 'quit' && defaults.quit === chord) return
  if (action === 'close' && platform === 'darwin' && defaults.close === chord) return
  return action
}

export function saveShortcut(action: ShortcutAction, binding: string, platform = window.fileterm?.platform) {
  const { bindings, defaults, owners } = shortcuts(platform)
  if (!defaults[action] || (binding !== defaults[action] && !validBinding(action, binding, platform))) return 'invalid'
  for (const key of expand(binding)) {
    const owner = owners.get(key)
    if (owner && owner !== action) return owner
  }
  const next = { ...bindings, [action]: binding }
  window.localStorage.setItem(
    storageKey,
    JSON.stringify(
      Object.fromEntries(actions.filter((name) => defaults[name] !== next[name]).map((name) => [name, next[name]]))
    )
  )
  cached = undefined
  return null
}
