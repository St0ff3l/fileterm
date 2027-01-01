import assert from 'node:assert/strict'
import test from 'node:test'
import { commandTemplatesForFolder } from '../../src/renderer/features/commands/command-utils.ts'
import { getCommandBatchTargets } from '../../src/renderer/features/server-management/server-command-batch-model.ts'

test('batch selection binds one eligible SSH session per profile to its current revision', () => {
  const tab = (id, profileId, extra) => ({ id, profileId, sessionType: 'ssh', ...extra })
  const session = (profileId, extra) => ({
    profileId,
    connected: true,
    capabilities: { shellIntegration: true },
    aiSessionRevision: '11',
    ...extra
  })
  const tabs = [
    tab('offline', 'a'),
    tab('visible', 'a'),
    tab('duplicate', 'a'),
    tab('overview-background', 'b', { isBackground: true }),
    tab('external-background', 'c', { isBackground: true, source: 'mcp' }),
    tab('device', 'd'),
    tab('exec-disabled', 'e'),
    tab('stale', 'f'),
    tab('wrong-type', 'g', { sessionType: 'telnet' })
  ]
  const sessions = {
    offline: session('a', { connected: false }),
    visible: session('a'),
    duplicate: session('a', { aiSessionRevision: '12' }),
    'overview-background': session('b', { aiSessionRevision: '13' }),
    'external-background': session('c'),
    device: session('d', { deviceMode: 'network-device' }),
    'exec-disabled': session('e', { capabilities: { shellIntegration: false } }),
    stale: session('different-profile'),
    'wrong-type': session('g')
  }

  assert.deepEqual(
    [
      ...getCommandBatchTargets(
        tabs,
        sessions,
        'abcdefg'.split('').map((id) => ({ id, type: 'ssh' }))
      ).values()
    ],
    [
      { profileId: 'a', tabId: 'visible', sessionRevision: '11' },
      { profileId: 'b', tabId: 'overview-background', sessionRevision: '13' }
    ]
  )
  assert.equal(getCommandBatchTargets([tab('visible', 'a')], sessions, [{ id: 'a', type: 'ftp' }]).size, 0)
  assert.equal(
    getCommandBatchTargets([tab('visible', 'a')], sessions, [{ id: 'a', type: 'ssh', deviceMode: 'network-device' }])
      .size,
    0
  )
  assert.equal(getCommandBatchTargets([tab('visible', 'a')], sessions, []).size, 0)
})

test('the shared command list keeps saved ordering and respects the selected folder', () => {
  const templates = [
    { id: 'c', name: 'Third', order: 300, parentId: 'ops' },
    { id: 'a', name: 'First', order: 100, parentId: 'ops' },
    { id: 'b', name: 'Second', order: 200 }
  ]
  const ids = (folder) => commandTemplatesForFolder(templates, folder).map(({ id }) => id)
  assert.deepEqual(ids('all'), ['a', 'b', 'c'])
  assert.deepEqual(ids('ops'), ['a', 'c'])
  assert.deepEqual(ids('ungrouped'), ['b'])
  assert.deepEqual(ids('empty'), [])
})
