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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-serial-picker-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { SerialTransferPanel } from './apps/tauri/src/renderer/features/serial/serial-transfer-panel'
import { SerialQuickActivityContext } from './apps/tauri/src/renderer/features/serial/serial-quick-activity'
import './apps/tauri/src/renderer/styles/index.css'
const root = createRoot(document.getElementById('root'))
window.pickers = []; window.transfers = []; window.transferResponses = []; window.cancels = []
window.fileterm = {
 selectLocalFiles: () => new Promise(resolve => window.pickers.push(resolve)),
 selectLocalDirectory: () => new Promise(resolve => window.pickers.push(resolve)),
 onSerialTransferProgress: (listener) => { window.progress = listener; return () => {} },
 serialTransfer: (...args) => { window.transfers.push(args); return new Promise((resolve, reject) => window.transferResponses.push({resolve,reject})) },
 serialTransferCancel: (...args) => { window.cancels.push(args); return Promise.resolve() }
}
window.renderTransfer = (active = true, revision = 'one', connected = true) => flushSync(() => root.render(
 <SerialQuickActivityContext value={active}><SerialTransferPanel tabId="serial" revision={revision} connected={connected} /></SerialQuickActivityContext>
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
  await page.evaluate(() => window.renderTransfer())
  const summary = page.locator('.serial-transfer-panel summary')
  const send = page.locator('.serial-transfer-panel__row button').first()
  await summary.click()
  await send.click()
  await page.waitForFunction(() => window.pickers.length === 1)
  await page.evaluate(() => window.renderTransfer(false))
  await page.evaluate(() => window.pickers[0](['/tmp/synthetic.txt']))
  await page.waitForTimeout(100)
  assert.equal(
    await page.evaluate(() => window.transfers.length),
    0,
    'a hidden or locked workspace cannot start a transfer'
  )
  await page.evaluate(() => window.renderTransfer(true))
  await send.click()
  await page.waitForFunction(() => window.pickers.length === 2)
  await page.locator('.serial-transfer-panel__modes button').first().click()
  await page.evaluate(() => window.pickers[1](['/tmp/synthetic.txt']))
  await page.waitForTimeout(100)
  assert.equal(
    await page.evaluate(() => window.transfers.length),
    0,
    'changing protocol invalidates an outstanding selection'
  )

  await send.click()
  await page.waitForFunction(() => window.pickers.length === 3)
  await summary.click()
  await page.evaluate(() => window.pickers[2](['/tmp/synthetic.txt']))
  await page.waitForTimeout(100)
  assert.equal(await page.evaluate(() => window.transfers.length), 0, 'closing the panel invalidates the selection')
  await summary.click()

  await send.click()
  await page.waitForFunction(() => window.pickers.length === 4)
  await page.evaluate(() => window.renderTransfer(true, 'two'))
  await page.evaluate(() => window.pickers[3](['/tmp/synthetic.txt']))
  await page.waitForTimeout(100)
  assert.equal(
    await page.evaluate(() => window.transfers.length),
    0,
    'a new serial session cannot receive an old selection'
  )

  await send.click()
  await page.waitForFunction(() => window.pickers.length === 5)
  await page.evaluate(() => window.renderTransfer(true, 'two', false))
  await page.evaluate(() => window.pickers[4](['/tmp/synthetic.txt']))
  await page.waitForTimeout(100)
  assert.equal(await page.evaluate(() => window.transfers.length), 0, 'disconnect invalidates the selection')
  await page.evaluate(() => window.renderTransfer(true, 'two', true))

  await send.click()
  await page.waitForFunction(() => window.pickers.length === 6)
  await send.click()
  assert.equal(await page.evaluate(() => window.pickers.length), 6, 'only one picker can be active')
  await page.evaluate(() => window.pickers[5](['/tmp/synthetic.txt']))
  await page.waitForFunction(() => window.transfers.length === 1)
  assert.equal(
    await page.evaluate(() => window.transfers[0][7]),
    'two',
    'the selected session revision reaches the bridge'
  )

  await page.evaluate(() => window.renderTransfer(true, 'three'))
  await page.evaluate(() =>
    window.progress({
      tabId: 'serial',
      sessionRevision: 'two',
      status: 'running',
      bytesTransferred: 99,
      mode: 'raw',
      direction: 'send',
      localPath: '/tmp/synthetic'
    })
  )
  await page.waitForTimeout(50)
  assert.equal(
    await page.locator('.serial-transfer-panel__progress').count(),
    0,
    'stale progress must not reach the new session'
  )
  await page.evaluate(() =>
    window.progress({
      tabId: 'serial',
      sessionRevision: 'three',
      status: 'running',
      bytesTransferred: 5,
      mode: 'raw',
      direction: 'send',
      localPath: '/tmp/synthetic'
    })
  )
  await page.locator('.serial-transfer-panel__progress').waitFor()
  await page.evaluate(() => window.transferResponses[0].resolve({ bytesTransferred: 99 }))
  await page.waitForTimeout(50)
  assert.equal(
    await page.locator('.serial-transfer-panel__message[role=status]').count(),
    0,
    'old completion must not update the new session'
  )
  const chooseDirectory = page.locator('.serial-transfer-panel__row button').nth(1)
  await chooseDirectory.click()
  await page.waitForFunction(() => window.pickers.length === 7)
  await page.evaluate(() => window.renderTransfer(false, 'three'))
  await page.evaluate(() => window.pickers[6]('/tmp/synthetic-directory'))
  await page.waitForTimeout(100)
  assert.equal(
    await page.locator('.serial-transfer-panel__path').count(),
    0,
    'a hidden selection cannot change the receive destination'
  )
  await page.evaluate(() => window.renderTransfer(true, 'three'))
  await send.click()
  await page.waitForFunction(() => window.pickers.length === 8)
  await page.evaluate(() => window.pickers[7](['/tmp/synthetic.txt']))
  await page.waitForFunction(() => window.transfers.length === 2)
  await page.locator('.serial-transfer-panel__cancel-slot button').click()
  assert.equal(await page.evaluate(() => window.cancels[0][1]), 'three', 'cancel uses the current session revision')
  await page.evaluate(() => window.transferResponses[1].resolve({ bytesTransferred: 0 }))
  await page.waitForTimeout(50)
  await send.click()
  await page.waitForFunction(() => window.pickers.length === 9)
  await page.evaluate(() => window.renderTransfer(false, 'three'))
  await page.evaluate(() => window.renderTransfer(true, 'three'))
  await page.evaluate(() => window.pickers[8](['/tmp/synthetic.txt']))
  await page.waitForTimeout(100)
  assert.equal(
    await page.evaluate(() => window.transfers.length),
    2,
    'returning to a workspace cannot revive an old picker'
  )
  console.log('serial transfer picker lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
