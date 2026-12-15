import './system-resource-meters.css'
import { createContext, use, useEffect, useRef, useState, type ReactNode, type RefObject } from 'react'
import { createPortal } from 'react-dom'
import type { ResourceMonitoringMetric, SystemMetrics } from '@fileterm/core'
import { copyText, hasSelectedText } from '../../app/app-utils'
import { t } from '../../i18n'
import { DropdownSelect } from '../common/dropdown-select'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { formatGpuPower, formatGpuTemperature, formatSystemLoad } from './system-metric-format'

export function parseMemory(memStr: string): number {
  if (!memStr) return 0
  const val = parseFloat(memStr)
  if (memStr.toUpperCase().includes('G')) return val * 1024 * 1024
  if (memStr.toUpperCase().includes('M')) return val * 1024
  if (memStr.toUpperCase().includes('K')) return val
  return val / 1024
}

const OpenSystemInfoContext = createContext<(() => void) | undefined>(undefined)

function MetricDetailsButton({ className, children }: { className: string; children: ReactNode }) {
  const openSystemInfo = use(OpenSystemInfoContext)
  return (
    <button
      type="button"
      className={`metric-details-button ${className}`}
      aria-description={t.openSystemInfo}
      onClick={openSystemInfo}
    >
      {children}
    </button>
  )
}

export function ResourceMetricCards({
  availableFileSystems,
  fileSystem,
  metrics,
  onFileSystemChange,
  onOpenSystemInfo,
  scrollRef,
  visibleMetrics
}: {
  availableFileSystems: SystemMetrics['fileSystemRows']
  fileSystem?: SystemMetrics['fileSystemRows'][number]
  metrics?: SystemMetrics
  onFileSystemChange(value: string): void
  onOpenSystemInfo(): void
  scrollRef: RefObject<HTMLDivElement | null>
  visibleMetrics: ResourceMonitoringMetric[]
}) {
  const resourceMetrics = visibleMetrics.filter((metric) => metric !== 'processes' && metric !== 'network')
  const systemLoad = formatSystemLoad(metrics, t)

  return (
    <div className="system-metrics-scroll-region">
      <div className="system-metrics-scroll" ref={scrollRef}>
        <OpenSystemInfoContext value={onOpenSystemInfo}>
          <div className="metric-line system-running-line">
            <span>{t.running}</span>
            <MetricDetailsButton className="value">
              <MetricHoverDetail
                className="metric-line-hover-detail"
                value={formatUptime(metrics?.uptimeSeconds, metrics?.uptime)}
              />
            </MetricDetailsButton>
          </div>
          {resourceMetrics.map((metric) => {
            switch (metric) {
              case 'load':
                return (
                  <div className="metric-line" key={metric}>
                    <span>{t.load}</span>
                    <MetricDetailsButton className="value">
                      <MetricHoverDetail className="metric-line-hover-detail" value={systemLoad.value} />
                    </MetricDetailsButton>
                  </div>
                )
              case 'cpu':
                return (
                  <Meter
                    key={metric}
                    label={t.cpu}
                    value={metrics?.cpuPercent ?? 0}
                    tone={getMetricTone(metrics?.cpuPercent ?? 0)}
                    caption=""
                    percent={metrics ? `${metrics.cpuPercent}%` : '-'}
                  />
                )
              case 'memory':
                return <MemoryMeter key={metric} metrics={metrics} />
              case 'swap':
                return (
                  <Meter
                    key={metric}
                    label={t.swap}
                    value={metrics?.swapPercent ?? 0}
                    tone={getMetricTone(metrics?.swapPercent ?? 0)}
                    caption={metrics?.swapUsage ?? '-'}
                    percent={metrics ? `${metrics.swapPercent}%` : '-'}
                    dotTone={getMetricTone(metrics?.swapPercent ?? 0)}
                  />
                )
              case 'disk':
                return (
                  <DiskMeter
                    key={metric}
                    fileSystem={fileSystem}
                    fileSystems={availableFileSystems}
                    onFileSystemChange={onFileSystemChange}
                  />
                )
              case 'gpu':
              case 'gpuMemory':
              case 'gpuTemperature':
              case 'gpuPower':
                return <GpuResourceMeter key={metric} metric={metric} metrics={metrics} />
              default:
                return null
            }
          })}
        </OpenSystemInfoContext>
      </div>
      <VerticalScrollbar ariaLabel={t.scrollContent} scrollRef={scrollRef} />
    </div>
  )
}

