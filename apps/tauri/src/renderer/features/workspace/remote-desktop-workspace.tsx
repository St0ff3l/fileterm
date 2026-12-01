import './remote-desktop-workspace.css'
import { useEffect, useEffectEvent, useId, useRef, useState, type KeyboardEvent, type PointerEvent } from 'react'
import {
  RDP_DESKTOP_SCALES,
  DEFAULT_DESKTOP_FRAME_RATE,
  DESKTOP_FRAME_RATES,
  type DesktopInput,
  type RemoteDesktopProfile,
  type SessionSnapshot,
  type WorkspaceTab
} from '@fileterm/core'
import {
  applyRdpScale,
  readDesktopClipboard,
  readDesktopFrame,
  saveDesktopDisplay,
  sendDesktopInput
} from '../../../bridge/tauri-api'
import { Button } from '../../components/common/button/button'
import { DropdownSelect } from '../../components/common/dropdown-select/dropdown-select'
import { Input } from '../../components/common/input/input'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { formatMessage, localizeRemoteDesktopErrorText, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'
import { coalesceDesktopInput, desktopKey, desktopWheelDelta, drawDesktopFrame } from './desktop-input'
import { DesktopSessionStats, DesktopToolbarPopover, type DesktopFrameCounters } from './remote-desktop-toolbar-popover'

type KeyInput = Extract<DesktopInput, { kind: 'key' }>
type ResizeFeedback = { previousSize: string; status: 'waiting' | 'unchanged' }

const RESIZE_FEEDBACK_TIMEOUT_MS = 10_000
const RESOLUTION_PRESETS = [
  [1280, 800],
  [1600, 900],
  [1920, 1080],
  [1920, 1200],
  [2560, 1440],
  [3840, 2160]
] as const

export function RemoteDesktopWorkspace({
  tab,
  session,
  active,
  displaySettings,
  clipboardEnabled,
  reconnect,
  disconnect
}: {
  tab: WorkspaceTab
  session: SessionSnapshot
  active: boolean
  displaySettings: Pick<
    RemoteDesktopProfile,
    'desktopViewMode' | 'desktopResolution' | 'rdpDesktopScale' | 'desktopFrameRate'
  > | null
  clipboardEnabled: boolean
  reconnect(): Promise<void>
  disconnect(): Promise<void>
}) {
  const section = useRef<HTMLElement>(null)
  const canvas = useRef<HTMLCanvasElement>(null)
  const viewport = useRef<HTMLDivElement>(null)
  const textTrigger = useRef<HTMLButtonElement>(null)
  const textInput = useRef<HTMLInputElement>(null)
  const textFormId = useId()
  const generation = useRef(0)
  const counters = useRef<DesktopFrameCounters>({ generation: 0, frames: 0, bytes: 0, readMs: null })
  const keys = useRef(new Map<string, KeyInput>())
  const pointer = useRef({ x: 0, y: 0, buttons: 0 })
  const queue = useRef<Array<{ generation: number; input: DesktopInput; continuous: boolean }>>([])
  const inputFrame = useRef<number | null>(null)
  const sending = useRef(false)
  const lastAutomaticResize = useRef('')
  const [readOnly, setReadOnly] = useState(false)
  const [openPanel, setOpenPanel] = useState<'controls' | 'stats' | null>(null)
  const [scaleSavedForReconnect, setScaleSavedForReconnect] = useState(false)
  const displayMode = displaySettings?.desktopViewMode ?? 'fit'
  const frameRate =
    DESKTOP_FRAME_RATES.find((rate) => rate === displaySettings?.desktopFrameRate) ?? DEFAULT_DESKTOP_FRAME_RATE
  const savedResolution = displaySettings?.desktopResolution
  const preset = RESOLUTION_PRESETS.find(([width, height]) => savedResolution === `${width}x${height}`)
  const resolutionMode = savedResolution && (preset || savedResolution === 'follow') ? savedResolution : 'keep'
  const actual = displayMode === 'actual'
  const [expanded, setExpanded] = useState(false)
  const [nativeFullscreen, setNativeFullscreen] = useState(false)
  const [showTextInput, setShowTextInput] = useState(false)
  const [text, setText] = useState('')
  const textTooLarge = new TextEncoder().encode(text).length > 256
  const [remote, setRemote] = useState({ width: 0, height: 0 })
  const [view, setView] = useState({ width: 0, height: 0 })
  const horizontalScale = remote.width ? view.width / remote.width : 1
  const verticalScale = remote.height ? view.height / remote.height : 1
  const scale = actual || !remote.width || !remote.height ? 1 : Math.min(1, horizontalScale, verticalScale)
  const stretch = displayMode === 'stretch'
  const displayScale = stretch
    ? `${Math.round(horizontalScale * 100)}% × ${Math.round(verticalScale * 100)}%`
    : `${Math.round(scale * 100)}%`
  const [ready, setReady] = useState(false)
  const [resizeFeedback, setResizeFeedback] = useState<ResizeFeedback | null>(null)
  const [error, setError] = useState('')
  const [pending, setPending] = useState(false)
  const isRdp = tab.sessionType === 'rdp'
  const remoteSize = `${remote.width} × ${remote.height}`
  const disconnectSummary = session.summary.trim()
  const remoteHost = (session.accessHost ?? '').replace(/:\d+$/, '')
  const isAddressSummary =
    remoteHost.length > 0 && (disconnectSummary === remoteHost || disconnectSummary.endsWith(`@${remoteHost}`))
  const hasDisconnectDetail =
    disconnectSummary.length > 0 &&
    !isAddressSummary &&
    !/^(?:remote desktop\s+)?(?:disconnected|连接已断开)$/i.test(disconnectSummary)
  const disconnectDetail = hasDisconnectDetail
    ? localizeRemoteDesktopErrorText(disconnectSummary, session.accessHost)
    : tab.status === 'error'
      ? t.desktopConnectionFailedDescription
      : t.desktopDisconnectedDescription
  const disconnectTitle = tab.status === 'error' ? t.desktopConnectionFailedTitle : t.desktopDisconnectedTitle
  const fullscreenLabel = expanded || nativeFullscreen ? t.desktopExitFullscreen : t.desktopFullscreen

  useEffect(() => {
    if (!resizeFeedback) return
    if (!active || !ready || !session.connected || resizeFeedback.previousSize !== remoteSize) {
      setResizeFeedback(null)
      return
    }
    const waiting = resizeFeedback.status === 'waiting'
    const timer = window.setTimeout(
      () => {
        setResizeFeedback((current) =>
          current === resizeFeedback ? (waiting ? { ...resizeFeedback, status: 'unchanged' } : null) : current
        )
      },
      waiting ? RESIZE_FEEDBACK_TIMEOUT_MS : 4000
    )
    return () => window.clearTimeout(timer)
  }, [active, ready, remoteSize, resizeFeedback, session.connected])

  useEffect(() => {
    const syncFullscreen = () => setNativeFullscreen(document.fullscreenElement === section.current)
    document.addEventListener('fullscreenchange', syncFullscreen)
    return () => document.removeEventListener('fullscreenchange', syncFullscreen)
  }, [])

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
      if (event.key === 'Escape' && !event.defaultPrevented && event.target !== canvas.current) setExpanded(false)
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [expanded])

  useEffect(() => {
    if (showTextInput) textInput.current?.focus()
  }, [showTextInput])

  function flushInput() {
    if (inputFrame.current !== null) {
      window.cancelAnimationFrame(inputFrame.current)
      inputFrame.current = null
    }
    if (sending.current) return
    const buffered = queue.current
    sending.current = true
    void (async () => {
      try {
        while (buffered.length && inputFrame.current === null) {
          const next = buffered.shift()
          if (!next || next.generation !== generation.current) continue
          try {
            await sendDesktopInput(tab.id, next.generation, next.input)
          } catch (error) {
            if (String(error).includes('Remote desktop input busy')) {
              // A timed-out input never reached Rust. Still attempt the rest, including releases.
              setError(t.desktopInputBusy)
              continue
            }
            throw error
          }
        }
      } catch (error) {
        buffered.length = 0
        setResizeFeedback(null)
        setError(String(error))
      } finally {
        sending.current = false
      }
    })()
  }

  function send(input: DesktopInput, release = false, continuous = false) {
    const id = generation.current
    if (!id || (!release && (!active || readOnly || !session.connected))) return false
    const buffered = queue.current
    const previous = buffered.at(-1)
    const merged =
      continuous && previous?.continuous && previous.generation === id
        ? coalesceDesktopInput(previous.input, input, isRdp)
        : undefined
    if (merged && previous) {
      previous.input = merged
    } else {
      if (!release && buffered.length >= 64) {
        if (continuous) return false
        const olderMotion = buffered.findIndex((item) => item.continuous)
        if (olderMotion === -1) {
          setError(t.desktopInputBusy)
          return false
        }
        buffered.splice(olderMotion, 1)
      }
      buffered.push({ generation: id, input, continuous })
    }
    if (!continuous) flushInput()
    else if (inputFrame.current === null) {
      inputFrame.current = window.requestAnimationFrame(flushInput)
    }
    return true
  }

  function releaseInput() {
    // Discard queued motion when focus leaves, then send releases in order.
    for (let i = queue.current.length - 1; i >= 0; i--) {
      if (queue.current[i].continuous) queue.current.splice(i, 1)
    }
    for (const key of keys.current.values()) send({ ...key, down: false }, true)
    keys.current.clear()
    if (pointer.current.buttons) {
      pointer.current.buttons = 0
      send({ kind: 'pointer', ...pointer.current }, true)
    }
    if (inputFrame.current !== null) flushInput()
  }

  function requestResolution(width: number, height: number) {
    if (resizeFeedback?.status === 'waiting' || (remote.width === width && remote.height === height)) return
    if (send({ kind: 'resize', width, height })) setResizeFeedback({ previousSize: remoteSize, status: 'waiting' })
  }

  const resizeAutomatically = useEffectEvent(() => {
    if (!preset && (!view.width || !view.height)) return
    const [width, height] = preset ?? [
      Math.floor(Math.min(3840, Math.max(320, viewport.current?.offsetWidth ?? view.width)) / 2) * 2,
      Math.min(2160, Math.max(200, Math.round(viewport.current?.offsetHeight ?? view.height)))
    ]
    const requestKey = `${generation.current}:${width}:${height}`
    if (lastAutomaticResize.current === requestKey) return
    lastAutomaticResize.current = requestKey
    requestResolution(width, height)
  })
  const resizeWaiting = resizeFeedback?.status === 'waiting'
  useEffect(() => {
    if (resolutionMode === 'keep') {
      lastAutomaticResize.current = ''
      return
    }
    if (!active || !session.connected || !ready || readOnly || pending || resizeWaiting) return
    const timer = window.setTimeout(() => resizeAutomatically(), 250)
    return () => window.clearTimeout(timer)
  }, [resolutionMode, active, session.connected, ready, readOnly, pending, resizeWaiting, view.width, view.height])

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
    if (!active) setOpenPanel(null)
    if (!session.connected) {
      setScaleSavedForReconnect(false)
      setReady(false)
      setShowTextInput(false)
      generation.current = 0
    }
  }, [active, session.connected])

  const frameInterval = useEffectEvent(() => 1000 / frameRate)
  useEffect(() => {
    if (!active || !session.connected) return
    let stopped = false
    let timer = 0
    let full = true
    setError('')
    const update = async () => {
      const started = performance.now()
      try {
        const data = await readDesktopFrame(tab.id, generation.current, full)
        if (stopped) return
        const readMs = performance.now() - started
        if (canvas.current && data.byteLength) {
          const next = drawDesktopFrame(canvas.current, data)
          if (next !== generation.current) {
            keys.current.clear()
            pointer.current.buttons = 0
          }
          if (counters.current.generation !== next) counters.current = { generation: next, frames: 0, bytes: 0, readMs }
          counters.current.frames += 1
          counters.current.bytes += data.byteLength
          counters.current.readMs = readMs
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
      if (!stopped) {
        timer = window.setTimeout(
          () => void update(),
          Math.max(0, Math.ceil(frameInterval() - (performance.now() - started)))
        )
      }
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
    const next = {
      ...coords(target, event.clientX, event.clientY),
      buttons: (bits & 1) | ((bits & 2) << 1) | ((bits & 4) >> 1)
    }
    const previous = pointer.current
    const continuous = event.type === 'pointermove' && previous.buttons === next.buttons
    if (continuous && previous.x === next.x && previous.y === next.y) return
    pointer.current = next
    send({ kind: 'pointer', ...next }, event.type === 'pointerup', continuous)
  }

  function submitText() {
    if (!text || textTooLarge || !send({ kind: 'text', text })) return
    setText('')
    setShowTextInput(false)
    setError('')
    canvas.current?.focus()
  }

  function closeTextInput() {
    setShowTextInput(false)
    textTrigger.current?.focus()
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
        <DesktopToolbarPopover
          label={t.desktopControlCenter}
          icon={<MaterialIcon name="tune" />}
          open={openPanel === 'controls'}
          setOpen={(open) =>
            setOpenPanel((previous) => (open ? 'controls' : previous === 'controls' ? null : previous))
          }
        >
          {(portalContainer) => (
            <div className="remote-desktop-display-controls">
              <span>{t.desktopDisplayMode}</span>
              <DropdownSelect
                ariaLabel={t.desktopDisplayMode}
                portalContainer={portalContainer}
                menuWidth="auto"
                value={displayMode}
                disabled={!displaySettings || pending}
                options={[
                  { value: 'fit', label: t.desktopFit },
                  { value: 'actual', label: t.desktopActual },
                  { value: 'stretch', label: t.desktopStretch }
                ]}
                onChange={(value) => {
                  if (value === 'fit' || value === 'actual' || value === 'stretch') {
                    void action(() => saveDesktopDisplay(tab.profileId, { viewMode: value }))
                  }
                }}
              />
              <span>{t.desktopRemoteResolution}</span>
              <DropdownSelect
                ariaLabel={t.desktopRemoteResolution}
                portalContainer={portalContainer}
                menuWidth="auto"
                disabled={!displaySettings || pending || readOnly || resizeWaiting}
                value={resolutionMode}
                options={[
                  { value: 'keep', label: t.desktopKeepResolution },
                  { value: 'follow', label: t.desktopFollowWindow },
                  ...RESOLUTION_PRESETS.map(([width, height]) => ({
                    value: `${width}x${height}`,
                    label: `${width} × ${height}`
                  }))
                ]}
                onChange={(value) => {
                  lastAutomaticResize.current = ''
                  void action(() => saveDesktopDisplay(tab.profileId, { resolution: value }))
                }}
              />
              {isRdp && (
                <>
                  <span>{t.desktopWindowsScale}</span>
                  <DropdownSelect
                    ariaLabel={t.desktopWindowsScale}
                    portalContainer={portalContainer}
                    menuWidth="auto"
                    disabled={!displaySettings || pending || readOnly || resizeWaiting || (session.connected && !ready)}
                    value={String(displaySettings?.rdpDesktopScale ?? 0)}
                    options={[
                      { value: '0', label: t.desktopWindowsScaleDefault },
                      ...RDP_DESKTOP_SCALES.map((scale) => ({
                        value: String(scale),
                        label: formatMessage(t.desktopWindowsScalePercent, { scale: String(scale) })
                      }))
                    ]}
                    onChange={(value) => {
                      void action(async () => {
                        const scale = Number(value)
                        const sessionGeneration = generation.current
                        setScaleSavedForReconnect(false)
                        await saveDesktopDisplay(tab.profileId, { rdpScale: scale })
                        if (!session.connected || generation.current !== sessionGeneration) return
                        const applied = await applyRdpScale(tab.id, sessionGeneration, scale).catch(() => false)
                        if (generation.current === sessionGeneration) setScaleSavedForReconnect(!applied)
                      })
                    }}
                  />
                </>
              )}
              <span>{t.desktopFrameRate}</span>
              <DropdownSelect
                ariaLabel={t.desktopFrameRate}
                portalContainer={portalContainer}
                menuWidth="auto"
                disabled={!displaySettings || pending}
                value={String(frameRate)}
                options={DESKTOP_FRAME_RATES.map((rate) => ({
                  value: String(rate),
                  label: formatMessage(t.desktopFrameRateLimit, { rate: String(rate) })
                }))}
                onChange={(value) => {
                  const rate = DESKTOP_FRAME_RATES.find((option) => String(option) === value)
                  if (rate) void action(() => saveDesktopDisplay(tab.profileId, { frameRate: rate }))
                }}
              />
            </div>
          )}
        </DesktopToolbarPopover>
        <DesktopToolbarPopover
          label={t.desktopSessionStats}
          icon={<MaterialIcon name="dashboard" />}
          open={openPanel === 'stats'}
          setOpen={(open) => setOpenPanel((previous) => (open ? 'stats' : previous === 'stats' ? null : previous))}
        >
          {() => (
            <DesktopSessionStats
              counters={counters}
              connected={Boolean(session.connected && ready)}
              resolution={remoteSize}
              scale={displayScale}
              limit={frameRate}
            />
          )}
        </DesktopToolbarPopover>
        {ready && (
          <span className="remote-desktop-display-status">
            {formatMessage(t.desktopDisplayStatus, { size: remoteSize, scale: displayScale })}
          </span>
        )}
        <Button
          size="sm"
          variant="ghost"
          className="remote-desktop-tool"
          aria-label={fullscreenLabel}
          title={fullscreenLabel}
          icon={<MaterialIcon name={expanded || nativeFullscreen ? 'close_fullscreen' : 'open_in_full'} />}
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
        />
        <Button
          size="sm"
          variant="ghost"
          aria-pressed={readOnly}
          icon={<AppIcon name="eye" />}
          onClick={() => {
            releaseInput()
            if (!readOnly) setShowTextInput(false)
            setReadOnly((value) => !value)
          }}
        >
          {t.desktopViewOnly}
        </Button>
        <Button size="sm" type="button" disabled={!ready || !session.connected || readOnly} onClick={ctrlAltDelete}>
          Ctrl+Alt+Del
        </Button>
        <Button
          ref={textTrigger}
          size="sm"
          variant="ghost"
          disabled={!ready || !session.connected || readOnly}
          aria-expanded={showTextInput}
          aria-controls={showTextInput ? textFormId : undefined}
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
      {error && (
        <div className="remote-desktop-notice" role="alert">
          {error}
        </div>
      )}
      <div ref={viewport} className={`remote-desktop-viewport ${actual ? 'is-actual' : ''}`}>
        {scaleSavedForReconnect && session.connected && (
          <span className="remote-desktop-resize-feedback remote-desktop-scale-feedback" role="status">
            {t.desktopWindowsScaleReconnect}
          </span>
        )}
        {resizeFeedback && (
          <span className="remote-desktop-resize-feedback" role="status">
            {resizeFeedback.status === 'waiting' ? t.desktopResizeWaiting : t.desktopResizeUnchanged}
          </span>
        )}
        {(!session.connected || !ready) && (
          <div
            className={`remote-desktop-status${!session.connected && tab.status !== 'connecting' ? ' is-disconnected' : ''}`}
            role={!session.connected && tab.status !== 'connecting' ? 'alert' : 'status'}
          >
            {session.connected ? (
              t.desktopWaitingFrame
            ) : tab.status === 'connecting' ? (
              t.desktopConnecting
            ) : (
              <div className="remote-desktop-disconnect-card">
                <MaterialIcon name="error" className="remote-desktop-disconnect-icon" />
                <div className="remote-desktop-disconnect-copy">
                  <strong>{disconnectTitle}</strong>
                  <p>{disconnectDetail}</p>
                </div>
              </div>
            )}
          </div>
        )}
        <canvas
          ref={canvas}
          style={{
            width: stretch ? view.width : Math.floor(remote.width * scale),
            height: stretch ? view.height : Math.floor(remote.height * scale)
          }}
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
            const rawDelta = -(horizontal ? event.deltaX : event.deltaY)
            const delta = desktopWheelDelta(rawDelta, event.deltaMode, isRdp)
            if (delta)
              send(
                { kind: 'scroll', ...coords(event.currentTarget, event.clientX, event.clientY), delta, horizontal },
                false,
                isRdp
              )
          }}
        />
      </div>
      {showTextInput && ready && session.connected && !readOnly && (
        <form
          className="remote-desktop-text-input"
          id={textFormId}
          aria-label={t.desktopTypeText}
          onSubmit={(event) => {
            event.preventDefault()
            submitText()
          }}
          onKeyDown={(event) => {
            if (event.key === 'Enter' && event.nativeEvent.isComposing) event.preventDefault()
            if (event.key === 'Escape') {
              event.stopPropagation()
              if (!event.nativeEvent.isComposing) {
                event.preventDefault()
                closeTextInput()
              }
            }
          }}
        >
          <div className="remote-desktop-text-input-row">
            <Input
              ref={textInput}
              sizeVariant="sm"
              aria-label={t.desktopTypeText}
              aria-invalid={textTooLarge || undefined}
              aria-describedby={textTooLarge ? `${textFormId}-limit` : undefined}
              placeholder={t.desktopTypeTextPlaceholder}
              value={text}
              onChange={(event) => setText(event.target.value)}
            />
            <Button size="sm" type="submit" variant="primary" disabled={!text || textTooLarge}>
              {t.desktopTypeSend}
            </Button>
            <CloseButton size="compact" onClick={closeTextInput} />
          </div>
          {textTooLarge && (
            <div id={`${textFormId}-limit`} className="remote-desktop-text-limit" role="status">
              {t.desktopTextTooLarge}
            </div>
          )}
        </form>
      )}
    </section>
  )
}
