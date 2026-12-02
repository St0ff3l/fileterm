import './host-tools-wing.css'
import { useEffect, useEffectEvent, useRef, useState } from 'react'
import { resizeHostTools } from '../../../bridge/tauri-api'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'
import { HostToolsContent, type HostToolsTarget } from '../host-tools/host-tools-content'

const WING_STORAGE_KEY = 'fileterm.hostToolsWingWidth.v2'
const MIN_WING_WIDTH = 320
const DEFAULT_WING_WIDTH = MIN_WING_WIDTH
const MAX_WING_WIDTH = 480
const WING_GAP = 8

function clampWingWidth(width: number): number {
  return Math.round(Math.min(MAX_WING_WIDTH, Math.max(MIN_WING_WIDTH, width)))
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

export function useHostToolsWing(isHome: boolean, onError: (error: unknown) => void) {
  const [mode, setMode] = useState<'closed' | 'expanded' | 'overlay'>('closed')
  const [pending, setPending] = useState(false)
  const [width, setWidth] = useState(readSavedWingWidth)
  const [pinnedWorkspaceWidth, setPinnedWorkspaceWidth] = useState<number | null>(null)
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
      const next = window.innerWidth
      const delta = next - lastViewportWidth
      lastViewportWidth = next
      if (!delta || Math.abs(delta) > 100) return
      if (mode !== 'expanded' || dragCleanup.current || Date.now() < selfResizeUntil.current) return
      const nextWidth = clampWingWidth(widthRef.current + delta)
      widthRef.current = nextWidth
      setWidth(nextWidth)
      window.clearTimeout(syncTimer.current)
      syncTimer.current = window.setTimeout(() => {
        void resizeHostTools(Math.round((nextWidth + WING_GAP) * window.devicePixelRatio), true).catch(() => 0)
      }, 150)
    }
    window.addEventListener('resize', handleViewportResize)
    return () => {
      window.removeEventListener('resize', handleViewportResize)
      window.clearTimeout(syncTimer.current)
    }
  }, [mode])

  async function toggle() {
    if (inFlight.current || dragCleanup.current) return
    inFlight.current = true
    setPending(true)
    selfResizeUntil.current = Date.now() + 400
    try {
      if (open) {
        // Collapse the renderer layout before the native window shrinks. Keeping
        // the rounded expanded shell while the window gets smaller paints that
        // outline past the new right edge, next to the titlebar tools.
        const wasExpanded = mode === 'expanded'
        setMode('closed')
        if (wasExpanded) await resizeHostTools(0)
        requestAnimationFrame(() => {
          Array.from(document.querySelectorAll<HTMLButtonElement>('[data-host-tools-toggle]'))
            .find((button) => button.getClientRects().length > 0)
            ?.focus()
        })
      } else {
        const reserved = await resizeHostTools(Math.round((width + WING_GAP) * window.devicePixelRatio)).catch(() => 0)
        setMode(reserved > 0 ? 'expanded' : 'overlay')
      }
    } catch (error) {
      onError(error)
    } finally {
      inFlight.current = false
      setPending(false)
    }
  }

  const closeOnHome = useEffectEvent(() => void toggle())
  useEffect(() => {
    if (isHome && open && !isResizing) closeOnHome()
  }, [isHome, isResizing, open])

  useEffect(() => () => dragCleanup.current?.(), [])

  function startResize(event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0 || inFlight.current || dragCleanup.current) return
    event.preventDefault()
    const startX = event.screenX
    const startWidth = width
    const scale = window.devicePixelRatio || 1
    // An expanded wing owns real window width, so hold the workspace at its
    // current width and let the native window follow the divider instead.
    const pinnedWorkspaceWidth = mode === 'expanded' ? Math.max(0, window.innerWidth - startWidth - WING_GAP) : null
    let pinned = pinnedWorkspaceWidth
    let requested = startWidth
    let sentWidth: number | null = null
    let frame = 0
    let released = false
    let nativeResizing = pinnedWorkspaceWidth !== null
    let nativeInFlight = false
    setIsResizing(true)
    setPinnedWorkspaceWidth(pinnedWorkspaceWidth)
    document.body.classList.add('is-resizing-sidebar')

    function releasePinnedWorkspace() {
      const target = pinned
      if (target === null) return
      let attempts = 0
      const check = () => {
        attempts += 1
        if (attempts > 30 || Math.abs(window.innerWidth - requested - WING_GAP - target) <= 1) {
          setPinnedWorkspaceWidth(null)
          return
        }
        requestAnimationFrame(check)
      }
      requestAnimationFrame(check)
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
      releasePinnedWorkspace()
    }

    function settle() {
      if (!released) return
      if (nativeInFlight || (nativeResizing && sentWidth !== requested)) return
      cleanup()
    }

    function syncNativeWidth() {
      if (!nativeResizing || nativeInFlight || sentWidth === requested) {
        settle()
        return
      }
      const target = requested
      sentWidth = target
      nativeInFlight = true
      selfResizeUntil.current = Date.now() + 400
      resizeHostTools(Math.round((target + WING_GAP) * scale))
        .then((reserved) => {
          if (reserved <= 0) {
            nativeResizing = false
            return
          }
          const capacity = Math.round(reserved / scale) - WING_GAP
          if (capacity < target - 1) {
            // The screen edge stopped the window, so the remaining width comes
            // out of the workspace and the stylesheet takes over the layout.
            pinned = null
            setPinnedWorkspaceWidth(null)
          }
        })
        .catch((error) => {
          nativeResizing = false
          onError(error)
        })
        .finally(() => {
          nativeInFlight = false
          syncNativeWidth()
        })
    }

    function flushWidth() {
      frame = 0
      setWidth(requested)
      syncNativeWidth()
    }

    function handleMouseMove(moveEvent: MouseEvent) {
      requested = clampWingWidth(startWidth + startX - moveEvent.screenX)
      if (!frame) frame = requestAnimationFrame(flushWidth)
    }

    function handleMouseUp() {
      released = true
      cancelAnimationFrame(frame)
      frame = 0
      window.removeEventListener('mousemove', handleMouseMove)
      setWidth(requested)
      syncNativeWidth()
      settle()
    }

    dragCleanup.current = cleanup
    window.addEventListener('mousemove', handleMouseMove)
    window.addEventListener('mouseup', handleMouseUp, { once: true })
    window.addEventListener('blur', handleMouseUp, { once: true })
  }

  return {
    open,
    expanded: mode === 'expanded',
    pending,
    width,
    pinnedWorkspaceWidth,
    isResizing,
    startResize,
    toggle
  }
}

export function HostToolsWing({
  width,
  isResizing,
  onResizeStart,
  onClose,
  target
}: {
  width: number
  isResizing: boolean
  onResizeStart(event: React.MouseEvent<HTMLDivElement>): void
  onClose(): void
  target: HostToolsTarget | null
}) {
  return (
    <aside
      className={`host-tools-wing ${isResizing ? 'is-resizing' : ''}`}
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
      <header className="host-tools-wing-header">
        <span className="host-tools-wing-title">
          <AppIcon name="server" size={16} />
          <span>{t.hostToolsTitle}</span>
        </span>
        <CloseButton size="compact" aria-label={t.hostToolsClose} onClick={onClose} />
      </header>
      <HostToolsContent target={target} />
    </aside>
  )
}