export function AddressLine({ label, value, masked = false }: { label: string; value: string; masked?: boolean }) {
  const canCopy = Boolean(value) && value !== '-'
  const [copied, setCopied] = useState(false)
  const copyAddress = () => {
    if (!canCopy || hasSelectedText()) return
    copyText(value)
    setCopied(true)
    setTimeout(() => setCopied(false), 1500)
  }

  return (
    <div className="address-row">
      <span>{label}</span>
      <strong
        className={`${canCopy ? 'copyable' : ''} ${copied ? 'copied' : ''} ${masked ? 'is-masked' : ''}`.trim()}
        aria-label={copied ? t.copied : `${t.copy}: ${value}`}
        role={canCopy ? 'button' : undefined}
        tabIndex={canCopy ? 0 : undefined}
        onClick={copyAddress}
        onKeyDown={(event) => {
          if (event.key === 'Enter' || event.key === ' ') {
            event.preventDefault()
            copyAddress()
          }
        }}
      >
        {masked && canCopy ? (
          <MaskedAddressText value={copied ? t.copied : value} focusable={false} />
        ) : (
          <MetricHoverDetail className="address-hover-detail" value={copied ? t.copied : value} />
        )}
      </strong>
    </div>
  )
}

export function MaskedAddressText({ value, focusable = true }: { value: string; focusable?: boolean }) {
  return (
    <span className="address-masked-text" tabIndex={focusable ? 0 : undefined}>
      <span className="address-mask-placeholder" aria-hidden="true">
        ••••••••
      </span>
      <span className="address-mask-value">{value}</span>
    </span>
  )
}

function useMetricTooltip() {
  const [position, setPosition] = useState<{
    target: HTMLElement
    left: number
    top: number
    placement: 'above' | 'below'
  } | null>(null)

  useEffect(() => {
    if (!position) return
    // Scrolling can move a row out from under a stationary pointer without a leave event.
    const dismiss = () => setPosition(null)
    const controller = new AbortController()
    const options = { capture: true, passive: true, signal: controller.signal }
    // WebView2 emits wheel without scroll when the panel is already at its limit.
    for (const event of ['wheel', 'scroll', 'resize', 'pointerdown', 'pointercancel']) {
      window.addEventListener(event, dismiss, options)
    }
    window.addEventListener(
      'pointerover',
      (event) => {
        if (!(event.target instanceof Node) || !position.target.contains(event.target)) dismiss()
      },
      options
    )
    window.addEventListener('blur', dismiss, { signal: controller.signal })
    return () => controller.abort()
  }, [position])

  return [position, setPosition] as const
}

export function MetricHoverDetail({ value, className = 'metric-caption' }: { value: string; className?: string }) {
  const anchorRef = useRef<HTMLSpanElement>(null)
  const textRef = useRef<HTMLSpanElement>(null)
  const [position, setPosition] = useMetricTooltip()
  const hasDetail = Boolean(value && value !== '-')

  const updatePosition = () => {
    const anchor = anchorRef.current
    const text = textRef.current
    if (!anchor || !text || !hasDetail || text.scrollWidth <= text.clientWidth + 1 || typeof window === 'undefined') {
      setPosition(null)
      return
    }

    const rect = anchor.getBoundingClientRect()
    const viewportMargin = 8
    const tooltipWidth = 280
    const maxLeft = Math.max(viewportMargin, window.innerWidth - viewportMargin - tooltipWidth)
    const left = Math.min(maxLeft, Math.max(viewportMargin, rect.left))
    const placement = rect.top < 72 ? 'below' : 'above'

    setPosition({
      target: anchor,
      left,
      top: placement === 'above' ? rect.top - 6 : rect.bottom + 6,
      placement
    })
  }

  return (
    <>
      <span
        ref={anchorRef}
        className={`${className} metric-hover-detail`.trim()}
        aria-label={hasDetail ? value : undefined}
        onPointerEnter={updatePosition}
        onPointerLeave={() => setPosition(null)}
      >
        <span ref={textRef} className="metric-hover-detail-text">
          {value}
        </span>
      </span>
      {position && typeof document !== 'undefined'
        ? createPortal(
            <span
              className={`metric-hover-detail-tooltip is-${position.placement}`}
              role="tooltip"
              style={{ left: position.left, top: position.top }}
            >
              {value}
            </span>,
            document.body
          )
        : null}
    </>
  )
}

