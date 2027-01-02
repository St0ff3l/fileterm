// Run with ESBUILD_MODULE_PATH and PLAYWRIGHT_MODULE_PATH when tools are not installed locally.
/* global window */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-approval-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {flushSync} from 'react-dom'
import {useActionApprovalQueue} from './apps/tauri/src/renderer/hooks/use-action-approval-queue'
import {ExternalOperationConfirmation} from './apps/tauri/src/renderer/features/connections/external-operation-confirmation'
window.calls = []; window.errors = []; window.locked = false
const api = {
 onActionApprovalRequest: callback => { window.emit = callback; return () => { window.emit = null } },
 resolveActionApproval: (id, approved) => new Promise((resolve, reject) => window.calls.push({id, approved, resolve, reject}))
}
const root = createRoot(document.getElementById('root'))
function Harness() {
 const state = useActionApprovalQueue(api, true, window.locked, message => window.errors.push(message))
 window.state = state
 const request = state.actionApprovalRequests[0]
 return request && !window.locked ? <ExternalOperationConfirmation key={request.requestId} request={request}
   isSubmitting={state.resolvingActionApprovalId === request.requestId}
   riskAcknowledged={state.riskAcknowledgedRequestId === request.requestId}
   onRiskAcknowledged={value => state.setRiskAcknowledgedRequestId(value ? request.requestId : null)}
   onResolve={approved => void state.resolveActionApproval(approved)} /> : null
}
window.render = () => flushSync(() => root.render(<React.StrictMode><Harness /></React.StrictMode>))
window.render()
`
  },
  bundle: true,
  outfile: join(directory, 'bundle.js'),
  jsx: 'automatic',
  loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
  logLevel: 'silent'
})
const browser = await chromium.launch({ headless: true, channel: process.env.PLAYWRIGHT_CHANNEL })
try {
  const page = await browser.newPage()
  await page.clock.install()
  await page.route('http://localhost:31367/', (route) =>
    route.fulfill({ contentType: 'text/html', body: '<html><body><div id="root"></div></body></html>' })
  )
  await page.goto('http://localhost:31367/')
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const emit = (id, source = 'mcp') =>
    page.evaluate(
      ({ id, source }) =>
        window.emit({
          requestId: id,
          source,
          title: id,
          summary: id,
          destructive: true,
          requiresRiskAcknowledgement: true
        }),
      { id, source }
    )
  const ids = () => page.evaluate(() => window.state.actionApprovalRequests.map((request) => request.requestId))
  await emit('first')
  await emit('first')
  await emit('copilot', 'ai-copilot')
  await page.clock.runFor(60_000)
  await emit('second', 'cli')
  assert.deepEqual(await ids(), ['first', 'second'])
  await page.locator('input[type=checkbox]').check()
  await page.evaluate(() => {
    window.locked = true
    window.render()
  })
  await page.evaluate(() => {
    window.locked = false
    window.render()
  })
  assert.equal(await page.evaluate(() => window.state.riskAcknowledgedRequestId), null, 'locking clears consent')
  await page.evaluate(() => window.state.resolveActionApproval(true))
  assert.equal(await page.evaluate(() => window.calls.length), 0, 'approval requires fresh consent')
  await page.evaluate(() => window.state.setRiskAcknowledgedRequestId('first'))
  await page.evaluate(() => {
    void window.state.resolveActionApproval(true)
  })
  assert.equal(await page.evaluate(() => window.calls.length), 1)
  await page.clock.runFor(60_000)
  assert.deepEqual(await ids(), ['second'], 'each request expires from its arrival, even while submitting')
  await emit('first')
  await page.evaluate(() => window.calls[0].resolve())
  await page.clock.runFor(1)
  assert.deepEqual(await ids(), ['second', 'first'], 'late completion cannot remove a later request with the same id')
  await page.clock.runFor(59_999)
  assert.deepEqual(await ids(), ['first'], 'queued requests retain their own deadlines')
  assert.equal(
    await page.evaluate(() => window.state.riskAcknowledgedRequestId),
    null,
    'reused id cannot inherit consent'
  )
  await page.clock.runFor(60_000)
  assert.deepEqual(await ids(), [])
  await emit('retry')
  await page.evaluate(() => {
    void window.state.resolveActionApproval(false)
  })
  await page.evaluate(() => window.calls[1].reject(new Error('temporary failure')))
  await page.clock.runFor(1)
  assert.deepEqual(await ids(), ['retry'], 'failed submission stays available for retry')
  assert.deepEqual(await page.evaluate(() => window.errors), ['temporary failure'])
  await page.evaluate(() => {
    void window.state.resolveActionApproval(false)
  })
  await page.evaluate(() => window.calls[2].resolve())
  await page.clock.runFor(1)
  assert.deepEqual(await ids(), [], 'successful rejection removes the request')
  console.log('external approval lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
