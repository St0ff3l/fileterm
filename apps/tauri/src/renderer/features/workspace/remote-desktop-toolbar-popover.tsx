import { useEffect, useEffectEvent, useId, useRef, useState, type ReactNode, type RefObject } from 'react'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'

export type DesktopFrameCounters = {
  generation: number
  frames: number
  bytes: number
  readMs: number | null
  drawMs: number | null
}

export type DesktopLiveStatsSample = {
  fps: number
  kibPerSecond: number
  readMs: number | null
  drawMs: number | null
}

/**
 * Samples remote desktop frame throughput and latency once per second while active.
 */
export function useDesktopLiveStats(
  counters: RefObject<DesktopFrameCounters>,
  active: boolean
): DesktopLiveStatsSample | null {
  const [sample, setSample] = useState<DesktopLiveStatsSample | null>(null)

  useEffect(() => {
    if (!active) return
    let previous = { ...counters.current }
    let sampledAt = performance.now()
    const timer = window.setInterval(() => {
      const now = performance.now()
      const current = counters.current
      const seconds = Math.max(0.001, (now - sampledAt) / 1000)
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
  }, [active, counters])

  return active ? sample : null
}

/** Formats per-second KiB throughput using KiB/s or MiB/s units. */
export function formatDesktopDataRate(kibPerSecond: number): string {
  if (kibPerSecond >= 1024) return `${(kibPerSecond / 1024).toFixed(1)} MiB/s`
  return `${kibPerSecond.toFixed(1)} KiB/s`
}

/** Pure-CSS four-bar signal indicator for session telemetry status. */
export function DesktopSignalBars({ className }: { className?: string }) {
  return (
    <span className={['remote-desktop-signal', className].filter(Boolean).join(' ')} aria-hidden="true">
      <span />
      <span />
      <span />
      <span />
    </span>
  )
}

export function DesktopToolbarPopover({
  label,
  icon,
  triggerContent,
  iconOnly = false,
  align = 'start',
  disabled = false,
  title,
  triggerClassName,
  panelClassName,
  open,
  setOpen,
  children
}: {
  label: string
  icon?: ReactNode
  triggerContent?: ReactNode
  iconOnly?: boolean
  align?: 'start' | 'end'
  disabled?: boolean
  title?: string
  triggerClassName?: string
  panelClassName?: string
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
        className={triggerClassName}
        disabled={disabled}
        aria-expanded={open}
        aria-controls={open ? id : undefined}
        aria-label={iconOnly || triggerContent !== undefined ? label : undefined}
        title={title ?? (iconOnly ? label : undefined)}
        icon={icon}
        onClick={() => setOpen(!open)}
      >
        {iconOnly ? undefined : (triggerContent ?? label)}
      </Button>
      {open && (
        <div
          ref={panel}
          id={id}
          className={['remote-desktop-popover', align === 'end' ? 'is-align-end' : '', panelClassName]
            .filter(Boolean)
            .join(' ')}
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

export function DesktopSessionStats({
  sample,
  connected,
  protocol,
  standardRdp,
  resolution,
  scale,
  limit
}: {
  sample: DesktopLiveStatsSample | null
  connected: boolean
  protocol: 'rdp' | 'vnc'
  standardRdp?: boolean
  resolution: string
  scale: string
  limit: number
}) {
  const current = connected ? sample : null

  return (
    <div className="remote-desktop-stats-card">
      <div className="remote-desktop-stats-header">
        <span className="remote-desktop-stats-title">
          <DesktopSignalBars className={connected ? 'is-live' : 'is-offline'} />
          <strong>{t.desktopSessionStats}</strong>
        </span>
        <span className={`remote-desktop-stats-badge${connected ? ' is-live' : ''}`}>
          {connected ? `${limit} FPS` : t.desktopDisconnectedBadge}
        </span>
      </div>
      <dl className="remote-desktop-stats-grid">
        <div className="remote-desktop-stats-item">
          <dt>{t.desktopStatsFrameRate}</dt>
          <dd className={current ? 'is-accent-success' : undefined}>
            {current ? `${current.fps.toFixed(1)} FPS` : '—'}
          </dd>
        </div>
        <div className="remote-desktop-stats-item">
          <dt>{t.desktopRemoteResolution}</dt>
          <dd>{connected ? resolution : '—'}</dd>
        </div>
        <div className="remote-desktop-stats-item">
          <dt>{t.desktopStatsFrameData}</dt>
          <dd className={current ? 'is-accent-info' : undefined}>
            {current ? formatDesktopDataRate(current.kibPerSecond) : '—'}
          </dd>
        </div>
        <div className="remote-desktop-stats-item">
          <dt>{t.desktopDisplayMode}</dt>
          <dd>{connected ? scale : '—'}</dd>
        </div>
        <div className="remote-desktop-stats-item">
          <dt>{t.desktopStatsFrameRead}</dt>
          <dd>{current?.readMs != null ? `${current.readMs.toFixed(1)} ms` : '—'}</dd>
        </div>
        <div className="remote-desktop-stats-item">
          <dt>{t.desktopStatsFrameDraw}</dt>
          <dd>{current?.drawMs != null ? `${current.drawMs.toFixed(1)} ms` : '—'}</dd>
        </div>
      </dl>
      <div className="remote-desktop-stats-footer">
        <span>
          {protocol.toUpperCase()} · {limit} FPS
        </span>
        {standardRdp ? (
          <span title={t.rdpStandardHint}>RC4</span>
        ) : protocol === 'rdp' ? (
          <span className="remote-desktop-stats-security">
            <AppIcon name="lock" size={12} />
            TLS
          </span>
        ) : (
          <span>VNC</span>
        )}
      </div>
    </div>
  )
}