function Meter({
  label,
  value,
  tone,
  caption,
  percent,
  dotTone
}: {
  label: ReactNode
  value: number
  tone: string
  caption: string
  percent?: string
  dotTone?: string
}) {
  return (
    <div className="meter-group">
      <div className="meter-header">
        <span className="meter-label">{label}</span>
        <MetricDetailsButton className="metric-chip-summary">
          {dotTone && <i className={`metric-dot ${dotTone}`} />}
          <MetricHoverDetail value={caption} />
          {percent && <span className="metric-percent">{percent}</span>}
        </MetricDetailsButton>
      </div>
      <div className="meter-track">
        <i className={`meter-fill ${tone}`} style={{ width: `${value}%` }} />
      </div>
    </div>
  )
}

function MemoryMeter({ metrics }: { metrics?: SystemMetrics }) {
  const total = parseUsageTotal(metrics?.memoryUsage)
  const app = parseMemory(metrics?.memoryAppUsage ?? '')
  const cache = parseMemory(metrics?.memoryCacheUsage ?? '')
  const kernel = parseMemory(metrics?.memoryKernelUsage ?? '')
  const memoryTone = getMetricTone(metrics?.memoryPercent ?? 0)
  // Detailed collectors use app/cache/kernel composition segments. Platforms
  // without that breakdown fall back to the same severity tone as the status dot.
  const segments =
    total > 0
      ? [
          {
            key: 'app',
            label: t.app,
            value: metrics?.memoryAppUsage ?? '-',
            width: Math.max(0, Math.min(100, (app / total) * 100))
          },
          {
            key: 'cache',
            label: t.cacheLabel,
            value: metrics?.memoryCacheUsage ?? '-',
            width: Math.max(0, Math.min(100, (cache / total) * 100))
          },
          {
            key: 'kernel',
            label: t.kernelLabel,
            value: metrics?.memoryKernelUsage ?? '-',
            width: Math.max(0, Math.min(100, (kernel / total) * 100))
          }
        ].filter((segment) => parseMemory(segment.value) > 0)
      : []

  const memoryTrackRef = useRef<HTMLDivElement>(null)
  const [memoryPopoverPosition, setMemoryPopoverPosition] = useMetricTooltip()
  const openMemoryPopover = (event: React.PointerEvent<HTMLSpanElement>) => {
    const anchor = memoryTrackRef.current
    if (!anchor || !segments.length || typeof window === 'undefined') {
      setMemoryPopoverPosition(null)
      return
    }

    const rect = anchor.getBoundingClientRect()
    const viewportMargin = 8
    const popoverWidth = 140
    const popoverHeight = (segments.length + 1) * 24 + 20
    const maxLeft = Math.max(viewportMargin, window.innerWidth - viewportMargin - popoverWidth)
    const left = Math.min(maxLeft, Math.max(viewportMargin, rect.right - popoverWidth))
    const placement = rect.top >= popoverHeight + viewportMargin ? 'above' : 'below'

    setMemoryPopoverPosition({
      target: event.currentTarget,
      left,
      top: placement === 'above' ? rect.top - 6 : rect.bottom + 6,
      placement
    })
  }
  const closeMemoryPopover = () => setMemoryPopoverPosition(null)

  return (
    <div className="meter-group memory-meter-group">
      <div className="meter-header">
        <span className="meter-label">{t.memory}</span>
        <MetricDetailsButton className="metric-chip-summary">
          <i className={`metric-dot ${memoryTone}`} />
          <span className="memory-hover-value" onPointerEnter={openMemoryPopover} onPointerLeave={closeMemoryPopover}>
            {segments.length ? (
              <span className="metric-hover-detail-text">{metrics?.memoryUsage}</span>
            ) : (
              <MetricHoverDetail value={metrics?.memoryUsage ?? '-'} />
            )}
          </span>
          <span className="metric-percent">{metrics ? `${metrics.memoryPercent}%` : '-'}</span>
        </MetricDetailsButton>
      </div>
      <div className="meter-track meter-track-stacked" ref={memoryTrackRef}>
        {segments.length ? (
          segments.map((segment) => (
            <i
              className={`meter-fill stacked ${segment.key}`}
              key={segment.key}
              style={{ width: `${segment.width}%` }}
            />
          ))
        ) : (
          <i className={`meter-fill ${memoryTone}`} style={{ width: `${metrics?.memoryPercent ?? 0}%` }} />
        )}
        <span
          aria-hidden="true"
          className="memory-hover-track-target"
          onPointerEnter={openMemoryPopover}
          onPointerLeave={closeMemoryPopover}
        />
      </div>
      {memoryPopoverPosition && segments.length && typeof document !== 'undefined'
        ? createPortal(
            <div
              className={`memory-hover-popover is-${memoryPopoverPosition.placement}`}
              role="tooltip"
              style={{ left: memoryPopoverPosition.left, top: memoryPopoverPosition.top }}
            >
              <span className="memory-hover-row">{metrics?.memoryUsage}</span>
              {segments.map((segment) => (
                <div className="memory-hover-row" key={segment.key}>
                  <i className={`metric-dot ${segment.key}`} />
                  <span className="label">{segment.label}</span>
                  <span className="value">{segment.value}</span>
                </div>
              ))}
            </div>,
            document.body
          )
        : null}
    </div>
  )
}

