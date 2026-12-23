import { changedTerminalRows } from './terminal-row-changes'
import { trackRendererWork } from '../lib/renderer-work-log'
import type { Terminal } from '@xterm/xterm'

type SelectionPalette = {
  selectionBackgroundOpaque: { css: string }
  selectionInactiveBackgroundOpaque: { css: string }
}
type ThemeServiceView = { _core?: { _themeService?: { colors?: SelectionPalette } } }

/** The DOM selection layer already paints the background. Repainting it on
 * every selected span covers fallback glyphs that extend beyond their cell
 * (for example ✻ and box drawing). Keep xterm's foreground/contrast decisions,
 * but let the selection layer own the background once per row.
 */
export function registerTerminalSelectionRenderer(terminal: Terminal) {
  const rows = terminal.element?.querySelector('.xterm-rows')
  const probe = rows?.ownerDocument.createElement('span')
  const render = trackRendererWork(
    'selection-layout',
    (records: MutationRecord[], range?: { start: number; end: number }) => {
      const selection = terminal.getSelectionPosition()
      const position = JSON.stringify(selection)
      if (position !== observedSelection) {
        observedSelection = position
        refresh()
      }
      if (!selection || !rows || !probe) return
      const colors = (terminal as unknown as ThemeServiceView)._core?._themeService?.colors
      if (!colors) return
      const top = terminal.buffer.active.viewportY
      const indexes = changedTerminalRows(rows, records, range)
      if (!indexes.length) return
      const backgrounds = [colors.selectionBackgroundOpaque, colors.selectionInactiveBackgroundOpaque].map(
        ({ css }) => {
          probe.style.backgroundColor = css
          return probe.style.backgroundColor
        }
      )
      const updates: HTMLElement[] = []
      let cellWidth: number | undefined
      for (const index of indexes) {
        const bufferRow = top + index
        if (bufferRow < selection.start.y || bufferRow > selection.end.y) continue
        const firstColumn = bufferRow === selection.start.y ? selection.start.x : 0
        const lastColumn = bufferRow === selection.end.y ? selection.end.x : terminal.cols
        const row = rows.children[index]
        let rowLeft: number | undefined
        for (const span of row.querySelectorAll<HTMLElement>(':scope > .xterm-decoration-top')) {
          if (span.classList.contains('xterm-cursor') || !backgrounds.includes(span.style.backgroundColor)) continue
          // Only the partially selected edge rows need column measurements.
          if (firstColumn > 0 || lastColumn < terminal.cols) {
            cellWidth ??= rows.getBoundingClientRect().width / terminal.cols
            if (cellWidth <= 0) continue
            rowLeft ??= row.getBoundingClientRect().left
            const column = Math.round((span.getBoundingClientRect().left - rowLeft) / cellWidth)
            if (column < firstColumn || column >= lastColumn) continue
          }
          updates.push(span)
        }
      }
      for (const span of updates) span.style.backgroundColor = 'transparent'
    }
  )
  // DOM selection updates repaint rows directly without emitting onRender.
  // Request the public render cycle so both this adapter and graphical cells
  // receive the new selection, including partial selections and clearing.
  const view = terminal.element?.ownerDocument.defaultView
  let refreshFrame: number | undefined
  const refresh = () => {
    if (!view || refreshFrame !== undefined) return
    // SelectionService updates the DOM renderer on its own animation frame.
    // Wait for that frame before asking graphical overlays to repaint.
    refreshFrame = view.requestAnimationFrame(() => {
      refreshFrame = undefined
      terminal.refresh(0, Math.max(0, terminal.rows - 1))
    })
  }
  const selectionSubscription = terminal.onSelectionChange(refresh)
  // While the mouse button is held, xterm replaces row spans directly and
  // defers onSelectionChange until mouseup. Observe those replacements so a
  // later drag frame cannot restore the opaque backgrounds over glyphs.
  // Only a new selection schedules a public refresh (for graphical cells);
  // refreshing itself also replaces spans and must not create a render loop.
  let observedSelection = JSON.stringify(terminal.getSelectionPosition())
  const observer = view && new view.MutationObserver((records) => render(records))
  const subscription = terminal.onRender((range) => render(observer?.takeRecords() ?? [], range))
  if (rows) observer?.observe(rows, { childList: true, subtree: true })
  terminal.textarea?.addEventListener('focus', refresh)
  terminal.textarea?.addEventListener('blur', refresh)
  return {
    dispose() {
      subscription.dispose()
      selectionSubscription.dispose()
      observer?.disconnect()
      if (refreshFrame !== undefined) view?.cancelAnimationFrame(refreshFrame)
      terminal.textarea?.removeEventListener('focus', refresh)
      terminal.textarea?.removeEventListener('blur', refresh)
    }
  }
}
