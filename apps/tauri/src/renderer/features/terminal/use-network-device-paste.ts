import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import type { Terminal } from '@xterm/xterm'
import { t } from '../../i18n'

const LINE_DELAY_MS = 250

export function splitTerminalPaste(text: string) {
  // Preserve whether the last line had a terminator and send one Enter per original line break.
  return text.replace(/\r\n|\n/g, '\r').match(/[^\r]*\r|[^\r]+$/g) ?? []
}

const csi = new RegExp(String.fromCharCode(27) + '\\[[0-?]*[ -/]*[@-~]', 'g')

// A question, pager or error must take precedence over a prompt in the same read.
export function deviceReply(text: string) {
  const visible = text.replace(csi, '').replaceAll('\x08', '')
  if (
    /--\s*more(?:\s*--|\b)|\[fileterm: window display skipped/i.test(visible) ||
    /(?:^|[\r\n])[ \t]*(?:%[ \t]*(?:invalid|incomplete|ambiguous|unknown|unrecognized|error|failed|denied|authorization failed)\b|error\s*:)/i.test(
      visible
    ) ||
    /(?:password|passphrase|username|login|密码|用户名)\s*[:：]\s*$|[[(]\s*(?:confirm|y\/n|yes\/no|y\/n\/q)\s*[\])]\s*[:?]?\s*$/im.test(
      visible
    )
  )
    return { blocked: true, prompt: '' }
  const line =
    visible
      .split(/[\r\n]/)
      .at(-1)
      ?.trim() ?? ''
  const ios = /^([\w.:/@-]+)(?:\([^()\s]+\))*[>#]$/.exec(line)
  const vrp = /^<([^<>\s]+)>$|^\[[~*]?([^\][\s]+)\]$/.exec(line)
  const prompt = ios?.[1] ?? vrp?.[1] ?? vrp?.[2] ?? ''
  return { blocked: false, prompt: /^\[(?:ok|done|failed|error)\]$/i.test(line) ? '' : prompt }
}

export async function sendTerminalPasteLines(
  text: string,
  write: (line: string) => Promise<void>,
  canSend: () => boolean,
  wait = () => new Promise<void>((resolve) => setTimeout(resolve, LINE_DELAY_MS)),
  guard?: { prompt: string; subscribe(observe: (chunk: string) => void): () => void }
) {
  const lines = splitTerminalPaste(text)
  let tail = ''
  let blocked = false
  let readyAt = Infinity
  const unsubscribe = guard?.subscribe((chunk) => {
    const reply = tail + chunk
    const { blocked: stop, prompt } = deviceReply(reply)
    blocked ||= stop
    // VRP and Comware append the current view to the system name.
    const sameDevice =
      prompt &&
      (prompt === guard.prompt || prompt.startsWith(guard.prompt + '-') || guard.prompt.startsWith(prompt + '-'))
    readyAt = sameDevice ? performance.now() + 100 : Infinity
    tail = reply.slice(-1024)
  })
  try {
    for (let index = 0; index < lines.length && canSend(); index++) {
      tail = ''
      readyAt = Infinity
      await write(lines[index])
      if (index + 1 === lines.length || !canSend()) return
      const deadline = performance.now() + 10_000
      do {
        await wait()
        if (!canSend()) return
        if (!guard) break
        if (blocked || performance.now() >= deadline) throw new Error('Device prompt unavailable')
      } while (performance.now() < readyAt)
    }
  } finally {
    unsubscribe?.()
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
  const [pasteError, setPasteError] = useState<string | null>(null)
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
    setPasteError(null)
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
      if (!['Shift', 'Control', 'Alt', 'Meta'].includes(event.key)) {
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

  const resolvePaste = (action: 'send' | 'lines' | 'cancel', waitForPrompt = false) => {
    const text = pending.current
    const terminal = terminalRef.current
    let prompt = ''
    if (action === 'lines' && waitForPrompt && terminal && text && state.current.canSend()) {
      const buffer = terminal.buffer.active
      const current = buffer.getLine(buffer.baseY + buffer.cursorY)?.translateToString(true) ?? ''
      prompt = deviceReply(current).prompt
      if (!prompt) {
        setPasteError(t.terminalPasteNoPrompt)
        return
      }
    }
    pending.current = null
    setPendingPaste(null)
    terminal?.focus()
    if (action === 'cancel' || !text || !terminal || !state.current.enabled || !state.current.canSend()) return
    if (action === 'send') {
      terminal.paste(text)
      return
    }
    const api = window.fileterm
    if (!api || revision === undefined) {
      terminal.writeln(t.terminalLinePasteFailed)
      return
    }
    const controller = new AbortController()
    pacing.current?.abort()
    pacing.current = controller
    void (async () => {
      try {
        await sendTerminalPasteLines(
          text,
          (line) => api.writeTerminal(tabId, line, undefined, revision),
          () => !controller.signal.aborted && state.current.enabled && state.current.canSend(),
          undefined,
          waitForPrompt
            ? {
                prompt,
                subscribe: (observe) =>
                  api.onTerminalData((payload) => {
                    if (payload.tabId === tabId) observe(payload.chunk)
                  })
              }
            : undefined
        )
      } catch {
        if (!controller.signal.aborted && state.current.canSend()) terminal.writeln(`\r\n${t.terminalLinePasteFailed}`)
      } finally {
        if (pacing.current === controller) pacing.current = null
      }
    })()
  }

  const stopPaste = useCallback(() => pacing.current?.abort(), [])
  return { pendingPaste, pasteError, interceptPaste, resolvePaste, stopPaste }
}
