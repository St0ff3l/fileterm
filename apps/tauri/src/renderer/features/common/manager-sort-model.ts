const collator = new Intl.Collator(undefined, { numeric: true, sensitivity: 'base' })

export function sortManagerRows<T>(
  rows: T[],
  sort: string,
  valueOf: (row: T, column: string) => string | number | undefined
): T[] {
  if (sort === 'manual') return rows
  const [column, direction] = sort.split('-')
  return [...rows].sort((left, right) => {
    const a = valueOf(left, column)
    const b = valueOf(right, column)
    const aMissing = a === undefined || a === ''
    const bMissing = b === undefined || b === ''
    if (aMissing || bMissing) return Number(aMissing) - Number(bMissing)
    const compared = typeof a === 'number' && typeof b === 'number' ? a - b : collator.compare(String(a), String(b))
    return direction === 'desc' ? -compared : compared
  })
}

export function sortManagerTreeRows<T>(
  rows: T[],
  sort: string,
  isFolder: (row: T) => boolean,
  valueOf: (row: T, column: string) => string | number | undefined
): T[] {
  if (sort === 'manual' || sort.startsWith('type-')) return sortManagerRows(rows, sort, valueOf)
  return [
    ...rows.filter(isFolder),
    ...sortManagerRows(
      rows.filter((row) => !isFolder(row)),
      sort,
      valueOf
    )
  ]
}

export function applySavedManagerOrder<T>(rows: T[], savedIds: string[], idOf: (row: T) => string): T[] {
  if (!savedIds.length) return rows
  const rank = new Map(savedIds.map((id, index) => [id, index]))
  return [...rows].sort((left, right) => (rank.get(idOf(left)) ?? rank.size) - (rank.get(idOf(right)) ?? rank.size))
}

export function moveManagerRowInView(
  allIds: string[],
  visibleIds: string[],
  source: string,
  target: string,
  position: 'top' | 'bottom'
): string[] {
  if (source === target || !visibleIds.includes(source) || !visibleIds.includes(target)) return allIds
  const moved = visibleIds.filter((id) => id !== source)
  moved.splice(moved.indexOf(target) + (position === 'bottom' ? 1 : 0), 0, source)

  // Preserve the positions of rows hidden by the current search or protocol filter.
  const visible = new Set(visibleIds)
  let next = 0
  return allIds.map((id) => (visible.has(id) ? moved[next++] : id))
}
