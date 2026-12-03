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
  PrintScreen: 55,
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
  PrintScreen: 0xff61,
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

export function mapRemoteKeyboardEvent(code: string, key: string, mapCmdToCtrl: boolean) {
  if (!mapCmdToCtrl) return { code, key }
  if (code === 'MetaLeft') return { code: 'ControlLeft', key: 'Control' }
  if (code === 'MetaRight') return { code: 'ControlRight', key: 'Control' }
  return { code, key }
}

export function chunkDesktopText(text: string, maxBytes = 256): string[] {
  if (!text) return []
  const encoder = new TextEncoder()
  const chunks: string[] = []
  let current = ''
  let currentBytes = 0
  for (const char of text) {
    const byteLength = encoder.encode(char).length
    if (byteLength > maxBytes) continue
    if (currentBytes + byteLength > maxBytes && current) {
      chunks.push(current)
      current = char
      currentBytes = byteLength
    } else {
      current += char
      currentBytes += byteLength
    }
  }
  if (current) chunks.push(current)
  return chunks
}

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

export function coalesceDesktopInput(
  previous: DesktopInput,
  next: DesktopInput,
  rdp: boolean
): DesktopInput | undefined {
  if (previous.kind === 'pointer' && next.kind === 'pointer' && previous.buttons === next.buttons) return next
  if (
    rdp &&
    previous.kind === 'scroll' &&
    next.kind === 'scroll' &&
    previous.horizontal === next.horizontal &&
    Math.sign(previous.delta) === Math.sign(next.delta) &&
    Math.abs(previous.delta + next.delta) <= 240
  ) {
    return { ...next, delta: previous.delta + next.delta }
  }
}

export function desktopWheelDelta(delta: number, mode: number, rdp: boolean): number {
  if (!delta || !Number.isFinite(delta)) return 0
  if (!rdp) return Math.sign(delta) * 120
  const multiplier = mode === 1 ? 50 : mode === 2 ? 1900 : 1
  return Math.sign(delta) * Math.min(240, Math.max(1, Math.round(Math.abs(delta) * multiplier)))
}

export type DesktopFramePatch = {
  x: number
  y: number
  w: number
  h: number
  pixels: Uint8Array<ArrayBuffer>
}

export type ParsedDesktopFrame = {
  generation: number
  width: number
  height: number
  patches: DesktopFramePatch[]
}

export function parseDesktopFrame(bytes: ArrayBuffer): ParsedDesktopFrame {
  if (bytes.byteLength < 12) throw new Error('Invalid desktop frame')
  const header = new DataView(bytes)
  const generation = header.getUint32(0, true)
  const width = header.getUint16(4, true)
  const height = header.getUint16(6, true)
  const count = header.getUint32(8, true)
  if (!width || !height || width * height > 8192 * 4320 || !count || count > 64) {
    throw new Error('Invalid desktop frame bounds')
  }
  const patches: DesktopFramePatch[] = []
  let offset = 12
  for (let i = 0; i < count; i++) {
    if (offset + 8 > bytes.byteLength) throw new Error('Invalid desktop frame bounds')
    const x = header.getUint16(offset, true)
    const y = header.getUint16(offset + 2, true)
    const w = header.getUint16(offset + 4, true)
    const h = header.getUint16(offset + 6, true)
    offset += 8
    const size = w * h * 4
    if (!w || !h || x + w > width || y + h > height || offset + size > bytes.byteLength) {
      throw new Error('Invalid desktop frame bounds')
    }
    patches.push({ x, y, w, h, pixels: new Uint8Array(bytes, offset, size) })
    offset += size
  }
  if (offset !== bytes.byteLength) throw new Error('Invalid desktop frame bounds')
  return { generation, width, height, patches }
}

export function drawDesktopFrame(canvas: HTMLCanvasElement, bytes: ArrayBuffer): number {
  const { generation, width, height, patches } = parseDesktopFrame(bytes)
  if (canvas.width !== width || canvas.height !== height) {
    canvas.width = width
    canvas.height = height
  }
  const ctx = canvas.getContext('2d', { alpha: false })
  if (!ctx) throw new Error('Canvas unavailable')
  for (const { x, y, w, h, pixels } of patches) {
    const clamped = new Uint8ClampedArray(pixels.buffer, pixels.byteOffset, pixels.byteLength)
    // Desktop pixels are opaque even when a protocol leaves the alpha byte unused.
    for (let alpha = 3; alpha < clamped.length; alpha += 4) clamped[alpha] = 255
    ctx.putImageData(new ImageData(clamped, w, h), x, y)
  }
  return generation
}