function DiskMeter({
  fileSystem,
  fileSystems,
  onFileSystemChange
}: {
  fileSystem?: SystemMetrics['fileSystemRows'][number]
  fileSystems: SystemMetrics['fileSystemRows']
  onFileSystemChange(value: string): void
}) {
  const rawPercent = fileSystem ? parseFloat(fileSystem.usagePercent) : Number.NaN
  const hasUsage = Number.isFinite(rawPercent)
  const percent = hasUsage ? clampPercent(rawPercent) : 0
  const caption = fileSystem ? `${fileSystem.available} / ${fileSystem.size}` : '-'

  return (
    <Meter
      label={
        <span className="disk-meter-label">
          <span>{t.disk}</span>
          {fileSystems.length > 1 ? (
            <DropdownSelect
              ariaLabel={t.disk}
              className="disk-select"
              hideArrow
              menuPlacement="auto"
              menuWidth="auto"
              options={fileSystems.map((row) => ({ value: row.mountPoint, label: row.mountPoint }))}
              onChange={onFileSystemChange}
              value={fileSystem?.mountPoint ?? ''}
            />
          ) : null}
        </span>
      }
      value={hasUsage ? percent : 0}
      tone={getMetricTone(percent)}
      caption={caption}
      percent={hasUsage ? `${percent}%` : '-'}
      dotTone={getMetricTone(percent)}
    />
  )
}

