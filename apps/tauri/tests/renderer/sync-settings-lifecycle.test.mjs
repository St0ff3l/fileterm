import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const source = readFileSync(
  new URL('../../src/renderer/features/settings/settings-modal/controller/sync.ts', import.meta.url),
  'utf8'
)
const defer = () => {
  let resolve
  const promise = new Promise((done) => {
    resolve = done
  })
  return { promise, resolve }
}
const flush = async () => {
  for (let i = 0; i < 8; i++) await Promise.resolve()
}

test('leaving and reopening sync settings ignores both old replies and old completion', async () => {
  let effect
  const exports = {}
  vm.runInNewContext(ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS } }).outputText, {
    exports,
    require: (name) =>
      name === 'react'
        ? {
            useEffect: (callback) => {
              effect = callback
            }
          }
        : {},
    performance
  })
  const first = defer()
  const second = defer()
  const oldS3 = defer()
  const freshS3 = defer()
  let calls = 0
  const seen = []
  const state = {
    activeTab: 'sync',
    syncOperationRef: { current: null },
    desktopApi: {
      getWebDavSyncConfig: () => (++calls === 1 ? first.promise : second.promise),
      getS3BackupConfig: () => (calls === 1 ? oldS3.promise : freshS3.promise)
    },
    setSyncConfig: (v) => seen.push(['webdav', v]),
    setS3Config: (v) => seen.push(['s3', v]),
    setSyncFeedback: () => {},
    setS3Feedback: () => {},
    setSyncOperation: () => {}
  }
  exports.useSyncSettingsController({ state, openSecuritySettings() {} })
  const stop = effect()
  first.resolve('old webdav')
  await flush()
  stop()
  exports.useSyncSettingsController({ state, openSecuritySettings() {} })
  effect()
  oldS3.resolve('old s3')
  await flush()
  assert.equal(state.syncOperationRef.current, 'load')
  second.resolve('new webdav')
  await flush()
  freshS3.resolve('new s3')
  await flush()
  assert.deepEqual(seen, [
    ['webdav', 'old webdav'],
    ['webdav', 'new webdav'],
    ['s3', 'new s3']
  ])
  assert.equal(state.syncOperationRef.current, null)
})
