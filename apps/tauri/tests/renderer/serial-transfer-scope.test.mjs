import assert from 'node:assert/strict'
import test from 'node:test'
import { matchesSerialTransferScope } from '../../src/renderer/features/serial/serial-transfer-scope.ts'

test('serial progress belongs to its tab and session while older servers remain compatible', () => {
  const progress = { tabId: 'serial', sessionRevision: 'two', status: 'running' }
  assert.equal(matchesSerialTransferScope(progress, 'serial', 'two'), true)
  assert.equal(matchesSerialTransferScope(progress, 'serial', 'one'), false)
  assert.equal(matchesSerialTransferScope(progress, 'other', 'two'), false)
  assert.equal(matchesSerialTransferScope(progress, 'serial', undefined), false)
  assert.equal(matchesSerialTransferScope({ tabId: 'serial', status: 'running' }, 'serial', 'two'), true)
})
