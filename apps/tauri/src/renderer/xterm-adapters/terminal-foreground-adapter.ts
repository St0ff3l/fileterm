import { trackRendererWork } from '../lib/renderer-work-log'
import type { IDisposable, Terminal } from '@xterm/xterm'

// xterm 6 stores content/foreground/background in three Uint32 words per cell.
// This is the same guarded buffer access used by TerminalLogColorizer. Keep
// changes here confined to the color bits; text, width and style stay intact.
type InternalLine = { _data: Uint32Array }
type LineView = { _line?: InternalLine }
const CELL_WORDS = 3
const COLOR_MASK = 0x03ffffff
const RGB_WHITE = 0x03ffffff
const INVERSE = 0x04000000
const COLOR_MODE_MASK = 0x03000000

/**
 * Some TUIs (including Claude Code's dark RGB theme) use literal white for
 * ordinary text. On the default canvas, treat that foreground as theme text.
 * Explicit backgrounds and inverse cells retain the program's color pairing.
 * Raw output/transcripts and xterm's parser attributes are never rewritten.
 */
export function registerTerminalForegroundAdapter(terminal: Terminal): IDisposable {
  let pending = false
  let disposed = false
  const adaptViewport = trackRendererWork('foreground-adapt', () => {
    pending = false
    if (disposed) return
    const buffer = terminal.buffer.active
    const top = buffer.viewportY
    const bottom = Math.min(buffer.length, top + terminal.rows)
    let first = bottom
    let last = -1
    for (let row = top; row < bottom; row++) {
      const line = buffer.getLine(row)
      const data = (line as LineView | undefined)?._line?._data
      if (!line || !(data instanceof Uint32Array) || data.length !== line.length * CELL_WORDS) continue

      for (let column = 0; column < line.length; column++) {
        const index = column * CELL_WORDS
        const foreground = data[index + 1]
        const background = data[index + 2]
        if ((foreground & COLOR_MASK) === RGB_WHITE && !(foreground & INVERSE) && !(background & COLOR_MODE_MASK)) {
          data[index + 1] = foreground & ~COLOR_MASK
          first = Math.min(first, row)
          last = row
        }
      }
    }
    if (last >= first) terminal.refresh(first - top, last - top)
  })

  const scheduleAdaptViewport = () => {
    if (pending || disposed) return
    pending = true
    queueMicrotask(() => {
      if (pending) adaptViewport()
    })
  }

  // Only inspect the viewport. Scrollback is adapted as it becomes visible,
  // so a busy terminal does not repeatedly scan thousands of history rows.
  const subscriptions = [
    terminal.onWriteParsed(adaptViewport),
    // Parsing can scroll hundreds of times before a single frame is drawn.
    terminal.onScroll(scheduleAdaptViewport),
    terminal.onResize(scheduleAdaptViewport),
    terminal.buffer.onBufferChange(scheduleAdaptViewport)
  ]
  return {
    dispose: () => {
      disposed = true
      pending = false
      subscriptions.forEach((subscription) => subscription.dispose())
    }
  }
}
