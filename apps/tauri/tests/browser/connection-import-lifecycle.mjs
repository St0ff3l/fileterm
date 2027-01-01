/* global window, document */
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import react from '@vitejs/plugin-react'
import { build, preview } from 'vite'

const require = createRequire(import.meta.url)
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(fileURLToPath(new URL('../../../../.import-lifecycle-', import.meta.url)))
let server
let browser
try {
  writeFileSync(
    join(directory, 'index.html'),
    '<div id="root"></div><script type="module" src="/fixture.tsx"></script>'
  )
  writeFileSync(
    join(directory, 'fixture.tsx'),
    `
import React, { StrictMode, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { useConnectionImportPlan } from '../apps/tauri/src/renderer/hooks/use-connection-import-plan'
window.pending = []
window.discarded = []
window.errors = []
const api = {
  previewConnectionImport: () => new Promise((resolve, reject) => window.pending.push({resolve, reject})),
  discardConnectionJsonImport: async (id) => { window.discarded.push(id) }
}
function Fixture() {
  const [locked, setLocked] = useState(false)
  const {connectionImportPlan, setConnectionImportPlan, finishConnectionImportPlan, openConnectionImportPreview} = useConnectionImportPlan(api, locked, (scope) => window.errors.push(scope))
  window.openImport = openConnectionImportPreview
  window.closeImport = () => flushSync(() => setConnectionImportPlan())
  window.finishImport = (id) => flushSync(() => finishConnectionImportPlan(id))
  window.lockImport = (value) => flushSync(() => setLocked(value))
  return <div id="plan">{connectionImportPlan?.id ?? 'none'}</div>
}
const root = createRoot(document.getElementById('root'))
flushSync(() => root.render(<StrictMode><Fixture /></StrictMode>))
window.unmountFixture = () => flushSync(() => root.unmount())
`
  )
  const config = { root: directory, configFile: false, logLevel: 'error' }
  await build({ ...config, plugins: [react()] })
  server = await preview({ ...config, preview: { host: '127.0.0.1', port: 0 } })
  browser = await chromium.launch({ headless: true })
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto(server.resolvedUrls.local[0])
  await page.waitForFunction(() => typeof window.openImport === 'function')
  const open = async (id) => {
    await page.evaluate(() => window.openImport())
    await page.evaluate((value) => window.pending.shift().resolve({ id: value, items: [] }), id)
    await page.waitForFunction((value) => document.querySelector('#plan')?.textContent === value, id)
  }
  await open('cancelled')
  await page.evaluate(() => window.closeImport())
  await page.waitForFunction(() => window.discarded.includes('cancelled'))
  await open('locked')
  await page.evaluate(() => window.lockImport(true))
  await page.waitForFunction(
    () => window.discarded.includes('locked') && document.querySelector('#plan')?.textContent === 'none'
  )
  await page.evaluate(() => window.lockImport(false))
  await page.evaluate(() => {
    window.openImport()
    window.openImport()
  })
  await page.evaluate(() => window.pending.shift().resolve({ id: 'older', items: [] }))
  await page.waitForFunction(() => window.discarded.includes('older'))
  await page.evaluate(() => window.pending.shift().resolve({ id: 'current', items: [] }))
  await page.waitForFunction(() => document.querySelector('#plan')?.textContent === 'current')
  await page.evaluate(() => window.openImport())
  await page.evaluate(() => {
    window.lockImport(true)
    window.lockImport(false)
  })
  await page.evaluate(() => window.pending.shift().resolve({ id: 'late', items: [] }))
  await page.waitForFunction(() => window.discarded.includes('late') && window.discarded.includes('current'))
  await open('first')
  await open('replacement')
  await page.waitForFunction(() => window.discarded.includes('first'))
  await page.evaluate(() => window.finishImport('first'))
  assert.equal(await page.locator('#plan').textContent(), 'replacement')
  await page.evaluate(() => window.closeImport())
  await page.waitForFunction(() => window.discarded.includes('replacement'))
  await page.evaluate(() => {
    window.openImport()
    window.closeImport()
  })
  await page.evaluate(() => window.pending.shift().resolve({ id: 'closed-early', items: [] }))
  await page.waitForFunction(() => window.discarded.includes('closed-early'))
  assert.equal(await page.locator('#plan').textContent(), 'none')
  await open('unmounted')
  await page.evaluate(() => window.openImport())
  await page.evaluate(() => window.unmountFixture())
  await page.evaluate(() => window.pending.shift().resolve({ id: 'after-unmount', items: [] }))
  await page.waitForFunction(() => window.discarded.includes('after-unmount'))
  await page.waitForFunction(() => window.discarded.includes('unmounted'))
  assert.deepEqual(errors, [])
  assert.deepEqual(await page.evaluate(() => window.discarded), [
    'cancelled',
    'locked',
    'older',
    'current',
    'late',
    'first',
    'replacement',
    'closed-early',
    'unmounted',
    'after-unmount'
  ])
  console.log('Import plans are discarded on cancel, lock, replacement and unmount; late pickers cannot reopen them.')
} finally {
  await browser?.close()
  await server?.close()
  rmSync(directory, { recursive: true, force: true })
}
