import './remote-desktop-workspace.css'
import { useEffect, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import type { DesktopInput, SessionSnapshot, WorkspaceTab } from '@fileterm/core'
import { readDesktopClipboard, readDesktopFrame, sendDesktopInput } from '../../../bridge/tauri-api'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'
import { desktopKey, drawDesktopFrame } from './desktop-input'

type KeyInput = Extract<DesktopInput, { kind: 'key' }>

export function RemoteDesktopWorkspace({
  tab,
  session,
  active,
  clipboardEnabled,
  reconnect,
  disconnect
}: {
  tab: WorkspaceTab
  session: SessionSnapshot
  active: boolean
  clipboardEnabled: boolean
  reconnect(): Promise<void>
  disconnect(): Promise<void>
}) {
  const section = useRef<HTMLElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const viewport = useRef<HTMLDivElement>(null)
  const generation = useRef(0)
  const keys = useRef(new Map<string, KeyInput>())
  const pointer = useRef({ x: 0, y: 0, buttons: 0 })
  const queue = useRef<Array<{ generation: number; input: DesktopInput }>>([])
  const sending = useRef(false)
  const [readOnly, setReadOnly] = useState(false)
  const [actual, setActual] = useState(false)
  const [expanded, setExpanded] = useState(false)
  const [showTextInput, setShowTextInput] = useState(false)
  const [text, setText] = useState('')
  const [remote, setRemote] = useState({ width: 0, height: 0 })
  const [view, setView] = useState({ width: 0, height: 0 })
  const scale =
    actual || !remote.width || !remote.height ? 1 : Math.min(view.width / remote.width, view.height / remote.height)
  const [ready, setReady] = useState(false)
  const [error, setError] = useState('')
  const [pending, setPending] = useState(false)
  const isRdp = tab.sessionType === 'rdp'

  useEffect(() => {
    const element = viewport.current
    if (!element) return
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setView({ width: entry.contentRect.width, height: entry.contentRect.height })
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  useEffect(() => {
    if (!expanded) return
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape' && event.target !== canvas.current) setExpanded(false)
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [expanded])

  function send(input: DesktopInput, release = false) {
    const id = generation.current
    if (!id || (!release && (!active || readOnly || !session.connected))) return
    const buffered = queue.current
    if (input.kind === 'pointer' && buffered.at(-1)?.input.kind === 'pointer') {
      const previous = buffered.at(-1)?.input
      if (previous?.kind === 'pointer' && previous.buttons === input.buttons) buffered.pop()
    }
    if (!release && buffered.length >= 64) {
      setError(t.desktopInputBusy)
      return
    }
    buffered.push({ generation: id, input })
    if (sending.current) return
    sending.current = true
    void (async () => {
      try {
        while (buffered.length) {
          const next = buffered.shift()
          if (next && next.generation === generation.current) {
            await sendDesktopInput(tab.id, next.generation, next.input)
          }
        }
      } catch (error) {
        buffered.length = 0
        setError(String(error))
      } finally {
        sending.current = false
      }
    })()
  }

  function releaseInput() {
    for (const key of keys.current.values()) send({ ...key, down: false }, true)
    keys.current.clear()
    if (pointer.current.buttons) {
      pointer.current.buttons = 0
      send({ kind: 'pointer', ...pointer.current }, true)
    }
  }

  const onRelease = useRef(releaseInput)
  onRelease.current = releaseInput
  useEffect(() => {
    const release = () => onRelease.current()
    window.addEventListener('blur', release)
    return () => {
      window.removeEventListener('blur', release)
      release()
    }
  }, [])
  useEffect(() => {
    if (!active || !session.connected) onRelease.current()
    if (!session.connected) {
      setReady(false)
      setShowTextInput(false)
      generation.current = 0
    }
  }, [active, session.connected])

  useEffect(() => {
    if (!active || !session.connected) return
    let stopped = false
    let timer = 0
    let full = true
    setError('')
    const update = async () => {
      try {
        const data = await readDesktopFrame(tab.id, generation.current, full)
        if (stopped) return
        if (canvas.current && data.byteLength) {
          const next = drawDesktopFrame(canvas.current, data)
          if (next !== generation.current) {
            keys.current.clear()
            pointer.current.buttons = 0
          }
          const { width, height } = canvas.current
          setRemote((previous) =>
            previous.width === width && previous.height === height ? previous : { width, height }
          )
          generation.current = next
          full = false
          setReady(true)
        }
      } catch (error) {
        if (!stopped) setError(String(error))
        return
      }
      if (!stopped) timer = window.setTimeout(() => void update(), 40)
    }
    void update()
    return () => {
      stopped = true
      window.clearTimeout(timer)
    }
  }, [active, session.connected, tab.id])

  async function action(run: () => Promise<void>) {
    if (pending) return
    setPending(true)
    setError('')
    try {
      await run()
    } catch (error) {
      setError(String(error))
    } finally {
      setPending(false)
    }
  }

  function key(event: KeyboardEvent<HTMLCanvasElement>, down: boolean) {
    if (readOnly || event.nativeEvent.isComposing || (event.metaKey && ['KeyQ', 'KeyW', 'KeyM'].includes(event.code)))
      return
    if (event.code === 'Escape' && event.shiftKey) {
      if (down) {
        event.currentTarget.blur()
        setExpanded(false)
      }
      event.preventDefault()
      return
    }
    const value = down ? desktopKey(event.code, event.key, true) : keys.current.get(event.code)
    if (!value || (isRdp ? !value.code : !value.keysym)) return
    event.preventDefault()
    event.stopPropagation()
    if (down) keys.current.set(event.code, value)
    else keys.current.delete(event.code)
    send({ ...value, down }, !down)
  }

  function coords(element: HTMLCanvasElement, clientX: number, clientY: number) {
    const rect = element.getBoundingClientRect()
    return {
      x: Math.max(0, Math.min(element.width - 1, Math.floor(((clientX - rect.left) * element.width) / rect.width))),
      y: Math.max(0, Math.min(element.height - 1, Math.floor(((clientY - rect.top) * element.height) / rect.height)))
    }
  }

  function mouse(event: PointerEvent<HTMLCanvasElement>) {
    if (readOnly || !ready) return
    const { currentTarget: target } = event
    if (event.type === 'pointerdown') {
      target.focus()
      target.setPointerCapture(event.pointerId)
    }
    const bits = event.buttons
    pointer.current = {
      ...coords(target, event.clientX, event.clientY),
      buttons: (bits & 1) | ((bits & 2) << 1) | ((bits & 4) >> 1)
    }
    send({ kind: 'pointer', ...pointer.current })
  }

  function submitText() {
    if (!text || new TextEncoder().encode(text).length > 256) {
      setError(t.desktopTextTooLarge)
      return
    }
    send({ kind: 'text', text })
    setText('')
    setShowTextInput(false)
    setError('')
    canvas.current?.focus()
  }

  function ctrlAltDelete() {
    const combo = [
      desktopKey('ControlLeft', 'Control', true),
      desktopKey('AltLeft', 'Alt', true),
      desktopKey('Delete', 'Delete', true)
    ]
    combo.forEach((input) => send(input))
    combo.reverse().forEach((input) => send({ ...input, down: false }))
    canvas.current?.focus()
  }

  return (
    <section ref={section} className={`remote-desktop${expanded ? ' is-expanded' : ''}`} aria-label={tab.title}>
      <div className="remote-desktop-toolbar">
        <strong>{tab.sessionType.toUpperCase()}</strong>
        <Button size="sm" type="button" aria-pressed={actual} onClick={() => setActual((value) => !value)}>
          {actual ? t.desktopFit : t.desktopActual}
        </Button>
        <Button
          size="sm"
          type="button"
          disabled={!ready}
          onClick={() =>
            void action(async () => {
              if (document.fullscreenElement) await document.exitFullscreen()
              else if (expanded) setExpanded(false)
              else {
                try {
                  if (!section.current?.requestFullscreen) throw new Error()
                  await section.current.requestFullscreen()
                } catch {
                  setExpanded(true)
                }
              }
            })
          }
        >
          {t.desktopFullscreen}
        </Button>
        <Button
          size="sm"
          type="button"
          aria-pressed={readOnly}
          onClick={() => {
            releaseInput()
            setReadOnly((value) => !value)
          }}
        >
          {t.desktopViewOnly}
        </Button>
        <Button size="sm" type="button" disabled={!ready || !session.connected || readOnly} onClick={ctrlAltDelete}>
          Ctrl+Alt+Del
        </Button>
        {isRdp && (
          <Button
            size="sm"
            type="button"
            disabled={!ready || readOnly}
            onClick={() => {
              const view = canvas.current?.parentElement
              if (view)
                send({
                  kind: 'resize',
                  width: Math.min(3840, Math.max(320, view.clientWidth)),
                  height: Math.min(2160, Math.max(200, view.clientHeight))
                })
            }}
          >
            {t.desktopResize}
          </Button>
        )}
        <Button
          size="sm"
          disabled={!ready || readOnly}
          aria-expanded={showTextInput}
          onClick={() => setShowTextInput((value) => !value)}
        >
          {t.desktopTypeText}
        </Button>
        {clipboardEnabled && (
          <>
            <Button
              size="sm"
              type="button"
              disabled={!ready || !session.connected || readOnly}
              onClick={() =>
                void action(async () => {
                  const clipboard = await window.fileterm?.readClipboardText()
                  if (!clipboard) return
                  if (new TextEncoder().encode(clipboard).length > 16 * 1024)
                    throw new Error(t.desktopClipboardTooLarge)
                  send({ kind: 'clipboard', text: clipboard })
                })
              }
            >
              {t.desktopSendText}
            </Button>
            <Button
              size="sm"
              type="button"
              disabled={!ready || !session.connected}
              onClick={() =>
                void action(async () => {
                  const text = await readDesktopClipboard(tab.id, generation.current)
                  if (text === null) throw new Error(t.desktopClipboardUnavailable)
                  await window.fileterm?.writeClipboardText(text)
                })
              }
            >
              {t.desktopReceiveText}
            </Button>
          </>
        )}
        <span className="remote-desktop-toolbar-spacer" />
        <Button
          size="sm"
          type="button"
          disabled={pending || tab.status === 'connecting'}
          onClick={() => {
            releaseInput()
            void action(async () => {
              setReady(false)
              await (session.connected ? disconnect() : reconnect())
            })
          }}
        >
          {session.connected ? t.desktopDisconnect : t.desktopReconnect}
        </Button>
      </div>
      {showTextInput && (
        <div className="remote-desktop-text-input">
          <input
            aria-label={t.desktopTypeText}
            placeholder={t.desktopTypeText}
            value={text}
            onChange={(event) => setText(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !event.nativeEvent.isComposing) submitText()
            }}
          />
          <Button size="sm" disabled={!text || readOnly} onClick={submitText}>
            {t.desktopTypeSend}
          </Button>
        </div>
      )}
      {error && (
        <div className="remote-desktop-notice" role="alert">
          {error}
        </div>
      )}
      <div ref={viewport} className={`remote-desktop-viewport ${actual ? 'is-actual' : ''}`}>
        {(!session.connected || !ready) && (
          <div className="remote-desktop-status" role="status">
            {session.connected ? t.desktopWaitingFrame : session.summary}
          </div>
        )}
        <canvas
          ref={canvas}
          style={{ width: Math.floor(remote.width * scale), height: Math.floor(remote.height * scale) }}
          hidden={!ready || !session.connected}
          tabIndex={readOnly ? -1 : 0}
          aria-label={t.desktopCanvasLabel}
          onKeyDown={(event) => key(event, true)}
          onKeyUp={(event) => key(event, false)}
          onBlur={releaseInput}
          onLostPointerCapture={() => {
            if (pointer.current.buttons) releaseInput()
          }}
          onPointerDown={mouse}
          onPointerUp={mouse}
          onPointerMove={mouse}
          onPointerCancel={releaseInput}
          onPaste={(event) => {
            if (!clipboardEnabled || readOnly) return
            const text = event.clipboardData.getData('text/plain')
            if (new TextEncoder().encode(text).length <= 16 * 1024) send({ kind: 'clipboard', text })
            else setError(t.desktopClipboardTooLarge)
            event.preventDefault()
          }}
          onContextMenu={(event) => event.preventDefault()}
          onWheel={(event) => {
            if (readOnly || !ready || actual) return
            const horizontal = Math.abs(event.deltaX) > Math.abs(event.deltaY)
            const delta = horizontal ? event.deltaX : event.deltaY
            if (delta)
              send({
                kind: 'scroll',
                ...coords(event.currentTarget, event.clientX, event.clientY),
                delta: delta < 0 ? 120 : -120,
                horizontal
              })
          }}
        />
      </div>
    </section>
  )
}
