import type { GpuInfoRow, SystemMetrics } from '@fileterm/core'

interface SystemLoadLabels {
  busyLogicalProcessorsUnit: string
  busyLogicalProcessorsDescription: string
}

export function formatSystemLoad(
  metrics: Pick<SystemMetrics, 'load' | 'loadUnit'> | undefined,
  labels: SystemLoadLabels
) {
  if (!metrics?.load || metrics.load === '-') {
    return { value: '-', title: '' }
  }
  if (metrics.loadUnit === 'busy-logical-processors') {
    return {
      value: `${metrics.load}${labels.busyLogicalProcessorsUnit}`,
      title: labels.busyLogicalProcessorsDescription
    }
  }
  return { value: metrics.load, title: '' }
}

export function formatGpuTemperature(row: GpuInfoRow) {
  return row.temperatureCelsius == null ? '-' : `${Math.round(row.temperatureCelsius)}°C`
}

export function formatGpuPower(row: GpuInfoRow) {
  if (!row.powerUsage || row.powerUsage === '-') return '-'
  return row.powerLimit && row.powerLimit !== '-' ? `${row.powerUsage} / ${row.powerLimit}` : row.powerUsage
}
