import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import type { Terminal } from '@xterm/xterm'
import { t } from '../../i18n'

const LINE_DELAY_MS = 250

export function splitTerminalPaste(text: string) {
  // Preserve whether the last line had a terminator and send one Enter per original line break.
  return text.replace(/\r\n|\n/g, '\r').match(/[^\r]*\r|[^\r]+$/g) ?? []
}

export async function sendTerminalPasteLines(
  text: string,
  write: (line: string) => Promise<void>,
  canSend: () => boolean,
  wait = () => new Promise<void>((resolve) => setTimeout(resolve, LINE_DELAY_MS))
) {
  const lines = splitTerminalPaste(text)
  for (let index = 0; index < lines.length && canSend(); index++) {
    await write(lines[index])
    if (index + 1 < lines.length && canSend()) await wait()
  }
}

export function useNetworkDevicePaste({
  enabled,
  tabId,
  revision,
  hostRef,
  terminalRef,
  canSend
}: {
  enabled: boolean
  tabId: string
  revision?: string
  hostRef: RefObject<HTMLDivElement | null>
  terminalRef: RefObject<Terminal | null>
  canSend(): boolean
}) {
  const [pendingPaste, setPendingPaste] = useState<string | null>(null)
  const pending = useRef<string | null>(null)
  const pacing = useRef<AbortController | null>(null)
  const state = useRef({ enabled, canSend })
  state.current = { enabled, canSend }

  const interceptPaste = useCallback((text: string) => {
    if (!state.current.enabled) return false
    if (pending.current !== null) return true
    pacing.current?.abort()
    if (!/\r|\n/.test(text)) return false
    if (!state.current.canSend()) return true
    pending.current = text
    setPendingPaste(text)
    return true
  }, [])

  useEffect(() => {
    const host = hostRef.current
    if (!enabled || !host) return
    const onPaste = (event: ClipboardEvent) => {
      const text = event.clipboardData?.getData('text/plain')
      if (!text || !interceptPaste(text)) return
      event.preventDefault()
      event.stopPropagation()
    }
    const onKeyDown = (event: KeyboardEvent) => {
      if (event.key.length === 1 || event.key === 'Enter' || event.key === 'Escape' || event.key === 'Backspace') {
        pacing.current?.abort()
      }
    }
    host.addEventListener('paste', onPaste, true)
    host.addEventListener('keydown', onKeyDown, true)
    const stopOnInput = () => pacing.current?.abort()
    host.addEventListener('input', stopOnInput, true)
    return () => {
      host.removeEventListener('paste', onPaste, true)
      host.removeEventListener('keydown', onKeyDown, true)
      host.removeEventListener('input', stopOnInput, true)
      pacing.current?.abort()
      pending.current = null
      setPendingPaste(null)
    }
  }, [enabled, hostRef, interceptPaste, revision, tabId])

  const resolvePaste = (action: 'send' | 'lines' | 'cancel') => {
    const text = pending.current
    pending.current = null
    setPendingPaste(null)
    const terminal = terminalRef.current
    terminal?.focus()
    if (action === 'cancel' || !text || !terminal || !state.current.canSend()) return
    if (action === 'send') {
      terminal.paste(text)
      return
    }
    const api = window.fileterm
    if (!api || revision === undefined) return
    const controller = new AbortController()
    pacing.current?.abort()
    pacing.current = controller
    void (async () => {
      try {
        await sendTerminalPasteLines(
          text,
          (line) => api.writeTerminal(tabId, line, undefined, revision),
          () => !controller.signal.aborted && state.current.canSend()
        )
      } catch {
        if (!controller.signal.aborted && state.current.canSend()) terminal.writeln(`\r\n${t.terminalLinePasteFailed}`)
      } finally {
        if (pacing.current === controller) pacing.current = null
      }
    })()
  }

  return { pendingPaste, interceptPaste, resolvePaste }
}
