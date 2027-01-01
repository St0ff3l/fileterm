import './remote-desktop-workspace.css'
import { use, useCallback, useEffect, useEffectEvent, useId, useLayoutEffect, useRef, useState } from 'react'
import {
  DEFAULT_DESKTOP_FRAME_RATE,
  DESKTOP_FRAME_RATES,
  type RdpMonitorLayoutMode,
  type RdpSharedFolder,
  type RdpShareStatus,
  type RemoteDesktopProfile,
  type SessionSnapshot,
  type WorkspaceTab
} from '@fileterm/core'
import {
  addRdpSharedFolder,
  applyRdpMonitorLayout,
  applyRdpScale,
  copyDesktopScreenshot,
  getRdpShareStatus,
  listRdpSharedFolders,
  removeRdpSharedFolder,
  saveDesktopDisplay,
  saveDesktopScreenshot,
  setRdpSharedFolderReadOnly
} from '../../../bridge/tauri-api'
import { SerialQuickActivityContext as WorkspaceActivityContext } from '../serial/serial-quick-activity'
import { Button } from '../../components/common/button/button'
import { Input } from '../../components/common/input/input'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { localizeRemoteDesktopErrorText, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'
import {
  computeDesktopCanvasMetrics,
  resolutionForDesktopViewport,
  resolveDesktopResolutionMode,
  resolveEffectiveRdpScale,
  useDesktopHostLatency
} from './desktop-display'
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
import { useRdpKeyboardCapture } from './use-rdp-keyboard-capture'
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
    | 'rdpStandardSecurity'
    | 'rdpDesktopScale'
    | 'desktopFrameRate'
    | 'desktopRetinaScale'
    | 'desktopMapCmdToCtrl'
    | 'rdpMonitorLayout'
    | 'rdpGraphicsMode'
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
  const nativeKeyboard = tab.sessionType === 'rdp' && window.fileterm?.platform === 'win32'
  const [captureShortcuts, setCaptureShortcuts] = useState(nativeKeyboard)
  const [showShortcutHint, setShowShortcutHint] = useState(false)
  const [audioVolume, setAudioVolume] = useState(100)
  const [audioMuted, setAudioMuted] = useState(false)
  const [syncClipboard, setSyncClipboard] = useState(clipboardEnabled)
  const [sharedFolders, setSharedFolders] = useState<RdpSharedFolder[]>([])
  const [shareStatus, setShareStatus] = useState<RdpShareStatus[]>([])
  const [toastMessage, setToastMessage] = useState('')
  const [busyActions, setBusyActions] = useState<ReadonlySet<RemoteDesktopToolbarAction>>(() => new Set())
  const busyActionsRef = useRef(new Set<RemoteDesktopToolbarAction>())
  const actionQueue = useRef(Promise.resolve())
  const interactionsAllowed = use(WorkspaceActivityContext)
  const connectionScope = useRef(0)
  const workspaceScope = useRef(0)
  useLayoutEffect(() => {
    workspaceScope.current += 1
    return () => {
      workspaceScope.current += 1
    }
  }, [active, interactionsAllowed, tab.id, tab.profileId, tab.sessionType])
  useLayoutEffect(() => {
    connectionScope.current += 1
    return () => {
      connectionScope.current += 1
    }
  }, [active, interactionsAllowed, tab.id, tab.profileId, tab.sessionType, session.aiSessionRevision])
  const connectionIsCurrent = (scope: number) => active && interactionsAllowed && connectionScope.current === scope
  const isRdp = tab.sessionType === 'rdp'
  const standardRdp = isRdp && (session.rdpStandardSecurity ?? displaySettings?.rdpStandardSecurity) === true
  const displayMode = displaySettings?.desktopViewMode ?? 'fit'
  const frameRate =
    DESKTOP_FRAME_RATES.find((rate) => rate === displaySettings?.desktopFrameRate) ?? DEFAULT_DESKTOP_FRAME_RATE
  const retinaScale = displaySettings?.desktopRetinaScale ?? true
  const mapCmdToCtrl = Boolean(displaySettings?.desktopMapCmdToCtrl)
  const monitorLayout: RdpMonitorLayoutMode = displaySettings?.rdpMonitorLayout ?? 'single'
  const graphicsMode = displaySettings?.rdpGraphicsMode ?? 'quality'
  const savedResolution = displaySettings?.desktopResolution
  const preset = DESKTOP_DISPLAY_PRESETS.find(([width, height]) => savedResolution === `${width}x${height}`)
  const customSaved = savedResolution?.match(/^(\d+)x(\d+)$/)
  const customResolution: [number, number] | undefined = customSaved
    ? [Number(customSaved[1]), Number(customSaved[2])]
    : undefined
  const resizeOnReconnect = isRdp && Boolean(session.rdpResizeOnReconnect)
  const resolutionMode = resolveDesktopResolutionMode(savedResolution, isRdp, resizeOnReconnect)
  const actual = displayMode === 'actual'
  const [expanded, setExpanded] = useState(false)
  const [nativeFullscreen, setNativeFullscreen] = useState(false)
  const [showTextInput, setShowTextInput] = useState(false)
  const [text, setText] = useState('')
  const textTooLarge = new TextEncoder().encode(text).length > 256
  const [remote, setRemote] = useState({ width: 0, height: 0 })
  const [view, setView] = useState({ width: 0, height: 0 })
  const activeMonitor = isRdp && monitorLayout === 'dual' ? selectedMonitor : 'all'
  const [ready, setReady] = useState(false)
  const [resizeFeedback, setResizeFeedback] = useState<DesktopResizeFeedback | null>(null)
  const [error, setError] = useState('')
  const hostLatencyMs = useDesktopHostLatency(
    active && Boolean(session.connected) && ready,
    tab.id,
    displaySettings?.host,
    displaySettings?.port
  )
  const canvasMetrics = computeDesktopCanvasMetrics({
    remote,
    view,
    displayMode,
    retinaScale,
    dpr: typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1,
    activeMonitor
  })
  const { renderedMonitorWidth, renderedCanvasWidth, renderedCanvasHeight, useNearestFilter, displayScale } =
    canvasMetrics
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
    const element = viewport.current
    if (!element) return
    const observer = new ResizeObserver(([entry]) => {
      if (entry) setView({ width: entry.contentRect.width, height: entry.contentRect.height })
    })
    observer.observe(element)
    return () => observer.disconnect()
  }, [])

  useEffect(() => {
    if (showTextInput) textInput.current?.focus()
  }, [showTextInput])

  const queueAction = useCallback(
    (actionKey: RemoteDesktopToolbarAction, run: () => Promise<void>) => {
      if (!active || !interactionsAllowed || busyActionsRef.current.has(actionKey)) return Promise.resolve()
      const scope = workspaceScope.current
      busyActionsRef.current.add(actionKey)
      setBusyActions(new Set(busyActionsRef.current))

      const queuedAction = actionQueue.current.then(async () => {
        if (workspaceScope.current !== scope) return
        setError('')
        try {
          await run()
        } catch (error) {
          if (workspaceScope.current === scope) setError(String(error))
        }
      })
      actionQueue.current = queuedAction.then(() => {
        busyActionsRef.current.delete(actionKey)
        setBusyActions(new Set(busyActionsRef.current))
      })
      return actionQueue.current
    },
    [active, interactionsAllowed]
  )

  const action = useCallback(
    (run: () => Promise<void>, actionKey: RemoteDesktopToolbarAction) => queueAction(actionKey, run),
    [queueAction]
  )

  const desktopInput = useDesktopInput({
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
  const { send, releaseInput, releasePointer, key, coords, mouse, lostPointerCapture, sendCombo, typeClipboard } =
    desktopInput

  const releasePointerForViewChange = useEffectEvent(releasePointer)
  useEffect(() => {
    const element = section.current
    if (!element) return
    const syncFullscreen = (event: Event) => {
      if (event.target !== element) return
      releasePointerForViewChange()
      setNativeFullscreen(document.fullscreenElement === element)
    }
    element.addEventListener('fullscreenchange', syncFullscreen)
    return () => element.removeEventListener('fullscreenchange', syncFullscreen)
  }, [])

  useEffect(() => {
    if (!expanded) return
    const escape = (event: globalThis.KeyboardEvent) => {
      if (event.key === 'Escape' && !event.defaultPrevented && event.target !== canvas.current) {
        releasePointerForViewChange()
        setExpanded(false)
      }
    }
    window.addEventListener('keydown', escape)
    return () => window.removeEventListener('keydown', escape)
  }, [expanded])

  useRdpKeyboardCapture({
    enabled: nativeKeyboard && captureShortcuts && active && ready && Boolean(session.connected) && !readOnly,
    tabId: tab.id,
    generation: generation.current,
    canvas,
    mapWinToCtrl: mapCmdToCtrl,
    releaseInput,
    onRelease: (leaveExpandedView) => {
      setCaptureShortcuts(false)
      setShowShortcutHint(false)
      if (leaveExpandedView) {
        canvas.current?.blur()
        setExpanded(false)
      }
    },
    onError: (error) => {
      setCaptureShortcuts(false)
      setError(String(error))
    }
  })

  async function reconnectForDisplayChange() {
    releaseInput()
    setReady(false)
    await reconnect()
  }

  function selectResolution(value: string) {
    lastAutomaticResize.current = ''
    const resolution =
      resizeOnReconnect && value === 'follow'
        ? resolutionForDesktopViewport(view, retinaScale, window.devicePixelRatio)
        : value
    if (!resolution) return
    const scope = connectionScope.current
    void queueAction('display-resolution', async () => {
      await saveDesktopDisplay(tab.profileId, { resolution })
      if (connectionIsCurrent(scope) && resizeOnReconnect && resolution !== 'keep' && session.connected) {
        await reconnectForDisplayChange()
      }
    })
  }

  function requestResolution(width: number, height: number, scalePercent?: number) {
    const scaleChanged = scalePercent !== undefined && displaySettings?.rdpDesktopScale !== scalePercent
    if (resizeFeedback?.status === 'waiting' || (remote.width === width && remote.height === height && !scaleChanged)) {
      return
    }
    if (send({ kind: 'resize', width, height, scale: scalePercent })) {
      setResizeFeedback({ previousSize: remoteSize, status: 'waiting' })
    }
  }

  const resizeAutomatically = useEffectEvent(() => {
    const resolved = preset ?? customResolution
    if (!resolved && (!view.width || !view.height)) return
    const dpr = typeof window !== 'undefined' ? window.devicePixelRatio || 1 : 1
    const factor = retinaScale ? Math.min(3, dpr) : 1
    const [width, height] = resolved ?? [
      Math.floor(Math.min(8192, Math.max(320, (viewport.current?.offsetWidth ?? view.width) * factor)) / 2) * 2,
      Math.min(4320, Math.max(200, Math.round((viewport.current?.offsetHeight ?? view.height) * factor)))
    ]
    const effectiveScale = isRdp
      ? resolveEffectiveRdpScale(displaySettings?.rdpDesktopScale, retinaScale, dpr)
      : undefined
    const requestKey = `${generation.current}:${width}:${height}:${effectiveScale ?? 0}`
    if (lastAutomaticResize.current === requestKey) return
    lastAutomaticResize.current = requestKey
    requestResolution(width, height, effectiveScale)
  })
  const resizeWaiting = resizeFeedback?.status === 'waiting'
  const resizeActionPending =
    busyActions.has('display-resolution') ||
    busyActions.has('retina-scale') ||
    busyActions.has('monitor-layout') ||
    busyActions.has('rdp-scale')
  useEffect(() => {
    if (resizeOnReconnect || resolutionMode === 'keep') {
      lastAutomaticResize.current = ''
      return
    }
    if (!active || !session.connected || !ready || readOnly || resizeActionPending || resizeWaiting) return
    const timer = window.setTimeout(() => resizeAutomatically(), 250)
    return () => window.clearTimeout(timer)
  }, [
    resizeOnReconnect,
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
      if (!nativeKeyboard) setCaptureShortcuts(false)
    }
    if (!session.connected) {
      setScaleSavedForReconnect(false)
      if (!nativeKeyboard) setCaptureShortcuts(false)
      setReady(false)
      setShowTextInput(false)
      generation.current = 0
    }
  }, [active, nativeKeyboard, session.connected])

  useEffect(() => {
    if (!showShortcutHint) return
    const timer = window.setTimeout(() => setShowShortcutHint(false), 4500)
    return () => window.clearTimeout(timer)
  }, [showShortcutHint])

  useEffect(() => {
    if (!toastMessage) return
    const timer = window.setTimeout(() => setToastMessage(''), 2800)
    return () => window.clearTimeout(timer)
  }, [toastMessage])

  useEffect(() => {
    if (!isRdp || standardRdp) {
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
  }, [isRdp, standardRdp, tab.profileId])

  useEffect(() => {
    setShareStatus([])
    if (!isRdp || standardRdp || !active || !ready || !session.connected || openPanel !== 'folders') return
    let cancelled = false
    let timer: number | undefined
    async function refresh() {
      const currentGeneration = generation.current
      try {
        if (currentGeneration) {
          const statuses = await getRdpShareStatus(tab.id, currentGeneration)
          if (!cancelled && generation.current === currentGeneration) setShareStatus(statuses)
        }
      } catch {
        if (!cancelled) setShareStatus([])
      } finally {
        if (!cancelled) timer = window.setTimeout(() => void refresh(), 1000)
      }
    }
    void refresh()
    return () => {
      cancelled = true
      window.clearTimeout(timer)
    }
  }, [active, isRdp, standardRdp, openPanel, ready, session.connected, tab.id])

  const { captureFrame } = useDesktopFrameLoop({
    active,
    connected: Boolean(session.connected),
    tabId: tab.id,
    actual: useNearestFilter,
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
    enabled: isRdp && !standardRdp && active,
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
    ready: ready && !standardRdp,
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
      data-remote-shortcut-capture={
        captureShortcuts && active && ready && session.connected && !readOnly ? 'true' : undefined
      }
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
        graphicsMode={graphicsMode}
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
        shareStatus={shareStatus}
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
        onSelectResolution={selectResolution}
        onApplyCustomResolution={(width, height) => selectResolution(`${width}x${height}`)}
        onToggleRetina={(next) => {
          lastAutomaticResize.current = ''
          void queueAction('retina-scale', () => saveDesktopDisplay(tab.profileId, { retinaScale: next }))
        }}
        onSelectMonitorLayout={(mode) => {
          if (mode !== 'dual') setSelectedMonitor('all')
          const scope = connectionScope.current
          void queueAction('monitor-layout', async () => {
            await saveDesktopDisplay(tab.profileId, { monitorLayout: mode })
            if (!connectionIsCurrent(scope) || !isRdp || !session.connected || !ready) return
            if (resizeOnReconnect) {
              await reconnectForDisplayChange()
              return
            }
            const baseMonitorWidth = monitorLayout === 'dual' ? Math.floor(remote.width / 2) : remote.width
            const targetW = baseMonitorWidth || 1920
            const targetH = remote.height || 1080
            await applyRdpMonitorLayout(tab.id, generation.current, mode, targetW, targetH)
          })
        }}
        onSelectMonitorView={setSelectedMonitor}
        onSelectRdpScale={(scale) => {
          const scope = connectionScope.current
          void queueAction('rdp-scale', async () => {
            const sessionGeneration = generation.current
            setScaleSavedForReconnect(false)
            await saveDesktopDisplay(tab.profileId, { rdpScale: scale })
            if (!connectionIsCurrent(scope) || !session.connected || generation.current !== sessionGeneration) return
            if (resizeOnReconnect) {
              await reconnectForDisplayChange()
              return
            }
            const applied = await applyRdpScale(tab.id, sessionGeneration, scale).catch(() => false)
            if (generation.current === sessionGeneration) setScaleSavedForReconnect(!applied)
          })
        }}
        onSelectGraphicsMode={(mode) => {
          if (mode === graphicsMode) return
          const scope = connectionScope.current
          void queueAction('graphics-mode', async () => {
            await saveDesktopDisplay(tab.profileId, { graphicsMode: mode })
            if (!connectionIsCurrent(scope) || !isRdp || !session.connected) return
            await reconnectForDisplayChange()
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
            const updated = await addRdpSharedFolder(tab.profileId, tab.id)
            setSharedFolders(updated)
          })
        }
        onRemoveSharedFolder={(folderId) =>
          void queueAction('shared-folders', async () => {
            setSharedFolders(await removeRdpSharedFolder(tab.profileId, folderId))
          })
        }
        onSetSharedFolderReadOnly={(folderId, next) =>
          void queueAction('shared-folders', async () => {
            setSharedFolders(await setRdpSharedFolderReadOnly(tab.profileId, folderId, next))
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
            releasePointer()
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
          const scope = connectionScope.current
          void queueAction('connection', async () => {
            if (!connectionIsCurrent(scope)) return
            setReady(false)
            await reconnect()
          })
        }}
        onDisconnect={() => {
          releaseInput()
          const scope = connectionScope.current
          void queueAction('connection', async () => {
            if (!connectionIsCurrent(scope)) return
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
            {t.desktopRemoteScaleReconnect}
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
            onLostPointerCapture={lostPointerCapture}
            onPointerDown={mouse}
            onPointerUp={mouse}
            onPointerMove={mouse}
            onPointerCancel={releaseInput}
            onPaste={(event) => {
              if (standardRdp || !clipboardEnabled || readOnly) return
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
