import type { DesktopInput } from '@fileterm/core'

const rows = [
  [
    'Escape',
    'Digit1',
    'Digit2',
    'Digit3',
    'Digit4',
    'Digit5',
    'Digit6',
    'Digit7',
    'Digit8',
    'Digit9',
    'Digit0',
    'Minus',
    'Equal',
    'Backspace',
    'Tab'
  ],
  [
    'KeyQ',
    'KeyW',
    'KeyE',
    'KeyR',
    'KeyT',
    'KeyY',
    'KeyU',
    'KeyI',
    'KeyO',
    'KeyP',
    'BracketLeft',
    'BracketRight',
    'Enter',
    'ControlLeft'
  ],
  [
    'KeyA',
    'KeyS',
    'KeyD',
    'KeyF',
    'KeyG',
    'KeyH',
    'KeyJ',
    'KeyK',
    'KeyL',
    'Semicolon',
    'Quote',
    'Backquote',
    'ShiftLeft',
    'Backslash'
  ],
  [
    'KeyZ',
    'KeyX',
    'KeyC',
    'KeyV',
    'KeyB',
    'KeyN',
    'KeyM',
    'Comma',
    'Period',
    'Slash',
    'ShiftRight',
    'NumpadMultiply',
    'AltLeft',
    'Space',
    'CapsLock'
  ]
]
const scan = new Map(
  rows.flatMap((row, index) => row.map((key, offset) => [key, [1, 16, 30, 44][index] + offset] as const))
)
for (let i = 1; i <= 12; i++) scan.set(`F${i}`, i <= 10 ? 58 + i : 76 + i)
for (const [key, code] of Object.entries({
  NumLock: 69,
  ScrollLock: 70,
  Numpad7: 71,
  Numpad8: 72,
  Numpad9: 73,
  NumpadSubtract: 74,
  Numpad4: 75,
  Numpad5: 76,
  Numpad6: 77,
  NumpadAdd: 78,
  Numpad1: 79,
  Numpad2: 80,
  Numpad3: 81,
  Numpad0: 82,
  NumpadDecimal: 83,
  IntlBackslash: 86
}))
  scan.set(key, code)

const extended: Record<string, number> = {
  ControlRight: 29,
  AltRight: 56,
  MetaLeft: 91,
  MetaRight: 92,
  ContextMenu: 93,
  NumpadEnter: 28,
  NumpadDivide: 53,
  Delete: 83,
  Insert: 82,
  End: 79,
  Home: 71,
  PageUp: 73,
  PageDown: 81,
  ArrowLeft: 75,
  ArrowUp: 72,
  ArrowRight: 77,
  ArrowDown: 80
}

const symbols: Record<string, number> = {
  Backspace: 0xff08,
  Tab: 0xff09,
  Enter: 0xff0d,
  Escape: 0xff1b,
  Delete: 0xffff,
  Home: 0xff50,
  End: 0xff57,
  PageUp: 0xff55,
  PageDown: 0xff56,
  Insert: 0xff63,
  ArrowLeft: 0xff51,
  ArrowUp: 0xff52,
  ArrowRight: 0xff53,
  ArrowDown: 0xff54,
  ContextMenu: 0xff67,
  ShiftLeft: 0xffe1,
  ShiftRight: 0xffe2,
  ControlLeft: 0xffe3,
  ControlRight: 0xffe4,
  CapsLock: 0xffe5,
  AltLeft: 0xffe9,
  AltRight: 0xffea,
  MetaLeft: 0xffeb,
  MetaRight: 0xffec
}
for (let i = 1; i <= 12; i++) symbols[`F${i}`] = 0xffbd + i

export function desktopKey(code: string, key: string, down: boolean): Extract<DesktopInput, { kind: 'key' }> {
  const point = [...key].length === 1 ? (key.codePointAt(0) ?? 0) : 0
  return {
    kind: 'key',
    code: extended[code] ?? scan.get(code) ?? 0,
    extended: Object.hasOwn(extended, code),
    keysym: symbols[code] ?? symbols[key] ?? (point > 255 ? 0x01000000 | point : point),
    down
  }
}

export function drawDesktopFrame(canvas: HTMLCanvasElement, bytes: ArrayBuffer): number {
  if (bytes.byteLength < 16) throw new Error('Invalid desktop frame')
  const header = new DataView(bytes)
  const generation = header.getUint32(0, true)
  const [width, height, x, y, w, h] = Array.from({ length: 6 }, (_, i) => header.getUint16(4 + i * 2, true))
  if (
    !width ||
    !height ||
    width * height > 3840 * 2160 ||
    !w ||
    !h ||
    x + w > width ||
    y + h > height ||
    bytes.byteLength !== 16 + w * h * 4
  ) {
    throw new Error('Invalid desktop frame bounds')
  }
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width
    canvas.height = height
  }
  const ctx = canvas.getContext('2d', { alpha: false })
  if (!ctx) throw new Error('Canvas unavailable')
  ctx.putImageData(new ImageData(new Uint8ClampedArray(bytes, 16), w, h), x, y)
  return generation
}
