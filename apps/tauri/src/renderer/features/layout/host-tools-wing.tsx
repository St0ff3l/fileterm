import './host-tools-wing.css'
import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { resizeHostTools } from '../../../bridge/tauri-api'
import { HOST_TOOLS_MIN_WIDTH, WING_GAP, AI_COPILOT_MIN_WIDTH } from '../../app/app-shell-utils'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'
import { HostToolsContent, type HostToolsTarget } from '../host-tools/host-tools-content'
import type { HostToolListCache } from '../host-tools/host-tools-model'

const WING_STORAGE_KEY = 'fileterm.hostToolsWingWidth.v2'
const DEFAULT_WING_WIDTH = HOST_TOOLS_MIN_WIDTH
const MAX_WING_WIDTH = 480

function clampWingWidth(width: number): number {
  return Math.round(Math.min(MAX_WING_WIDTH, Math.max(HOST_TOOLS_MIN_WIDTH, width)))
}

function readSavedWingWidth(): number {
  try {
    const raw = window.localStorage.getItem(WING_STORAGE_KEY)
    const parsed = raw ? Number(raw) : NaN
    return Number.isFinite(parsed) ? clampWingWidth(parsed) : DEFAULT_WING_WIDTH
  } catch {
    return DEFAULT_WING_WIDTH
  }
}

function waitForWindowWidth(expectedWidth: number, direction: 'expand' | 'shrink') {
  const isReady = () =>
    direction === 'expand' ? window.innerWidth >= expectedWidth - 1 : window.innerWidth <= expectedWidth + 1
  if (isReady()) return
  return new Promise<void>((resolve) => {
    const timeout = window.setTimeout(finish, direction === 'expand' ? 250 : 150)
    function finish() {
      window.clearTimeout(timeout)
      window.removeEventListener('resize', checkWidth)
      resolve()
    }
    function checkWidth() {
      if (isReady()) finish()
    }
    window.addEventListener('resize', checkWidth)
  })
}

