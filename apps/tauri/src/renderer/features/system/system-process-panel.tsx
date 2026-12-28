import '../workspace/workspace-list-rows.css'
import { useRef } from 'react'
import type { SystemMetrics } from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { t } from '../../i18n'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { MetricHoverDetail } from './system-resource-meters'

export function ProcessMetricPanel({
  onOpen,
  onSortModeChange,
  rows,
  sortMode
}: {
  onOpen?(pid?: number): void
  onSortModeChange(mode: 'memory' | 'cpu' | 'command'): void
  rows: SystemMetrics['topProcesses']
  sortMode: 'memory' | 'cpu' | 'command'
}) {
  return (
    <div className="system-process-panel">
      <div className="process-panel-header" data-file-panel-snap-target="process-tabs">
        <div className="mini-tabs">
          <span className={sortMode === 'memory' ? 'active' : ''} onClick={() => onSortModeChange('memory')}>
            <AlignedLabel>{t.memory}</AlignedLabel>
          </span>
          <span
            title={t.processCpuWholeMachine}
            className={sortMode === 'cpu' ? 'active' : ''}
            onClick={() => onSortModeChange('cpu')}
          >
            <AlignedLabel>{t.cpu}</AlignedLabel>
          </span>
          <span className={sortMode === 'command' ? 'active' : ''} onClick={() => onSortModeChange('command')}>
            <AlignedLabel>{t.command}</AlignedLabel>
          </span>
        </div>
        <Button
          className="process-details-trigger"
          variant="ghost"
          size="sm"
          disabled={!onOpen}
          title={t.processDetails}
          aria-label={t.processDetails}
          onClick={() => onOpen?.()}
        >
          <MaterialIcon name="open_in_new" />
        </Button>
      </div>
      <ProcessTable rows={rows} onOpen={onOpen} />
    </div>
  )
}

function ProcessTable({ rows, onOpen }: { rows: SystemMetrics['topProcesses']; onOpen?(pid: number): void }) {
  const processScrollRef = useRef<HTMLDivElement>(null)
  const displayRows = [...rows, ...Array<undefined>(Math.max(0, 4 - rows.length)).fill(undefined)]
  return (
    <div className="process-scroll-region">
      <div className="process-table" ref={processScrollRef}>
        {displayRows.map((row, i) =>
          row ? (
            <button
              type="button"
              className="process-row"
              key={row.pid}
              disabled={!onOpen}
              aria-description={`${t.processDetails} · PID ${row.pid}`}
              onClick={() => onOpen?.(row.pid)}
            >
              <span>{row.memory}</span>
              <span title={row.cpu ? t.processCpuWholeMachine : undefined}>{row.cpu ? `${row.cpu}%` : ''}</span>
              <span>
                <MetricHoverDetail className="process-hover-detail" value={row.command} />
              </span>
            </button>
          ) : (
            <div className="process-row" aria-hidden="true" key={`empty-${i}`} />
          )
        )}
      </div>
      <VerticalScrollbar ariaLabel={t.scrollContent} scrollRef={processScrollRef} />
    </div>
  )
}
