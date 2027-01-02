// Run with ESBUILD_MODULE_PATH and PLAYWRIGHT_MODULE_PATH when tools are not installed locally.
/* global window, document */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-serial-quick-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { SerialQuickSendPanel } from './apps/tauri/src/renderer/features/serial/serial-quick-send-panel'
import { SerialQuickActivityContext } from './apps/tauri/src/renderer/features/serial/serial-quick-activity'
import './apps/tauri/src/renderer/styles/index.css'
const root = createRoot(document.getElementById('root'))
window.writes = []
window.fileterm = { writeTerminal: (...args) => new Promise((resolve, reject) => window.writes.push({args, resolve, reject})) }
window.renderSerial = (revision = 'one', connected = true, active = true) => flushSync(() => root.render(
  <SerialQuickActivityContext.Provider value={active}><SerialQuickSendPanel profileId="synthetic" tabId="serial" revision={revision} connected={connected} /></SerialQuickActivityContext.Provider>
))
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
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  await page.evaluate(() => window.renderSerial())
  const summary = page.locator('.serial-quick-panel summary')
  const loop = page.locator('.serial-quick-panel__loop button')
  await summary.click()
  await page.locator('.serial-quick-panel__compose input').first().fill('hello')
  await page.locator('.serial-quick-panel__loop input').fill('50')
  await loop.click()
  await page.waitForFunction(() => window.writes.length === 1)
  await summary.click()
  await page.evaluate(() => window.writes[0].resolve())
  await page.waitForTimeout(200)
  assert.equal(await page.evaluate(() => window.writes.length), 1, 'closing the panel must stop repeated writes')
  await summary.click()
  await loop.click()
  await page.waitForFunction(() => window.writes.length === 2)
  await loop.click()
  await loop.click()
  await page.waitForTimeout(150)
  assert.equal(await page.evaluate(() => window.writes.length), 2, 'a pending write cannot overlap the restarted loop')
  await page.evaluate(() => window.writes[1].reject(new Error('old write failed')))
  await page.waitForFunction(() => window.writes.length === 3)
  assert.equal(
    await page.locator('.serial-quick-panel__message').count(),
    0,
    'a stale failure must not stop the new loop'
  )
  await page.evaluate(() => window.renderSerial('one', true, false))
  await page.evaluate(() => window.writes[2].resolve())
  await page.waitForTimeout(160)
  assert.equal(await page.evaluate(() => window.writes.length), 3, 'hidden or locked workspaces must stop the loop')
  await page.evaluate(() => window.renderSerial('one', true, true))
  await page.waitForTimeout(150)
  assert.equal(await page.evaluate(() => window.writes.length), 3, 'returning must not restart the loop')
  await loop.click()
  await page.waitForFunction(() => window.writes.length === 4)
  await page.evaluate(() => {
    document.querySelector('.serial-quick-panel__loop button').click()
    window.writes[3].reject(new Error('stopped write failed'))
  })
  await page.waitForTimeout(100)
  assert.equal(
    await page.locator('.serial-quick-panel__message').count(),
    0,
    'stopped writes cannot report a late error'
  )
  console.log('serial quick lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
