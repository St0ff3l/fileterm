/** xterm can replace cursor and selection rows outside the public paint range. */
export function changedTerminalRows(
  rows: Element,
  records: MutationRecord[],
  range?: { start: number; end: number }
): number[] {
  const count = rows.children.length
  const start = Math.max(0, range?.start ?? 0)
  const end = Math.min(count - 1, range?.end ?? -1)
  const indexes = Array.from({ length: end - start + 1 }, (_, index) => start + index)
  if (!records.length || indexes.length === count) return indexes

  // Nested mutations come from our own glyph wrappers.
  const changed = new Set<Node>()
  for (const { target } of records) {
    if (target.parentElement === rows) changed.add(target)
  }
  if (!changed.size) return indexes
  for (let i = 0; i < count; i++) {
    if ((i < start || i > end) && changed.has(rows.children[i])) indexes.push(i)
  }
  return indexes
}