export function useHostToolsWing(
  shouldClose: boolean,
  onError: (error: unknown) => void,
  neighbor?: { width: number; onResize: (nextWidth: number) => void },
  onSyncViewportWidth?: (nextWidth: number) => void
) {
  const [listCache] = useState<HostToolListCache>(() => new Map())
  const [mode, setMode] = useState<'closed' | 'expanded' | 'docked'>('closed')
  const [pending, setPending] = useState(false)
  const [width, setWidth] = useState(readSavedWingWidth)
  const [workspaceWidthBeforeExpansion, setWorkspaceWidthBeforeExpansion] = useState<number | null>(null)
  const [lockedWorkspaceWidth, setLockedWorkspaceWidth] = useState<number | null>(null)
  const [isResizing, setIsResizing] = useState(false)
  const inFlight = useRef(false)
  const dragCleanup = useRef<(() => void) | null>(null)
  const widthRef = useRef(width)
  const selfResizeUntil = useRef(0)
  const syncTimer = useRef(0)
  const open = mode !== 'closed'
  widthRef.current = width

  useEffect(() => {
    try {
      window.localStorage.setItem(WING_STORAGE_KEY, String(width))
    } catch {
      // ignore storage errors
    }
  }, [width])

  // Window width deltas go to the tool sidebar so the workspace keeps its width.
  useEffect(() => {
    let lastViewportWidth = window.innerWidth
    function handleViewportResize() {
      const previous = lastViewportWidth
      const next = window.innerWidth
      const delta = next - previous
      lastViewportWidth = next
      if (!delta || Math.abs(delta) > 100) return
      if (mode !== 'expanded' || dragCleanup.current || Date.now() < selfResizeUntil.current) return
      if (
        workspaceWidthBeforeExpansion !== null &&
        previous - workspaceWidthBeforeExpansion < widthRef.current + WING_GAP - 1
      )
        return
      const nextWidth = clampWingWidth(widthRef.current + delta)
      widthRef.current = nextWidth
      setWidth(nextWidth)
      window.clearTimeout(syncTimer.current)
      syncTimer.current = window.setTimeout(() => {
        void resizeHostTools(Math.round((nextWidth + WING_GAP) * window.devicePixelRatio), { sync: true }).catch(
          () => 0
        )
      }, 150)
    }
    window.addEventListener('resize', handleViewportResize)
    return () => {
      window.removeEventListener('resize', handleViewportResize)
      window.clearTimeout(syncTimer.current)
    }
  }, [mode, workspaceWidthBeforeExpansion])

  async function toggle() {
    if (inFlight.current || dragCleanup.current) return
    inFlight.current = true
    setPending(true)
    selfResizeUntil.current = Date.now() + 400
    try {
      if (open) {
        const closingTargetWidth =
          mode === 'expanded'
            ? (workspaceWidthBeforeExpansion ?? Math.max(0, window.innerWidth - width - WING_GAP))
            : null
        if (closingTargetWidth !== null) {
          setLockedWorkspaceWidth(closingTargetWidth)
        }
        // Collapse the renderer layout before the native window shrinks. Keeping
        // the rounded expanded shell while the window gets smaller paints that
        // outline past the new right edge, next to the titlebar tools.
        setMode('closed')
        await resizeHostTools(0)
        if (closingTargetWidth !== null) {
          await waitForWindowWidth(closingTargetWidth, 'shrink')
          onSyncViewportWidth?.(window.innerWidth)
          setLockedWorkspaceWidth(null)
        }
        requestAnimationFrame(() => {
          Array.from(document.querySelectorAll<HTMLButtonElement>('[data-host-tools-toggle]'))
            .find((button) => button.getClientRects().length > 0)
            ?.focus()
        })
      } else {
        const workspaceWidth = window.innerWidth
        const scale = window.devicePixelRatio || 1
        // Lock the workspace width before expanding the native window so the
        // main shell never stretches wide and snaps back during the transition.
        setLockedWorkspaceWidth(workspaceWidth)
        const reserved = await resizeHostTools(Math.round((width + WING_GAP) * scale), { opening: true }).catch(
          (error) => {
            onError(error)
            return 0
          }
        )
        if (reserved > 0) await waitForWindowWidth(workspaceWidth + reserved / scale, 'expand')
        onSyncViewportWidth?.(window.innerWidth)
        setLockedWorkspaceWidth(null)
        setWorkspaceWidthBeforeExpansion(reserved > 0 ? workspaceWidth : null)
        setMode(reserved > 0 ? 'expanded' : 'docked')
      }
    } catch (error) {
      setLockedWorkspaceWidth(null)
      onError(error)
    } finally {
      setLockedWorkspaceWidth(null)
      inFlight.current = false
      setPending(false)
    }
  }

  const closeWing = useEffectEvent(() => void toggle())
  useEffect(() => {
    if (shouldClose && open && !isResizing) closeWing()
  }, [shouldClose, isResizing, open])

  useEffect(() => () => dragCleanup.current?.(), [])

  function startResize(event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || inFlight.current || dragCleanup.current) return
    event.preventDefault()
    const startX = event.screenX
    const wing = event.currentTarget?.parentElement
    const startWidth = wing?.getBoundingClientRect().width ?? width
    // The divider only redistributes width between neighbouring columns; the
    // native window is never resized while dragging it.
    const startNeighborWidth = neighbor?.width ?? 0
    let requested = startWidth
    let frame = 0
    setIsResizing(true)
    document.body.classList.add('is-resizing-sidebar')

    // The wing's neighbour (the AI copilot when open) gives up the same width,
    // so the terminal and the system monitor keep their size. Once it reaches
    // its minimum the divider stops instead of squeezing the workspace.
    function applyNeighbor(nextWidth: number) {
      if (!neighbor || startNeighborWidth <= 0) return nextWidth
      const clamped = Math.min(nextWidth, startWidth + startNeighborWidth - AI_COPILOT_MIN_WIDTH)
      neighbor.onResize(Math.max(AI_COPILOT_MIN_WIDTH, startNeighborWidth - (clamped - startWidth)))
      return clamped
    }

    function cleanup() {
      cancelAnimationFrame(frame)
      frame = 0
      window.removeEventListener('mousemove', handleMouseMove)
      window.removeEventListener('mouseup', handleMouseUp)
      window.removeEventListener('blur', handleMouseUp)
      document.body.classList.remove('is-resizing-sidebar')
      dragCleanup.current = null
      setWidth(requested)
      setIsResizing(false)
    }

    function flushWidth() {
      frame = 0
      setWidth(requested)
    }

    function handleMouseMove(moveEvent: MouseEvent) {
      requested = applyNeighbor(clampWingWidth(startWidth + startX - moveEvent.screenX))
      if (!frame) frame = requestAnimationFrame(flushWidth)
    }

    function handleMouseUp() {
      cancelAnimationFrame(frame)
      frame = 0
      window.removeEventListener('mousemove', handleMouseMove)
      setWidth(requested)
      cleanup()
    }

    dragCleanup.current = cleanup
    window.addEventListener('mousemove', handleMouseMove)
    window.addEventListener('mouseup', handleMouseUp, { once: true })
    window.addEventListener('blur', handleMouseUp, { once: true })
  }

  return {
    listCache,
    open,
    expanded: mode === 'expanded',
    pending,
    width,
    workspaceWidthBeforeExpansion,
    lockedWorkspaceWidth,
    isResizing,
    startResize,
    toggle
  }
}

export function HostToolsWing({
  width,
  isResizing,
  usesCustomWindowChrome = false,
  onResizeStart,
  onClose,
  target,
  listCache
}: {
  width: number
  isResizing: boolean
  usesCustomWindowChrome?: boolean
  onResizeStart(event: React.MouseEvent<HTMLDivElement>): void
  onClose(): void
  target: HostToolsTarget | null
  listCache: HostToolListCache
}) {
  return (
    <aside
      className={`host-tools-wing ${usesCustomWindowChrome ? 'has-window-menubar' : ''} ${isResizing ? 'is-resizing' : ''}`}
      aria-label={t.hostToolsTitle}
      style={{ '--host-tools-wing-width': `${width}px` } as React.CSSProperties}
    >
      <div
        aria-hidden="true"
        className={`host-tools-wing-resizer ${isResizing ? 'is-active' : ''}`}
        onMouseDown={onResizeStart}
      />
      <button className="host-tools-wing-handle" type="button" aria-label={t.hostToolsClose} onClick={onClose}>
        <AppIcon name="chevron-right" size={12} />
      </button>
      {usesCustomWindowChrome ? (
        <div className="window-menubar host-tools-wing-menubar" data-tauri-drag-region="deep">
          <div className="window-control-buttons">
            <CloseButton aria-label={t.hostToolsClose} iconStrokeWidth={2.4} size="window" onClick={onClose} />
          </div>
        </div>
      ) : null}
      <header className="host-tools-wing-header" data-tauri-drag-region="deep">
        <span className="host-tools-wing-title">
          <AppIcon name="server" size={16} />
          <span>{t.hostToolsTitle}</span>
        </span>
        {!usesCustomWindowChrome ? (
          <CloseButton size="compact" aria-label={t.hostToolsClose} onClick={onClose} />
        ) : null}
      </header>
      <HostToolsContent target={target} listCache={listCache} />
    </aside>
  )
}