function GpuResourceMeter({ metrics, metric }: { metrics?: SystemMetrics; metric: ResourceMonitoringMetric }) {
  const gpuRows = metrics?.gpuInfoRows ?? []

  if (!gpuRows.length) {
    return null
  }

  return (
    <div className="gpu-monitor-group">
      {gpuRows.map((row, index) => {
        const gpuLabel = gpuRows.length > 1 ? `${t.gpu} ${index + 1}` : t.gpu
        const metricLabelKey =
          metric === 'gpuMemory' ? 'gpuMemory' : metric === 'gpuTemperature' ? 'gpuTemperature' : 'gpuPower'
        const metricLabel = gpuRows.length > 1 ? `${t[metricLabelKey]} ${index + 1}` : t[metricLabelKey]
        const usage = clampPercent(row.usagePercent ?? 0)
        const memory = clampPercent(row.memoryPercent ?? 0)
        const memoryCaption = `${row.memoryUsed ?? '-'} / ${row.memory || '-'}`
        return (
          <div className="gpu-monitor-card" key={`${metric}-${row.model}-${index}`}>
            {metric === 'gpu' ? (
              <Meter
                label={gpuLabel}
                value={usage}
                tone={getMetricTone(usage)}
                caption={row.model}
                percent={row.usagePercent == null ? '-' : `${usage}%`}
              />
            ) : null}
            {metric === 'gpuMemory' ? (
              <Meter
                label={metricLabel}
                value={memory}
                tone={getMetricTone(memory)}
                caption={memoryCaption}
                percent={row.memoryPercent == null ? '-' : `${memory}%`}
                dotTone={getMetricTone(memory)}
              />
            ) : null}
            {metric === 'gpuTemperature' ? (
              <GpuMetricLine label={metricLabel} value={formatGpuTemperature(row)} />
            ) : null}
            {metric === 'gpuPower' ? <GpuMetricLine label={metricLabel} value={formatGpuPower(row)} /> : null}
          </div>
        )
      })}
    </div>
  )
}

function GpuMetricLine({ label, value }: { label: string; value: string }) {
  return (
    <div className="metric-line gpu-monitor-line">
      <span>{label}</span>
      <MetricDetailsButton className="value">
        <MetricHoverDetail className="metric-line-hover-detail" value={value} />
      </MetricDetailsButton>
    </div>
  )
}

export function CollapsedResourceMeters({
  fileSystem,
  metrics,
  visibleMetrics
}: {
  fileSystem?: SystemMetrics['fileSystemRows'][number]
  metrics?: SystemMetrics
  visibleMetrics: ResourceMonitoringMetric[]
}) {
  const diskPercent = parseUsagePercent(fileSystem?.usagePercent)
  const itemsByMetric: Partial<Record<ResourceMonitoringMetric, { label: string; value: number; detail: string }>> = {
    cpu: {
      label: t.cpu,
      value: metrics?.cpuPercent ?? 0,
      detail: metrics ? `${metrics.cpuPercent}%` : '-'
    },
    memory: {
      label: t.memory,
      value: metrics?.memoryPercent ?? 0,
      detail: metrics?.memoryUsage ?? '-'
    },
    swap: { label: t.swap, value: metrics?.swapPercent ?? 0, detail: metrics?.swapUsage ?? '-' },
    disk: {
      label: t.disk,
      value: fileSystem ? diskPercent : 0,
      detail: fileSystem ? `${fileSystem.available} / ${fileSystem.size}` : '-'
    }
  }
  const items = visibleMetrics.flatMap((key) => {
    const item = itemsByMetric[key]
    return item ? [{ key, ...item }] : []
  })

  return (
    <div className="collapsed-resource-meters" aria-label={items.map((item) => item.label).join(' ')}>
      {items.map((item) => {
        const value = clampPercent(item.value)
        const tone = getMetricTone(value)
        const title = `${item.label}: ${item.detail}${item.key === 'cpu' ? '' : ` · ${value}%`}`
        return (
          <div
            className={`collapsed-resource-meter collapsed-resource-${item.key}`}
            key={item.key}
            aria-label={title}
            title={title}
          >
            <span className="collapsed-resource-track">
              <i className={`collapsed-resource-fill ${tone}`} style={{ height: `${value}%` }} />
            </span>
            <span className="collapsed-resource-info" aria-hidden="true">
              <span className="collapsed-resource-label">{item.label}</span>
              <span className="collapsed-resource-value">{value}%</span>
            </span>
          </div>
        )
      })}
    </div>
  )
}

