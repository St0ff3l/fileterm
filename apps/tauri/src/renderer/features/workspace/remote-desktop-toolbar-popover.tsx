import { useEffect, useEffectEvent, useId, useRef, useState, type ReactNode, type RefObject } from 'react'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'

export function DesktopToolbarPopover({
  label,
  icon,
  open,
  setOpen,
  children
}: {
  label: string
  icon: ReactNode
  open: boolean
  setOpen(open: boolean): void
  children(portalContainer: HTMLElement | null): ReactNode
}) {
  const id = useId()
  const root = useRef<HTMLDivElement>(null)
  const trigger = useRef<HTMLButtonElement>(null)
  const panel = useRef<HTMLDivElement>(null)
  const close = useEffectEvent(() => setOpen(false))
  useEffect(() => {
    if (!open) return
    panel.current?.focus()
    const closeOutside = (event: PointerEvent) => {
      if (event.target instanceof Node && !root.current?.contains(event.target)) close()
    }
    document.addEventListener('pointerdown', closeOutside, true)
    return () => document.removeEventListener('pointerdown', closeOutside, true)
  }, [open])
  return (
    <div ref={root} className="remote-desktop-popover-anchor">
      <Button
        ref={trigger}
        size="sm"
        variant="ghost"
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        icon={icon}
        onClick={() => setOpen(!open)}
      >
        {label}
      </Button>
      {open && (
        <div
          ref={panel}
          id={id}
          className="remote-desktop-popover"
          role="region"
          aria-label={label}
          tabIndex={-1}
          onKeyDown={(event) => {
            if (event.key !== 'Escape') return
            event.preventDefault()
            if (event.target instanceof Element && event.target.closest('.dropdown-select-menu')) return
            setOpen(false)
            trigger.current?.focus()
          }}
        >
          {children(root.current)}
        </div>
      )}
    </div>
  )
}

export type DesktopFrameCounters = {
  generation: number
  frames: number
  bytes: number
  readMs: number | null
  drawMs: number | null
}

export function DesktopSessionStats({
  counters,
  connected,
  resolution,
  scale,
  limit
}: {
  counters: RefObject<DesktopFrameCounters>
  connected: boolean
  resolution: string
  scale: string
  limit: number
}) {
  const [sample, setSample] = useState<{
    fps: number
    kibPerSecond: number
    readMs: number | null
    drawMs: number | null
  } | null>(null)
  useEffect(() => {
    if (!connected) return
    let previous = { ...counters.current }
    let sampledAt = performance.now()
    const timer = window.setInterval(() => {
      const now = performance.now()
      const current = counters.current
      const seconds = (now - sampledAt) / 1000
      setSample(
        !current.generation || current.generation !== previous.generation
          ? null
          : {
              fps: (current.frames - previous.frames) / seconds,
              kibPerSecond: (current.bytes - previous.bytes) / 1024 / seconds,
              readMs: current.readMs,
              drawMs: current.drawMs
            }
      )
      previous = { ...current }
      sampledAt = now
    }, 1000)
    return () => window.clearInterval(timer)
  }, [connected, counters])
  const current = connected ? sample : null
  return (
    <dl className="remote-desktop-stats">
      <dt>{t.desktopRemoteResolution}</dt>
      <dd>{connected ? resolution : '—'}</dd>
      <dt>{t.desktopDisplayMode}</dt>
      <dd>{connected ? scale : '—'}</dd>
      <dt>{t.desktopFrameRate}</dt>
      <dd>{limit} FPS</dd>
      <dt>{t.desktopStatsFrameRate}</dt>
      <dd>{current ? `${current.fps.toFixed(1)} FPS` : '—'}</dd>
      <dt>{t.desktopStatsFrameData}</dt>
      <dd>{current ? `${current.kibPerSecond.toFixed(1)} KiB/s` : '—'}</dd>
      <dt>{t.desktopStatsFrameRead}</dt>
      <dd>{current?.readMs != null ? `${current.readMs.toFixed(1)} ms` : '—'}</dd>
      <dt>{t.desktopStatsFrameDraw}</dt>
      <dd>{current?.drawMs != null ? `${current.drawMs.toFixed(1)} ms` : '—'}</dd>
    </dl>
  )
}
