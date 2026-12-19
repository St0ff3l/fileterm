import assert from 'node:assert/strict'
import { spawnSync } from 'node:child_process'
import { fileURLToPath } from 'node:url'
import test from 'node:test'

test('samples both health streams without a debugger or passing through sensitive fields', () => {
  const line = (scope, body) => `1797696521072 [DEBUG] [${scope}] category=performance ${JSON.stringify(body)}`
  const input = [
    line('renderer:error', { event: 'renderer-health', private: 'secret' }),
    line('renderer:performance', { event: 'renderer-visibility' }),
    '1797696521072 [INFO] [app:windows-performance] category=performance {"event":',
    line('app:windows-performance', {
      event: 'windows-native-health',
      processes: {
        count: 3,
        memoryReadCount: 1,
        truncated: true,
        samples: [
          { pid: 22, privateBytes: 4000, role: 'secret' },
          { pid: 23, privateBytes: null }
        ]
      }
    }),
    line('renderer:performance', {
      event: 'renderer-health',
      terminalOutput: { acknowledgedBatches: 0, ackRetries: 1, chunk: 'secret' },
      native: {
        tokioAliveTasks: 7,
        terminalOutput: {
          inFlight: 1,
          queuedBytes: 0,
          windowProgress: [{ window: 'secret', oldestPendingDeliveryId: 0 }]
        }
      },
      terminalResources: { uniqueWebglAtlasGlyphs: 243, perTerminal: ['secret'] },
      ipcCallbackCount: 'secret'
    })
  ].join('\r\n')
  const result = spawnSync(
    process.execPath,
    [fileURLToPath(new URL('./terminal-health-samples.mjs', import.meta.url))],
    {
      input,
      encoding: 'utf8'
    }
  )
  assert.equal(result.status, 0, result.stderr)
  assert.doesNotMatch(result.stdout, /secret/)
  const [native, renderer, ...rest] = result.stdout.trim().split('\n').map(JSON.parse)
  assert.deepEqual(rest, [])
  assert.equal(native.at, 1797696521072)
  assert.equal(native.count, 3)
  assert.equal(native.memoryReadCount, 1)
  assert.equal(native.truncated, true)
  assert.deepEqual(native.processes, [{ pid: 22, privateBytes: 4000 }, { pid: 23 }])
  assert.equal(renderer.acknowledgedBatches, 0)
  assert.equal(renderer.ackRetries, 1)
  assert.equal(renderer.inFlight, 1)
  assert.equal(renderer.queuedBytes, 0)
  assert.deepEqual(renderer.windows, [{ oldestPendingDeliveryId: 0 }])
  assert.equal(renderer.tokioAliveTasks, 7)
  assert.equal(renderer.uniqueWebglAtlasGlyphs, 243)
})
