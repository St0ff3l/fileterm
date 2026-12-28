import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { useState } from 'react'
import type { SessionSnapshot } from '@fileterm/core'
import { Input } from '../../components/common/input/input'
import { formatMessage, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { monitoringIsObscured } from './monitoring-overlay'
import type { NetworkTableSort } from './network-connections-model'
import { NetworkSocketTable, TABLE_BLANK_SPACE } from './network-socket-table'
import { getMetricTone, parseMemory } from './system-resource-meters'
import './system-info-header.css'
import './network-connections-workspace.css'
import './process-workspace.css'

function unavailableMessage(session: SessionSnapshot | null) {
  if (!session?.connected) return t.monitoringSshDisconnected
  if (session.capabilities?.resourceMonitoring === false) return t.monitoringUnsupported
  if (session.monitoring?.phase === 'stopped') return t.monitoringStopped
  if (session.monitoring?.phase === 'starting') return t.monitoringStarting
  if (monitoringIsObscured(session)) return t.monitoringPaused
  return ''
}

export function ProcessWorkspace({ session, initialPid }: { session: SessionSnapshot | null; initialPid?: number }) {
  const [query, setQuery] = useState('')
  const [selectedPid, setSelectedPid] = useState(initialPid)
  const [sort, setSort] = useState<NetworkTableSort>({ column: 3, direction: 'desc' })
  const unavailable = unavailableMessage(session)
  const processes = unavailable ? [] : (session?.systemMetrics?.topProcesses ?? [])
  const text = query.trim().toLowerCase()
  const visible = text
    ? processes.filter((row) => `${row.pid} ${row.user} ${row.command}`.toLowerCase().includes(text))
    : processes
  const selected = visible.find((row) => row.pid === selectedPid)
  const time = session?.monitoring?.lastSampleAt

  return (
    <section
      className="network-connections-workspace process-workspace"
      onClick={(event) => {
        if ((event.target as Element).matches(TABLE_BLANK_SPACE)) setSelectedPid(undefined)
      }}
    >
      <header className="system-info-header">
        <strong>{t.processDetails}</strong>
        <p>{t.processDescription}</p>
      </header>
      <div className="network-connections-toolbar">
        <Input
          type="search"
          value={query}
          onChange={(event) => setQuery(event.target.value)}
          onKeyDown={(event) => {
            if (event.key === 'Escape') setQuery('')
          }}
          prefix={<AppIcon name="search" />}
          placeholder={t.processFilter}
          aria-label={t.processFilter}
        />
        <p className="network-connections-status" role="status">
          {!unavailable && (
            <>
              <span>
                {t.processList} · {text ? `${visible.length} / ` : ''}
                {processes.length}
              </span>
              {time ? (
                <span>{formatMessage(t.monitoringLastUpdate, { time: new Date(time).toLocaleTimeString() })}</span>
              ) : null}
            </>
          )}
        </p>
      </div>
      <NetworkSocketTable
        layoutId="processes"
        minWidth={360}
        initialRowKey={initialPid?.toString()}
        sort={sort}
        onSortChange={setSort}
        headers={['PID', t.user, t.memory, t.cpu, t.processCommand]}
        empty={unavailable || t.processEmpty}
        rows={visible.map((row) => {
          const cpu = Number(row.cpu)
          return {
            key: String(row.pid),
            selected: row === selected,
            onSelect: () => setSelectedPid(row.pid),
            sortValues: [
              row.pid,
              row.user || null,
              row.memoryBytes ?? parseMemory(row.memory) * 1024,
              cpu,
              row.command
            ],
            cells: [
              <button key="pid" type="button" className="network-port-button" aria-pressed={row === selected}>
                <AlignedLabel alignTo="button">{row.pid}</AlignedLabel>
              </button>,
              row.user || '—',
              row.memory,
              <span key="cpu" className="process-cpu">
                <span className="meter-track" aria-hidden="true">
                  {cpu > 0 && <i className={`meter-fill ${getMetricTone(cpu)}`} style={{ width: `${cpu}%` }} />}
                </span>
                <span className="process-cpu-value">{row.cpu}%</span>
              </span>,
              row.command || '—'
            ]
          }
        })}
      />
      {selected && (
        <div className="process-command-detail">
          <strong>
            PID {selected.pid} · {selected.user || '—'}
          </strong>
          <code>{selected.command || '—'}</code>
        </div>
      )}
    </section>
  )
}
