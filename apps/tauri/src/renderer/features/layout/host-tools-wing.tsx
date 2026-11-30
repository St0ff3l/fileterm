import './host-tools-wing.css'
import { useEffect, useRef, useState } from 'react'
import { resizeHostTools } from '../../../bridge/tauri-api'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { CloseButton } from '../common/close-button'

const WING_STORAGE_KEY = 'fileterm.hostToolsWingWidth'
const DEFAULT_WING_WIDTH = 360
const MIN_WING_WIDTH = 320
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

export function useHostToolsWing(onError: (error: unknown) => void) {
  const [mode, setMode] = useState<'closed' | 'expanded' | 'overlay'>('closed')
  const [pending, setPending] = useState(false)
  const [width, setWidth] = useState(readSavedWingWidth)
  const [isResizing, setIsResizing] = useState(false)
  const inFlight = useRef(false)
  const widthRef = useRef(width)
  widthRef.current = width
  const open = mode !== 'closed'

  useEffect(() => {
    try {
      window.localStorage.setItem(WING_STORAGE_KEY, String(width))
    } catch {
      // ignore storage errors
    }
  }, [width])

  async function toggle() {
    if (inFlight.current) return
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

  function startResize(event: React.MouseEvent<HTMLDivElement>) {
    if (event.button !== 0) return
    event.preventDefault()
    const startX = event.clientX
    const startWidth = widthRef.current
    let latestWidth = startWidth
    setIsResizing(true)
    document.body.classList.add('is-resizing-sidebar')

    function handleMouseMove(moveEvent: MouseEvent) {
      latestWidth = clampWingWidth(startWidth + (startX - moveEvent.clientX))
      widthRef.current = latestWidth
      setWidth(latestWidth)
    }

    function handleMouseUp() {
      window.removeEventListener('mousemove', handleMouseMove)
      window.removeEventListener('mouseup', handleMouseUp)
      document.body.classList.remove('is-resizing-sidebar')
      setIsResizing(false)
      if (mode === 'expanded') {
        void resizeHostTools(Math.round((latestWidth + WING_GAP) * window.devicePixelRatio)).catch(() => false)
      }
    }

    window.addEventListener('mousemove', handleMouseMove)
    window.addEventListener('mouseup', handleMouseUp)
  }

  return { open, expanded: mode === 'expanded', pending, width, isResizing, startResize, toggle }
}

export function HostToolsWing({
  width,
  isResizing,
  onResizeStart,
  onClose
}: {
  width: number
  isResizing: boolean
  onResizeStart(event: React.MouseEvent<HTMLDivElement>): void
  onClose(): void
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
        <AppIcon name="server" size={16} />
        <strong>{t.hostToolsTitle}</strong>
        <CloseButton size="compact" aria-label={t.hostToolsClose} onClick={onClose} />
      </header>
      <div className="host-tools-wing-preview">{t.hostToolsPreview}</div>
    </aside>
  )
}
