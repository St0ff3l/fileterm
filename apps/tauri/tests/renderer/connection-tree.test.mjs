import assert from 'node:assert/strict'
import test from 'node:test'
import {
  buildConnectionTree,
  connectionFolderOptions,
  flattenConnectionProfiles,
  sortConnectionNodes
} from '../../src/renderer/features/connections/connection-tree.ts'

test('folder choices follow the connection tree and include paths for nested folders', () => {
  const { roots, map } = buildConnectionTree(
    [
      { id: 'web', name: 'Web', type: 'ssh', parentId: 'production-web' },
      { id: 'local', name: 'Local', type: 'ssh' }
    ],
    [
      { id: 'production-web', name: 'Web', type: 'folder', parentId: 'production' },
      { id: 'empty', name: 'Empty', type: 'folder', order: 20 },
      { id: 'production', name: 'Production', type: 'folder', order: 10 }
    ]
  )

  assert.deepEqual(connectionFolderOptions(roots), [
    { value: 'production', label: 'Production' },
    { value: 'production-web', label: 'Production / Web' },
    { value: 'empty', label: 'Empty' }
  ])
  assert.deepEqual(
    flattenConnectionProfiles([map.get('production')]).map(({ id }) => id),
    ['web']
  )
})

test('connection sorting preserves manual order and compares IP segments numerically', () => {
  const { roots } = buildConnectionTree(
    [
      { id: 'ten', name: 'Host 10', host: '192.168.0.10', type: 'ssh' },
      { id: 'two', name: 'Host 2', host: '192.168.0.2', type: 'ssh' },
      { id: 'serial', name: 'Serial', host: '', type: 'serial' }
    ],
    [{ id: 'folder', name: 'Servers', type: 'folder' }]
  )
  const ids = (rows) => rows.map(({ id }) => id)
  assert.deepEqual(ids(sortConnectionNodes(roots, 'host-asc')), ['folder', 'two', 'ten', 'serial'])
  assert.deepEqual(ids(sortConnectionNodes(roots, 'host-desc')), ['folder', 'ten', 'two', 'serial'])
  assert.deepEqual(ids(sortConnectionNodes(roots, 'name-asc')), ['folder', 'two', 'ten', 'serial'])
  assert.deepEqual(ids(sortConnectionNodes(roots, 'manual')), ['ten', 'two', 'serial', 'folder'])
})

test('overview flattening follows the connection sort at every folder level', () => {
  const { roots, map } = buildConnectionTree(
    [
      { id: 'root', name: 'Root', type: 'ssh', order: 0 },
      { id: 'z', name: 'Z', host: '192.168.0.10', type: 'ssh', parentId: 'group', order: 10 },
      { id: 'a', name: 'A', host: '192.168.0.2', type: 'ftp', parentId: 'group', order: 20 }
    ],
    [{ id: 'group', name: 'Folder', type: 'folder', order: 100 }]
  )
  const ids = (rows) => rows.map(({ id }) => id)
  assert.deepEqual(ids(flattenConnectionProfiles(roots)), ['root', 'z', 'a'])
  assert.deepEqual(ids(flattenConnectionProfiles(roots, 'name-asc')), ['a', 'z', 'root'])
  assert.deepEqual(ids(flattenConnectionProfiles(roots, 'type-asc')), ['a', 'z', 'root'])
  assert.deepEqual(ids(flattenConnectionProfiles(map.get('group').children, 'host-asc')), ['a', 'z'])
  assert.deepEqual(ids(flattenConnectionProfiles(map.get('group').children, 'host-desc')), ['z', 'a'])
})
