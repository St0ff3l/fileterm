import './remote-desktop-workspace.css'
import { useCallback, useEffect, useEffectEvent, useId, useRef, useState } from 'react'
import {
  DEFAULT_DESKTOP_FRAME_RATE,
  DESKTOP_FRAME_RATES,
  type RdpMonitorLayoutMode,
  type RdpSharedFolder,
  type RemoteDesktopProfile,
  type SessionSnapshot,
  type WorkspaceTab
} from '@fileterm/core'
import {
  addRdpSharedFolder,
  applyRdpMonitorLayout,
  applyRdpScale,
  copyDesktopScreenshot,
  listRdpSharedFolders,
  probeTopologyServices,
  removeRdpSharedFolder,
  saveDesktopDisplay,
  saveDesktopScreenshot
} from '../../../bridge/tauri-api'
import { Button } from '../../components/common/button/button'
import { Input } from '../../components/common/input/input'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { localizeRemoteDesktopErrorText, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'
import { desktopWheelDelta } from './desktop-input'
import {
  RemoteDesktopToolbar,
  type DesktopMonitorView,
  type DesktopToolbarPanel,
  type RemoteDesktopToolbarAction
} from './remote-desktop-toolbar'
import { DESKTOP_DISPLAY_PRESETS } from './remote-desktop-toolbar-menus'
import type { DesktopFrameCounters } from './remote-desktop-toolbar-popover'
import { useDesktopAudio } from './use-desktop-audio'
import { useDesktopClipboard } from './use-desktop-clipboard'
import { useDesktopFrameLoop } from './use-desktop-frame-loop'
import { useDesktopInput, type DesktopKeyInput, type DesktopResizeFeedback } from './use-desktop-input'

const RESIZE_FEEDBACK_TIMEOUT_MS = 10_000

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
    | 'host'
    | 'port'
    | 'desktopViewMode'
    | 'desktopResolution'
    | 'rdpDesktopScale'
    | 'desktopFrameRate'
    | 'desktopRetinaScale'
    | 'desktopMapCmdToCtrl'
    | 'rdpMonitorLayout'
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
  const counters = useRef<DesktopFrameCounters>({
    generation: 0,
    frames: 0,
    bytes: 0,
    readMs: null,
    drawMs: null
  })
  const keys = useRef(new Map<string, DesktopKeyInput>())
  const pointer = useRef({ x: 0, y: 0, buttons: 0 })
  const lastAutomaticResize = useRef('')
  const [readOnly, setReadOnly] = useState(false)
  const [selectedMonitor, setSelectedMonitor] = useState<DesktopMonitorView>('all')
  const [openPanel, setOpenPanel] = useState<DesktopToolbarPanel>(null)
  const [scaleSavedForReconnect, setScaleSavedForReconnect] = useState(false)
  const [captureShortcuts, setCaptureShortcuts] = useState(false)
  const [showShortcutHint, setShowShortcutHint] = useState(false)
  const [hostLatencyMs, setHostLatencyMs] = useState<number | null>(null)
  const [audioVolume, setAudioVolume] = useState(100)
  const [audioMuted, setAudioMuted] = useState(false)
  const [syncClipboard, setSyncClipboard] = useState(clipboardEnabled)
  const [sharedFolders, setSharedFolders] = useState<RdpSharedFolder[]>([])
  const [toastMessage, setToastMessage] = useState('')
  const [busyActions, setBusyActions] = useState<ReadonlySet<RemoteDesktopToolbarAction>>(() => new Set())
  const busyActionsRef = useRef(new Set<RemoteDesktopToolbarAction>())
  const actionQueue = useRef(Promise.resolve())
  const displayMode = displaySettings?.desktopViewMode ?? 'fit'
  const frameRate =
    DESKTOP_FRAME_RATES.find((rate) => rate === displaySettings?.desktopFrameRate) ?? DEFAULT_DESKTOP_FRAME_RATE
  const retinaScale = Boolean(displaySettings?.desktopRetinaScale)
  const mapCmdToCtrl = Boolean(displaySettings?.desktopMapCmdToCtrl)
  const monitorLayout: RdpMonitorLayoutMode = displaySettings?.rdpMonitorLayout ?? 'single'
  const savedResolution = displaySettings?.desktopResolution
  const preset = DESKTOP_DISPLAY_PRESETS.find(([width, height]) => savedResolution === `${width}x${height}`)
  const customSaved = savedResolution?.match(/^(\d+)x(\d+)$/)
  const customResolution: [number, number] | undefined = customSaved
    ? [Number(customSaved[1]), Number(customSaved[2])]
    : undefined
  const resolutionMode =
    savedResolution && (preset || customResolution || savedResolution === 'follow') ? savedResolution : 'keep'
  const actual = displayMode === 'actual'
  const [expanded, setExpanded] = useState(false)
  const [nativeFullscreen, setNativeFullscreen] = useState(false)
  const [showTextInput, setShowTextInput] = useState(false)
  const [text, setText] = useState('')
  const textTooLarge = new TextEncoder().encode(text).length > 256
  const [remote, setRemote] = useState({ width: 0, height: 0 })
  const [view, setView] = useState({ width: 0, height: 0 })
  const activeMonitor = tab.sessionType === 'rdp' && monitorLayout === 'dual' ? selectedMonitor : 'all'
  const monitorWidth = activeMonitor === 'all' ? remote.width : Math.max(1, Math.floor(remote.width / 2))
  const horizontalScale = monitorWidth ? view.width / monitorWidth : 1
  const verticalScale = remote.height ? view.height / remote.height : 1
  const scale = actual || !remote.width || !remote.height ? 1 : Math.min(1, horizontalScale, verticalScale)
  const stretch = displayMode === 'stretch'
  const renderedMonitorWidth = stretch ? view.width : Math.floor(monitorWidth * scale)
  const renderedCanvasWidth = stretch
    ? view.width * (activeMonitor === 'all' ? 1 : 2)
    : Math.floor(remote.width * scale)
  const renderedCanvasHeight = stretch ? view.height : Math.floor(remote.height * scale)
  const displayScale = stretch
    ? `${Math.round(horizontalScale * 100)}% × ${Math.round(verticalScale * 100)}%`
    : `${Math.round(scale * 100)}%`
  const [ready, setReady] = useState(false)
  const [resizeFeedback, setResizeFeedback] = useState<DesktopResizeFeedback | null>(null)
  const [error, setError] = useState('')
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

  const queueAction = useCallback((actionKey: RemoteDesktopToolbarAction, run: () => Promise<void>) => {
    if (busyActionsRef.current.has(actionKey)) return Promise.resolve()
    busyActionsRef.current.add(actionKey)
    setBusyActions(new Set(busyActionsRef.current))

    const queuedAction = actionQueue.current.then(async () => {
      setError('')
      try {
        await run()
      } catch (error) {
        setError(String(error))
      }
    })
    actionQueue.current = queuedAction.then(() => {
      busyActionsRef.current.delete(actionKey)
      setBusyActions(new Set(busyActionsRef.current))
    })
    return actionQueue.current
  }, [])

  const action = useCallback(
    (run: () => Promise<void>, actionKey: RemoteDesktopToolbarAction) => queueAction(actionKey, run),
    [queueAction]
  )

  const { send, releaseInput, key, coords, mouse, sendCombo, typeClipboard } = useDesktopInput({
    tabId: tab.id,
    isRdp,
    active,
    ready,
    connected: Boolean(session.connected),
    readOnly,
    captureShortcuts,
    mapCmdToCtrl,
    generation,
    canvas,
    keys,
    pointer,
    coordinateBounds:
      activeMonitor === 'all' || remote.width < 2
        ? null
        : activeMonitor === '1'
          ? { minX: 0, maxX: Math.floor(remote.width / 2) - 1 }
          : { minX: Math.floor(remote.width / 2), maxX: remote.width - 1 },
    setError,
    setResizeFeedback,
    setExpanded,
    onReleaseShortcutCapture: () => {
      setCaptureShortcuts(false)
      setShowShortcutHint(false)
    },
    action
  })

  function requestResolution(width: number, height: number) {
    if (resizeFeedback?.status === 'waiting' || (remote.width === width && remote.height === height)) return
    if (send({ kind: 'resize', width, height })) setResizeFeedback({ previousSize: remoteSize, status: 'waiting' })
  }

  const resizeAutomatically = useEffectEvent(() => {
    const resolved = preset ?? customResolution
    if (!resolved && (!view.width || !view.height)) return
    const factor = retinaScale ? Math.min(3, window.devicePixelRatio || 1) : 1
    const [width, height] = resolved ?? [
      Math.floor(Math.min(8192, Math.max(320, (viewport.current?.offsetWidth ?? view.width) * factor)) / 2) * 2,
      Math.min(4320, Math.max(200, Math.round((viewport.current?.offsetHeight ?? view.height) * factor)))
    ]
    const requestKey = `${generation.current}:${width}:${height}`
    if (lastAutomaticResize.current === requestKey) return
    lastAutomaticResize.current = requestKey
    requestResolution(width, height)
  })
  const resizeWaiting = resizeFeedback?.status === 'waiting'
  const resizeActionPending =
    busyActions.has('display-resolution') ||
    busyActions.has('retina-scale') ||
    busyActions.has('monitor-layout') ||
    busyActions.has('rdp-scale')
  useEffect(() => {
    if (resolutionMode === 'keep') {
      lastAutomaticResize.current = ''
      return
    }
    if (!active || !session.connected || !ready || readOnly || resizeActionPending || resizeWaiting) return
    const timer = window.setTimeout(() => resizeAutomatically(), 250)
    return () => window.clearTimeout(timer)
  }, [
    resolutionMode,
    retinaScale,
    active,
    session.connected,
    ready,
    readOnly,
    resizeActionPending,
    resizeWaiting,
    view.width,
    view.height
  ])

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
    if (!active) {
      setOpenPanel(null)
      setCaptureShortcuts(false)
    }
    if (!session.connected) {
      setScaleSavedForReconnect(false)
      setCaptureShortcuts(false)
      setReady(false)
      setShowTextInput(false)
      generation.current = 0
    }
  }, [active, session.connected])

  useEffect(() => {
    if (!showShortcutHint) return
    const timer = window.setTimeout(() => setShowShortcutHint(false), 4500)
    return () => window.clearTimeout(timer)
  }, [showShortcutHint])

  useEffect(() => {
    const host = displaySettings?.host?.trim()
    const port = displaySettings?.port
    if (!active || !session.connected || !ready || !host || !port) {
      setHostLatencyMs(null)
      return
    }
    let cancelled = false
    const probe = async () => {
      try {
        const results = await probeTopologyServices([{ id: tab.id, host, port }])
        const measured = results[0]?.latencyMs
        if (!cancelled && typeof measured === 'number') {
          setHostLatencyMs(measured)
        }
      } catch {
        // Ignore transient probe errors and retain the previous sample while connected.
      }
    }
    void probe()
    const timer = window.setInterval(() => {
      void probe()
    }, 5000)
    return () => {
      cancelled = true
      window.clearInterval(timer)
    }
  }, [active, displaySettings?.host, displaySettings?.port, ready, session.connected, tab.id])

  useEffect(() => {
    if (!toastMessage) return
    const timer = window.setTimeout(() => setToastMessage(''), 2800)
    return () => window.clearTimeout(timer)
  }, [toastMessage])

  useEffect(() => {
    if (!isRdp) {
      setSharedFolders([])
      return
    }
    let cancelled = false
    void listRdpSharedFolders(tab.profileId)
      .then((folders) => {
        if (!cancelled) setSharedFolders(folders)
      })
      .catch(() => undefined)
    return () => {
      cancelled = true
    }
  }, [isRdp, tab.profileId])

  const { captureFrame } = useDesktopFrameLoop({
    active,
    connected: Boolean(session.connected),
    tabId: tab.id,
    actual,
    frameRate,
    canvas,
    generation,
    counters,
    keys,
    pointer,
    setRemote,
    setReady,
    setError
  })

  useDesktopAudio({
    enabled: isRdp && active,
    connected: Boolean(session.connected && ready),
    tabId: tab.id,
    generation,
    volume: audioVolume,
    muted: audioMuted
  })

  const clipboardControl = useDesktopClipboard({
    tabId: tab.id,
    isRdp,
    active,
    ready,
    connected: Boolean(session.connected),
    readOnly,
    syncClipboard,
    generation,
    canvas,
    send,
    action,
    onToast: setToastMessage
  })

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

  return (
    <section
      ref={section}
      className={`remote-desktop${expanded ? ' is-expanded' : ''}`}
      data-remote-shortcut-capture={captureShortcuts && active ? 'true' : undefined}
      aria-label={tab.title}
    >
      <RemoteDesktopToolbar
        tab={tab}
        session={session}
        active={active}
        ready={ready}
        busyActions={busyActions}
        readOnly={readOnly}
        displaySettings={displaySettings}
        displayMode={displayMode}
        resolutionMode={resolutionMode}
        frameRate={frameRate}
        retinaScale={retinaScale}
        mapCmdToCtrl={mapCmdToCtrl}
        monitorLayout={monitorLayout}
        selectedMonitor={selectedMonitor}
        resizeWaiting={resizeWaiting}
        remote={remote}
        remoteSize={remoteSize}
        displayScale={displayScale}
        fullscreenLabel={fullscreenLabel}
        isFullscreen={expanded || nativeFullscreen}
        captureShortcuts={captureShortcuts}
        showShortcutHint={showShortcutHint}
        hostLatencyMs={hostLatencyMs}
        audioVolume={audioVolume}
        audioMuted={audioMuted}
        syncClipboard={syncClipboard}
        clipboardState={clipboardControl.clipboardState}
        sharedFolders={sharedFolders}
        showTextInput={showTextInput}
        textFormId={textFormId}
        textTrigger={textTrigger}
        counters={counters}
        openPanel={openPanel}
        setOpenPanel={setOpenPanel}
        onToggleShortcutCapture={() => {
          setCaptureShortcuts((current) => {
            const next = !current
            setShowShortcutHint(next)
            return next
          })
          canvas.current?.focus()
        }}
        onDismissShortcutHint={() => setShowShortcutHint(false)}
        onSendCombo={sendCombo}
        onTypeClipboard={typeClipboard}
        onSelectDisplayMode={(value) => {
          void queueAction('display-mode', () => saveDesktopDisplay(tab.profileId, { viewMode: value }))
        }}
        onSelectResolution={(value) => {
          lastAutomaticResize.current = ''
          void queueAction('display-resolution', () => saveDesktopDisplay(tab.profileId, { resolution: value }))
        }}
        onApplyCustomResolution={(width, height) => {
          const value = `${width}x${height}`
          lastAutomaticResize.current = ''
          void queueAction('display-resolution', () => saveDesktopDisplay(tab.profileId, { resolution: value }))
        }}
        onToggleRetina={(next) => {
          lastAutomaticResize.current = ''
          void queueAction('retina-scale', () => saveDesktopDisplay(tab.profileId, { retinaScale: next }))
        }}
        onSelectMonitorLayout={(mode) => {
          if (mode !== 'dual') setSelectedMonitor('all')
          void queueAction('monitor-layout', async () => {
            await saveDesktopDisplay(tab.profileId, { monitorLayout: mode })
            if (!isRdp || !session.connected || !ready) return
            const baseMonitorWidth = monitorLayout === 'dual' ? Math.floor(remote.width / 2) : remote.width
            const targetW = baseMonitorWidth || 1920
            const targetH = remote.height || 1080
            await applyRdpMonitorLayout(tab.id, generation.current, mode, targetW, targetH)
          })
        }}
        onSelectMonitorView={setSelectedMonitor}
        onSelectRdpScale={(scale) => {
          void queueAction('rdp-scale', async () => {
            const sessionGeneration = generation.current
            setScaleSavedForReconnect(false)
            await saveDesktopDisplay(tab.profileId, { rdpScale: scale })
            if (!session.connected || generation.current !== sessionGeneration) return
            const applied = await applyRdpScale(tab.id, sessionGeneration, scale).catch(() => false)
            if (generation.current === sessionGeneration) setScaleSavedForReconnect(!applied)
          })
        }}
        onSelectFrameRate={(rate) => {
          void queueAction('frame-rate', () => saveDesktopDisplay(tab.profileId, { frameRate: rate }))
        }}
        onChangeAudioVolume={(value) => {
          setAudioVolume(value)
          if (value > 0 && audioMuted) setAudioMuted(false)
        }}
        onToggleAudioMute={() => setAudioMuted((current) => !current)}
        onToggleSyncClipboard={(next) => setSyncClipboard(next)}
        onSendClipboard={clipboardControl.pushClipboard}
        onReceiveClipboard={clipboardControl.receiveClipboard}
        onPickClipboardFiles={clipboardControl.pickAndSendFiles}
        onDownloadClipboardFile={clipboardControl.downloadFile}
        onAddSharedFolder={() =>
          void queueAction('shared-folders', async () => {
            const updated = await addRdpSharedFolder(tab.profileId, tab.id, generation.current || undefined)
            setSharedFolders(updated)
          })
        }
        onRemoveSharedFolder={(folderId) =>
          void queueAction('shared-folders', async () => {
            const updated = await removeRdpSharedFolder(
              tab.profileId,
              folderId,
              tab.id,
              generation.current || undefined
            )
            setSharedFolders(updated)
          })
        }
        onCopyScreenshot={() =>
          void queueAction('screenshot', async () => {
            const frame = await captureFrame()
            if (!frame) return
            await copyDesktopScreenshot(frame.width, frame.height, frame.rgba)
            setToastMessage(t.desktopScreenshotCopied)
          })
        }
        onSaveScreenshot={() =>
          void queueAction('screenshot', async () => {
            const frame = await captureFrame()
            if (!frame) return
            const base = tab.title.replace(/[^a-zA-Z0-9_-]/g, '_') || 'remote-desktop'
            const saved = await saveDesktopScreenshot(`${base}.png`, frame.png)
            if (saved) setToastMessage(t.desktopScreenshotSaved)
          })
        }
        onToggleFullscreen={() =>
          void queueAction('fullscreen', async () => {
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
        onToggleReadOnly={(next) => {
          releaseInput()
          if (next) {
            setShowTextInput(false)
            setCaptureShortcuts(false)
          }
          setReadOnly(next)
        }}
        onToggleMapCmdToCtrl={(next) => {
          void queueAction('map-cmd-to-ctrl', () => saveDesktopDisplay(tab.profileId, { mapCmdToCtrl: next }))
        }}
        onToggleTextInput={() => setShowTextInput((value) => !value)}
        onReconnect={() => {
          releaseInput()
          void queueAction('connection', async () => {
            setReady(false)
            await reconnect()
          })
        }}
        onDisconnect={() => {
          releaseInput()
          void queueAction('connection', async () => {
            setReady(false)
            await disconnect()
          })
        }}
      />
      {error && (
        <div className="remote-desktop-notice" role="alert">
          {error}
        </div>
      )}
      <div
        ref={viewport}
        className={`remote-desktop-viewport${actual ? ' is-actual' : ''}${activeMonitor !== 'all' ? ' has-monitor-view' : ''}`}
      >
        {toastMessage && (
          <span className="remote-desktop-resize-feedback remote-desktop-scale-feedback" role="status">
            {toastMessage}
          </span>
        )}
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
        <div
          className="remote-desktop-canvas-window"
          hidden={!ready || !session.connected}
          style={{
            width: activeMonitor === 'all' ? renderedCanvasWidth : renderedMonitorWidth,
            height: renderedCanvasHeight
          }}
        >
          <canvas
            ref={canvas}
            style={{
              width: renderedCanvasWidth,
              height: renderedCanvasHeight,
              transform: activeMonitor === '2' ? `translateX(-${renderedMonitorWidth}px)` : undefined
            }}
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
            <Button
              size="sm"
              type="submit"
              variant="primary"
              className="remote-desktop-text-send"
              aria-label={t.desktopTypeSend}
              title={t.desktopTypeSend}
              disabled={!text || textTooLarge}
              icon={<AppIcon name="arrow-up" size={16} />}
            />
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
