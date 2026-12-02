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
  const [isResizing, setIsResizing] = useState(false)
  const [workspaceWidthLimit, setWorkspaceWidthLimit] = useState<number>()
  const inFlight = useRef(false)
  const dragCleanup = useRef<(() => void) | null>(null)
  const widthRef = useRef(width)
  const open = mode !== 'closed'

  useEffect(() => {
    try {
      window.localStorage.setItem(WING_STORAGE_KEY, String(width))
    } catch {
      // ignore storage errors
    }
  }, [width])

  async function toggle() {
    if (inFlight.current || dragCleanup.current) return
    inFlight.current = true
    setPending(true)
    try {
      if (open) {
        if (mode === 'expanded') await resizeHostTools(0)
        setMode('closed')
        requestAnimationFrame(() => {
          Array.from(document.querySelectorAll<HTMLButtonElement>('[data-host-tools-toggle]'))
            .find((button) => button.getClientRects().length > 0)
            ?.focus()
        })
      } else {
        const expanded = await resizeHostTools(
          Math.round((widthRef.current + WING_GAP) * window.devicePixelRatio)
        ).catch(() => false)
        setMode(expanded ? 'expanded' : 'overlay')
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
    const startWidth = widthRef.current
    let requested = startWidth
    let processed = startWidth
    let frame = 0
    let resizing = false
    let released = false
    let disposed = false
    setIsResizing(true)
    document.body.classList.add('is-resizing-sidebar')

    function applyWidth(next: number) {
      widthRef.current = next
      setWidth(next)
    }

    async function flushWidth() {
      frame = 0
      const next = requested
      if (next === processed) return
      processed = next
      if (mode !== 'expanded') {
        applyWidth(next)
        scheduleWidth()
        return
      }

      resizing = true
      const previous = widthRef.current
      // Hold the workspace steady while the OS applies the new window width.
      setWorkspaceWidthLimit(window.innerWidth - previous - WING_GAP)
      if (next < previous) applyWidth(next)
      try {
        await resizeHostTools(Math.round((next + WING_GAP) * window.devicePixelRatio), true)
        if (!disposed) applyWidth(next)
      } catch (error) {
        if (!disposed) {
          applyWidth(previous)
          onError(error)
        }
      } finally {
        resizing = false
        if (!disposed) {
          setWorkspaceWidthLimit(undefined)
          scheduleWidth()
        }
      }
    }

    function scheduleWidth() {
      if (resizing || frame) return
      if (requested !== processed) {
        frame = requestAnimationFrame(() => void flushWidth())
      } else if (released) {
        cleanup()
        setIsResizing(false)
      }
    }

    function handleMouseMove(moveEvent: MouseEvent) {
      requested = clampWingWidth(startWidth + startX - moveEvent.screenX)
      scheduleWidth()
    }

    function handleMouseUp() {
      released = true
      window.removeEventListener('mousemove', handleMouseMove)
      scheduleWidth()
    }

    function cleanup() {
      disposed = true
      cancelAnimationFrame(frame)
      window.removeEventListener('mousemove', handleMouseMove)
      window.removeEventListener('mouseup', handleMouseUp)
      window.removeEventListener('blur', handleMouseUp)
      document.body.classList.remove('is-resizing-sidebar')
      dragCleanup.current = null
    }

    dragCleanup.current = cleanup
    window.addEventListener('mousemove', handleMouseMove)
    window.addEventListener('mouseup', handleMouseUp, { once: true })
    window.addEventListener('blur', handleMouseUp, { once: true })
  }

  return { open, expanded: mode === 'expanded', pending, width, workspaceWidthLimit, isResizing, startResize, toggle }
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
