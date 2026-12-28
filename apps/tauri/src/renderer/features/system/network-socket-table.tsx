import { useMemo, useRef } from 'react'
import { useVirtualizer } from '@tanstack/react-virtual'
import type { CSSProperties, MouseEvent, ReactNode } from 'react'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { TableColumnResizer } from '../../components/common/table-column-resizer/table-column-resizer'
import { useRememberedColumnWidths } from '../common/table-column-layout/table-column-layout'
import { AppIcon } from '../common/app-icon'
import { sortNetworkRows, type NetworkTableSort } from './network-connections-model'
import { MetricHoverDetail } from './system-resource-meters'

const ROW_HEIGHT = 24

export const TABLE_BLANK_SPACE =
  '.network-connections-workspace, .system-info-header, .network-connections-toolbar, .network-sockets-table-region, .network-sockets-scroll, .network-connections-detail-title, .process-command-detail'

function isTextSelection(event: MouseEvent) {
  const selection = window.getSelection()
  return event.detail > 0 && selection && !selection.isCollapsed && selection.containsNode(event.currentTarget, true)
}

export function NetworkSocketTable({
  headers,
  initialRowKey,
  minWidth = headers.length * 110,
  layoutId,
  rows: sourceRows,
  sort,
  onSortChange,
  empty
}: {
  headers: string[]
  initialRowKey?: string
  minWidth?: number
  layoutId: string
  rows: Array<{
    key: string
    cells: ReactNode[]
    sortValues: Array<string | number | null>
    selected?: boolean
    onSelect?(): void
  }>
  sort: NetworkTableSort
  onSortChange(sort: NetworkTableSort): void
  empty: string
}) {
  const rows = useMemo(() => sortNetworkRows(sourceRows, sort), [sourceRows, sort])
  const [widths, setWidths, commitWidths] = useRememberedColumnWidths(layoutId, headers.length)
  const scrollRef = useRef<HTMLDivElement>(null)
  const virtualizer = useVirtualizer({
    count: rows.length,
    getScrollElement: () => scrollRef.current,
    estimateSize: () => ROW_HEIGHT,
    initialOffset: () =>
      initialRowKey ? Math.max(0, rows.findIndex((row) => row.key === initialRowKey) - 2) * ROW_HEIGHT : 0,
    getItemKey: (index) => rows[index].key,
    overscan: 8
  })
  const items = virtualizer.getVirtualItems()
  return (
    <div className="network-sockets-table-region" style={{ '--socket-row-height': `${ROW_HEIGHT}px` } as CSSProperties}>
      <div
        className="network-sockets-scroll"
        ref={scrollRef}
        onScrollEnd={({ currentTarget }) => {
          const top = Math.round(currentTarget.scrollTop / ROW_HEIGHT) * ROW_HEIGHT
          if (currentTarget.scrollTop !== top) currentTarget.scrollTop = top
        }}
      >
        <table
          className="network-sockets-table"
          style={{
            // Keep WebKit from clamping scrollTop while virtual rows are replaced.
            height: rows.length ? virtualizer.getTotalSize() + ROW_HEIGHT : undefined,
            width: widths ? `max(100%, ${widths.reduce((sum, width) => sum + width, 0)}px)` : '100%',
            minWidth: widths ? undefined : minWidth
          }}
        >
          {widths ? (
            <colgroup>
              {widths.map((width, index) => (
                <col key={index} style={{ width }} />
              ))}
            </colgroup>
          ) : null}
          <thead>
            <tr>
              {headers.map((header, index) => (
                <th
                  key={header}
                  scope="col"
                  aria-sort={sort.column === index ? (sort.direction === 'asc' ? 'ascending' : 'descending') : 'none'}
                >
                  <span
                    className="network-sockets-sort"
                    role="button"
                    tabIndex={0}
                    onClick={(event) => {
                      if (isTextSelection(event)) return
                      onSortChange({
                        column: index,
                        direction: sort.column === index && sort.direction === 'asc' ? 'desc' : 'asc'
                      })
                    }}
                    onKeyDown={(event) => {
                      if (event.key !== 'Enter' && event.key !== ' ') return
                      event.preventDefault()
                      onSortChange({
                        column: index,
                        direction: sort.column === index && sort.direction === 'asc' ? 'desc' : 'asc'
                      })
                    }}
                  >
                    <AlignedLabel className="table-column-heading">{header}</AlignedLabel>
                    {sort.column === index ? (
                      <AppIcon name={sort.direction === 'asc' ? 'arrow-up' : 'arrow-down'} size={11} />
                    ) : null}
                  </span>
                  {index > 0 ? (
                    <TableColumnResizer label={headers[index - 1]} onResize={setWidths} onResizeEnd={commitWidths} />
                  ) : null}
                </th>
              ))}
            </tr>
          </thead>
          <tbody>
            {items.length > 0 && (
              <tr aria-hidden="true">
                <td colSpan={headers.length} style={{ height: items[0].start, padding: 0 }} />
              </tr>
            )}
            {items.map((item) => {
              const row = rows[item.index]
              return (
                <tr
                  key={row.key}
                  className={`network-socket-row ${item.index % 2 ? 'is-alternate' : ''} ${row.selected ? 'is-selected' : ''}`}
                  onClick={(event) => {
                    if (!isTextSelection(event)) row.onSelect?.()
                  }}
                  aria-selected={row.onSelect ? Boolean(row.selected) : undefined}
                >
                  {row.cells.map((cell, i) => (
                    <td key={i}>
                      {typeof cell === 'string' || typeof cell === 'number' ? (
                        <MetricHoverDetail className="network-socket-hover-detail" value={String(cell)} />
                      ) : (
                        cell
                      )}
                    </td>
                  ))}
                </tr>
              )
            })}
            {/* Reserve the scroll range before the first measurement so initialOffset can take effect. */}
            {rows.length > 0 && (
              <tr aria-hidden="true">
                <td
                  colSpan={headers.length}
                  style={{ height: virtualizer.getTotalSize() - (items.at(-1)?.end ?? 0), padding: 0 }}
                />
              </tr>
            )}
            {!rows.length && (
              <tr>
                <td colSpan={headers.length} className="network-sockets-empty">
                  {empty}
                </td>
              </tr>
            )}
          </tbody>
        </table>
      </div>
      <VerticalScrollbar scrollRef={scrollRef} />
    </div>
  )
}
