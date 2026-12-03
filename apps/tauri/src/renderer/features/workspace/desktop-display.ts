import { useEffect, useState } from 'react'
import { RDP_DESKTOP_SCALES, type DesktopViewMode } from '@fileterm/core'
import { probeTopologyServices } from '../../../bridge/tauri-api'

export type DesktopMonitorView = 'all' | '1' | '2'

export type DesktopCanvasMetrics = {
  effectiveDpr: number
  scale: number
  renderedMonitorWidth: number
  renderedCanvasWidth: number
  renderedCanvasHeight: number
  pixelExact: boolean
  useNearestFilter: boolean
  displayScale: string
}

export function resolveDesktopResolutionMode(
  savedResolution: string | undefined,
  isRdp: boolean,
  resizeOnReconnect = false
): string {
  if (savedResolution === 'keep' || (savedResolution && /^\d+x\d+$/.test(savedResolution))) return savedResolution
  if (resizeOnReconnect) return 'keep'
  return savedResolution === 'follow' || isRdp ? 'follow' : 'keep'
}

export function resolutionForDesktopViewport(
  view: { width: number; height: number },
  retinaScale: boolean,
  dpr: number
): string | undefined {
  if (view.width <= 0 || view.height <= 0) return undefined
  const factor = retinaScale ? Math.max(1, Math.min(2, dpr || 1)) : 1
  const width = Math.floor(Math.min(3840, Math.max(320, view.width * factor)) / 2) * 2
  const height = Math.floor(Math.min(2160, Math.max(240, view.height * factor)) / 2) * 2
  return `${width}x${height}`
}

/**
 * Picks the remote desktop DPI scale percentage to send with an automatic resize.
 * Uses any explicit profile override first, otherwise snaps the macOS/host DPR when Retina scaling is enabled.
 */
export function resolveEffectiveRdpScale(
  explicitScale: number | undefined,
  retinaScale: boolean,
  dpr: number
): number | undefined {
  if (explicitScale && explicitScale > 0) return explicitScale
  if (!retinaScale || !Number.isFinite(dpr) || dpr <= 1.05) return undefined
  const target = Math.round(dpr * 100)
  return RDP_DESKTOP_SCALES.reduce((best, candidate) =>
    Math.abs(candidate - target) < Math.abs(best - target) ? candidate : best
  )
}

/**
 * Computes physical-pixel-aware canvas CSS dimensions, nearest-neighbor crispness eligibility,
 * and the human-readable zoom percentage for remote desktop viewports.
 */
export function computeDesktopCanvasMetrics({
  remote,
  view,
  displayMode,
  retinaScale,
  dpr,
  activeMonitor
}: {
  remote: { width: number; height: number }
  view: { width: number; height: number }
  displayMode: DesktopViewMode
  retinaScale: boolean
  dpr: number
  activeMonitor: DesktopMonitorView
}): DesktopCanvasMetrics {
  const effectiveDpr = retinaScale ? Math.min(3, Math.max(1, dpr || 1)) : 1
  const actual = displayMode === 'actual'
  const stretch = displayMode === 'stretch'
  const monitorWidth = activeMonitor === 'all' ? remote.width : Math.max(1, Math.floor(remote.width / 2))
  const horizontalScale = monitorWidth ? view.width / monitorWidth : 1
  const verticalScale = remote.height ? view.height / remote.height : 1
  const scale =
    !remote.width || !remote.height ? 1 : actual ? 1 / effectiveDpr : Math.min(1, horizontalScale, verticalScale)
  const renderedMonitorWidth = stretch ? view.width : Math.round(monitorWidth * scale)
  const renderedCanvasWidth = stretch
    ? view.width * (activeMonitor === 'all' ? 1 : 2)
    : Math.round(remote.width * scale)
  const renderedCanvasHeight = stretch ? view.height : Math.round(remote.height * scale)
  const pixelExact =
    !stretch &&
    remote.width > 0 &&
    remote.height > 0 &&
    Math.abs(renderedCanvasWidth * effectiveDpr - remote.width) <= 1 &&
    Math.abs(renderedCanvasHeight * effectiveDpr - remote.height) <= 1
  const useNearestFilter = actual || pixelExact
  const displayScale = stretch
    ? `${Math.round(horizontalScale * 100)}% × ${Math.round(verticalScale * 100)}%`
    : `${Math.round(scale * (retinaScale && effectiveDpr > 1 ? effectiveDpr : 1) * 100)}%`
  return {
    effectiveDpr,
    scale,
    renderedMonitorWidth,
    renderedCanvasWidth,
    renderedCanvasHeight,
    pixelExact,
    useNearestFilter,
    displayScale
  }
}

/** Periodically probes TCP handshake latency to the active remote desktop host while connected. */
export function useDesktopHostLatency(
  enabled: boolean,
  tabId: string,
  host: string | undefined,
  port: number | undefined
): number | null {
  const [latencyMs, setLatencyMs] = useState<number | null>(null)

  useEffect(() => {
    const trimmedHost = host?.trim()
    if (!enabled || !trimmedHost || !port) {
      setLatencyMs(null)
      return
    }
    let cancelled = false
    const probe = async () => {
      try {
        const results = await probeTopologyServices([{ id: tabId, host: trimmedHost, port }])
        const measured = results[0]?.latencyMs
        if (!cancelled && typeof measured === 'number') setLatencyMs(measured)
      } catch {
        // Ignore transient probe errors and retain the previous sample while connected.
      }
    }
    void probe()
    const timer = window.setInterval(() => void probe(), 5000)
    return () => {
      cancelled = true
      window.clearInterval(timer)
    }
  }, [enabled, host, port, tabId])

  return latencyMs
}
