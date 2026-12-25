import { useCallback, useEffect, useRef, useState, type RefObject } from 'react'
import type { Terminal } from '@xterm/xterm'
import { DIAGNOSTIC_SCOPES, writeDiagnosticLog } from '../../lib/diagnostic-log'
import { t } from '../../i18n'

const LINE_DELAY_MS = 250

export function splitTerminalPaste(text: string) {
  // Preserve whether the last line had a terminator and send one Enter per original line break.
  return text.replace(/\r\n|\n/g, '\r').match(/[^\r]*\r|[^\r]+$/g) ?? []
}

const csi = new RegExp(String.fromCharCode(27) + '\\[[0-?]*[ -/]*[@-~]', 'g')

// A question, pager or error must take precedence over a prompt in the same read.
type DeviceReply = {
  prompt: string
  view?: boolean
  blocked?: 'pager' | 'output-gap' | 'interactive' | 'cli-error'
}

export function deviceReply(text: string): DeviceReply {
  const visible = text.replace(csi, '').replaceAll('\x08', '')
  if (/\[fileterm: window display skipped/i.test(visible)) return { blocked: 'output-gap', prompt: '' }
  if (/--\s*more(?:\s*--|\b)/i.test(visible)) return { blocked: 'pager', prompt: '' }
  if (
    /(?:^|[\r\n])[ \t]*(?:%[ \t]*(?:invalid|incomplete|ambiguous|unknown|unrecognized|too many parameters|wrong parameter|error|failed|denied|authorization failed)\b|error\s*:)/i.test(
      visible
    )
  )
    return { blocked: 'cli-error', prompt: '' }
  if (
    /(?:password|passphrase|username|login|密码|用户名)\s*[:：]\s*$|[[(]\s*(?:confirm|y\/n|yes\/no|y\/n\/q)\s*[\])]\s*[:?]?\s*$/im.test(
      visible
    )
  )
    return { blocked: 'interactive', prompt: '' }
  const line =
    visible
      .split(/[\r\n]/)
      .at(-1)
      ?.trim() ?? ''
  const ios = /^([\w.:/@-]+)(?:\([^()\s]+\))*[>#]$/.exec(line)
  const vrp = /^<([^<>\s]+)>$|^\[[~*]?([^\][\s]+)\]$/.exec(line)
  const prompt = ios?.[1] ?? vrp?.[1] ?? vrp?.[2] ?? ''
  return { view: !!vrp?.[2], prompt: /^\[(?:ok|done|failed|error)\]$/i.test(line) ? '' : prompt }
}

export async function sendTerminalPasteLines(
  text: string,
  write: (line: string) => Promise<void>,
  canSend: () => boolean,
  wait = () => new Promise<void>((resolve) => setTimeout(resolve, LINE_DELAY_MS)),
  guard?: DeviceReply & { subscribe(observe: (chunk: string) => void): () => void }
) {
  const lines = splitTerminalPaste(text)
  let tail = ''
  let blocked: DeviceReply['blocked']
  let readyAt = Infinity
  const unsubscribe = guard?.subscribe((chunk) => {
    const reply = tail + chunk
    const { blocked: stop, prompt, view } = deviceReply(reply)
    blocked ||= stop
    // VRP and Comware append the current view to the system name.
    const sameDevice =
      prompt &&
      (prompt === guard.prompt ||
        (view && prompt.startsWith(guard.prompt + '-')) ||
        (guard.prompt && guard.view && guard.prompt.startsWith(prompt + '-')))
    readyAt = sameDevice ? performance.now() + 100 : Infinity
    tail = reply.slice(-1024)
  })
  try {
    for (let index = 0; index < lines.length; index++) {
      if (!canSend()) return 'interrupted'
      tail = ''
      readyAt = Infinity
      await write(lines[index])
      if (index + 1 === lines.length) break
      const deadline = performance.now() + 10_000
      do {
        await wait()
        if (!canSend()) return 'interrupted'
        if (!guard) break
        if (blocked) return blocked
        if (performance.now() >= deadline) return 'prompt-timeout'
      } while (performance.now() < readyAt)
    }
    return 'complete'
  } finally {
    unsubscribe?.()
  }
}

export function useNetworkDevicePaste({
  protocol,
  enabled,
  tabId,
  revision,
  hostRef,
  terminalRef,
  canSend
}: {
  protocol: 'ssh' | 'serial'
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
    const start = performance.now()
    let written = 0
    const report = (
      outcome: Awaited<ReturnType<typeof sendTerminalPasteLines>> | 'no-initial-prompt' | 'write-failed'
    ) =>
      writeDiagnosticLog(
        outcome === 'complete' || outcome === 'interrupted' ? 'INFO' : 'WARN',
        DIAGNOSTIC_SCOPES.devicePaste,
        `tab=${tabId} protocol=${protocol} mode=${waitForPrompt ? 'prompt' : 'timed'} outcome=${outcome} written_lines=${written} elapsed_ms=${Math.round(performance.now() - start)}`
      )
    let initial: DeviceReply = { prompt: '' }
    if (action === 'lines' && waitForPrompt && terminal && text && state.current.canSend()) {
      const buffer = terminal.buffer.active
      const current = buffer.getLine(buffer.baseY + buffer.cursorY)?.translateToString(true) ?? ''
      initial = deviceReply(current)
      if (!initial.prompt) {
        report('no-initial-prompt')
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
      report('write-failed')
      terminal.writeln(t.terminalLinePasteFailed)
      return
    }
    const controller = new AbortController()
    pacing.current?.abort()
    pacing.current = controller
    void (async () => {
      try {
        const outcome = await sendTerminalPasteLines(
          text,
          async (line) => {
            await api.writeTerminal(tabId, line, undefined, revision)
            written++
          },
          () => !controller.signal.aborted && state.current.enabled && state.current.canSend(),
          undefined,
          waitForPrompt
            ? {
                ...initial,
                subscribe: (observe) =>
                  api.onTerminalData((payload) => {
                    if (payload.tabId === tabId) observe(payload.chunk)
                  })
              }
            : undefined
        )
        report(outcome)
        if (outcome === 'complete' || outcome === 'interrupted') return
      } catch {
        report('write-failed')
      } finally {
        if (pacing.current === controller) pacing.current = null
      }
      if (!controller.signal.aborted && state.current.canSend()) terminal.writeln(`\r\n${t.terminalLinePasteFailed}`)
    })()
  }

  const stopPaste = useCallback(() => pacing.current?.abort(), [])
  return { pendingPaste, pasteError, interceptPaste, resolvePaste, stopPaste }
}