function clampPercent(value: number) {
  if (!Number.isFinite(value)) {
    return 0
  }
  return Math.max(0, Math.min(100, Math.round(value)))
}

function parseUsagePercent(value?: string) {
  if (!value) {
    return 0
  }
  return clampPercent(parseFloat(value))
}

export function selectPrimaryFileSystem(rows: SystemMetrics['fileSystemRows']) {
  return (
    rows.find((row) => row.mountPoint === '/') ??
    rows.find((row) => /^c:\\?$/i.test(row.mountPoint)) ??
    rows.find((row) => !isEphemeralFileSystem(row))
  )
}

export function isEphemeralFileSystem(row: SystemMetrics['fileSystemRows'][number]) {
  const mountPoint = row.mountPoint.toLowerCase()
  const name = row.name.toLowerCase()

  return (
    /^\/(?:dev|proc|sys|run|tmp)(?:\/|$)/.test(mountPoint) ||
    /^(?:tmpfs|devtmpfs|proc|sysfs|overlay|squashfs|ramfs)/.test(name)
  )
}

function parseUsageTotal(usage?: string) {
  if (!usage || !usage.includes('/')) return 0
  return parseMemory(usage.split('/')[1] ?? '')
}

function formatUptime(uptimeSeconds?: number, fallback?: string) {
  if (!uptimeSeconds || uptimeSeconds < 0) {
    return formatLegacyUptime(fallback)
  }

  const days = Math.floor(uptimeSeconds / 86400)
  const hours = Math.floor((uptimeSeconds % 86400) / 3600)
  const minutes = Math.floor((uptimeSeconds % 3600) / 60)
  const parts: string[] = []

  if (days > 0) {
    parts.push(`${days}${t.uptimeDayUnit}`)
  }
  if (hours > 0) {
    parts.push(`${hours}${t.uptimeHourUnit}`)
  }
  if (!days && !hours && minutes > 0) {
    parts.push(`${minutes}${t.uptimeMinuteUnit}`)
  }

  return parts.length ? parts.join(' ') : t.uptimeJustNow
}

function formatLegacyUptime(fallback?: string) {
  if (!fallback) {
    return '-'
  }

  const value = fallback.trim()
  if (!value) {
    return '-'
  }

  const enDayHourMatch = value.match(/^(\d+)\s+days?,\s+(\d+):(\d+)$/i)
  if (enDayHourMatch) {
    const [, days, hours, minutes] = enDayHourMatch
    return compactUptimeParts([
      `${days}${t.uptimeDayUnit}`,
      Number(hours) > 0 ? `${Number(hours)}${t.uptimeHourUnit}` : '',
      Number(minutes) > 0 ? `${Number(minutes)}${t.uptimeMinuteUnit}` : ''
    ])
  }

  const enDayMatch = value.match(/^(\d+)\s+days?$/i)
  if (enDayMatch) {
    return `${enDayMatch[1]}${t.uptimeDayUnit}`
  }

  const enHourMinuteMatch = value.match(/^(\d+):(\d+)$/)
  if (enHourMinuteMatch) {
    const [, hours, minutes] = enHourMinuteMatch
    return compactUptimeParts([
      Number(hours) > 0 ? `${Number(hours)}${t.uptimeHourUnit}` : '',
      Number(minutes) > 0 ? `${Number(minutes)}${t.uptimeMinuteUnit}` : ''
    ])
  }

  return value
}

function compactUptimeParts(parts: string[]) {
  const filtered = parts.filter(Boolean)
  return filtered.length ? filtered.join(' ') : t.uptimeJustNow
}

export function getMetricTone(percent: number) {
  // Status meters use the shared tone-* classes so dot/fill styling stays aligned.
  if (percent >= 85) return 'tone-danger'
  if (percent >= 60) return 'tone-warning'
  return 'tone-success'
}
