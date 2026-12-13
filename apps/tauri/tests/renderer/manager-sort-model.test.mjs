import assert from 'node:assert/strict'
import test from 'node:test'
import {
  applySavedManagerOrder,
  moveManagerRowInView,
  sortManagerRows,
  sortManagerTreeRows
} from '../../src/renderer/features/common/manager-sort-model.ts'

test('manager sort uses natural text, numeric values and keeps missing values last', () => {
  const rows = [
    { id: 'ten', label: 'Host 10', references: 10 },
    { id: 'two', label: 'Host 2', references: 2 },
    { id: 'none', label: '', references: 0 }
  ]
  const keys = (items) => items.map(({ id }) => id)
  const valueOf = (row, column) => row[column]
  assert.deepEqual(keys(sortManagerRows(rows, 'label-asc', valueOf)), ['two', 'ten', 'none'])
  assert.deepEqual(keys(sortManagerRows(rows, 'label-desc', valueOf)), ['ten', 'two', 'none'])
  assert.deepEqual(keys(sortManagerRows(rows, 'references-asc', valueOf)), ['none', 'two', 'ten'])
  assert.deepEqual(keys(rows), ['ten', 'two', 'none'])
})

test('tree sorting keeps folders in their existing order and restores exact manual order', () => {
  const rows = [
    { name: 'z-command', command: 'uptime' },
    { name: 'Z folder' },
    { name: 'a-command', command: 'df' },
    { name: 'A folder' }
  ]
  const isFolder = (row) => row.command === undefined
  const valueOf = (row, column) => row[column]
  assert.equal(sortManagerTreeRows(rows, 'manual', isFolder, valueOf), rows)
  assert.deepEqual(
    sortManagerTreeRows(rows, 'command-asc', isFolder, valueOf).map(({ name }) => name),
    ['Z folder', 'A folder', 'a-command', 'z-command']
  )
})

test('type sorting includes folders and reverses their position with the direction', () => {
  const rows = [
    { type: 'command-template', name: 'Command' },
    { type: 'command-folder', name: 'Folder' }
  ]
  const byType = (row) => row.type
  const isFolder = (row) => row.type === 'command-folder'
  assert.deepEqual(
    sortManagerTreeRows(rows, 'type-asc', isFolder, byType).map(({ name }) => name),
    ['Folder', 'Command']
  )
  assert.deepEqual(
    sortManagerTreeRows(rows, 'type-desc', isFolder, byType).map(({ name }) => name),
    ['Command', 'Folder']
  )
})

test('dragging with a filter changes visible slots and preserves hidden positions', () => {
  const rows = ['ssh', 'http-tunnel', 'socks5', 'http-connect']
  const visible = ['ssh', 'socks5', 'http-connect']
  assert.deepEqual(moveManagerRowInView(rows, visible, 'ssh', 'socks5', 'bottom'), [
    'socks5',
    'http-tunnel',
    'ssh',
    'http-connect'
  ])
  assert.deepEqual(moveManagerRowInView(rows, visible, 'http-connect', 'ssh', 'top'), [
    'http-connect',
    'http-tunnel',
    'ssh',
    'socks5'
  ])
  assert.equal(moveManagerRowInView(rows, visible, 'ssh', 'http-tunnel', 'top'), rows)
  assert.deepEqual(
    applySavedManagerOrder(rows, ['deleted', 'socks5', 'ssh'], (id) => id),
    ['socks5', 'ssh', 'http-tunnel', 'http-connect']
  )
})
