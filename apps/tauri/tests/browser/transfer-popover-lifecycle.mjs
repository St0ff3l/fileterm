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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-transfer-lifecycle-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {TransferCenter} from './apps/tauri/src/renderer/features/transfers/transfer-center'
import {setLocale} from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
setLocale('zhCN')
window.calls = []
window.release = {}
const hold = (kind, id) => { window.calls.push([kind,id]); return new Promise((resolve,reject)=>{window.release[kind]={resolve:()=>resolve({}),reject:()=>reject(new Error('fixture failure'))}}) }
const tasks = [
 {id:'running',name:'Running',direction:'upload',status:'running',resumable:true,progress:1},
 {id:'done',name:'Done',direction:'download',status:'done',resumable:false,progress:100}
]
createRoot(document.getElementById('root')).render(<TransferCenter showAll activeTabId={null} activeTabStatus={null}
 fullWidth isPending={false} visible sessionTabs={[]} transfers={tasks} onApplySnapshot={()=>{}} onError={()=>{}}
 desktopApi={{pauseTransfer:(id)=>hold('pause',id),clearTransfers:(ids)=>hold('clear',ids)}} />)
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
  const page = await browser.newPage({ viewport: { width: 1280, height: 820 } })
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const popover = page.locator('.transfer-popover')
  await page.locator('.transfer-summary-button').click()
  await popover.waitFor()
  const row = popover.locator('.transfer-row').filter({ hasText: 'Running' })
  await row.locator('.transfer-cancel').click()
  await page.waitForFunction(() => window.calls.length === 1)
  await popover.locator('.transfer-popover-head .app-close-button').click()
  await page.locator('.transfer-summary-button').click()
  assert.equal(
    await row.locator('.transfer-cancel').isDisabled(),
    true,
    'pending action remains disabled after reopening'
  )
  assert.equal(await row.getAttribute('aria-busy'), 'true')
  await page.evaluate(() => window.release.pause.reject())
  await page.waitForFunction(() => !document.querySelector('.transfer-row[aria-busy="true"]'))
  await row.locator('.transfer-cancel').click()
  await page.waitForFunction(() => window.calls.length === 2)
  await page.evaluate(() => window.release.pause.resolve())
  await page.waitForFunction(() => !document.querySelector('.transfer-row[aria-busy="true"]'))
  const clear = popover.locator('.transfer-clear-button')
  await clear.click()
  await page.waitForFunction(() => window.calls.length === 3)
  await popover.locator('.transfer-popover-head .app-close-button').click()
  await page.locator('.transfer-summary-button').click()
  assert.equal(await clear.isDisabled(), true, 'pending clear remains disabled after reopening')
  await page.evaluate(() => window.release.clear.resolve())
  await page.waitForFunction(() => !document.querySelector('.transfer-clear-button[aria-busy="true"]'))
  assert.equal(await clear.isDisabled(), false)
  assert.deepEqual(await page.evaluate(() => window.calls), [
    ['pause', 'running'],
    ['pause', 'running'],
    ['clear', ['done']]
  ])
  console.log('transfer popover lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
