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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-desktop-queue-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {flushSync} from 'react-dom'
import {RemoteDesktopWorkspace} from './apps/tauri/src/renderer/features/workspace/remote-desktop-workspace'
import {SerialQuickActivityContext} from './apps/tauri/src/renderer/features/serial/serial-quick-activity'
import {t} from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
const root = createRoot(document.getElementById('root'))
window.saves = []; window.reconnects = 0
window.__TAURI_INTERNALS__ = {transformCallback: () => 1, invoke: (command, args) => {
 if(command === 'app_set_desktop_display') return new Promise(resolve => window.saves.push({resolve,args}))
 if(command === 'app_read_desktop_frame') return Promise.resolve(new ArrayBuffer(0))
 if(command === 'app_wait_desktop_frame') return new Promise(() => {})
 if(command === 'app_list_rdp_shared_folders' || command === 'app_get_rdp_share_status') return Promise.resolve([])
 return Promise.resolve(null)
}}
window.labels = {display:t.desktopDisplayMode, reconnect:t.desktopReconnect}
window.renderDesktop = (active = true, revision = 'one', present = true, profile = 'profile', connected = false, unlocked = true) => flushSync(() => root.render(present ?
 <React.StrictMode><SerialQuickActivityContext value={active && unlocked}><RemoteDesktopWorkspace tab={{id:'desktop',profileId:profile,sessionType:'rdp',status:connected ? 'connected' : 'closed'}}
 session={{connected,summary:'',rdpResizeOnReconnect:true,aiSessionRevision:revision}} active={active}
 displaySettings={{host:'example.invalid',port:3389,desktopViewMode:'fit',desktopResolution:'keep',desktopFrameRate:60}}
 clipboardEnabled={false} reconnect={async () => {window.reconnects++}} disconnect={async () => {}} /></SerialQuickActivityContext></React.StrictMode> : null))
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
  const page = await browser.newPage({ viewport: { width: 1000, height: 760 } })
  page.setDefaultTimeout(5000)
  page.on('pageerror', (error) => console.error(error))
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const labels = await page.evaluate(() => window.labels)
  await page.evaluate(() => window.renderDesktop())
  await page.getByRole('button', { name: labels.display }).click()
  await page.locator('.remote-desktop-display-card .remote-desktop-menu-item').nth(1).click()
  await page.waitForFunction(() => window.saves.length === 1)
  await page.getByRole('button', { name: labels.reconnect, exact: true }).click()
  await page.evaluate(() => window.renderDesktop(true, 'one', false))
  await page.evaluate(() => window.saves[0].resolve())
  await page.waitForTimeout(150)
  assert.equal(await page.evaluate(() => window.reconnects), 0, 'unmounted workspace must not run a queued reconnect')
  for (const interruption of ['hide', 'lock', 'revision', 'profile']) {
    await page.evaluate(() => window.renderDesktop())
    await page.getByRole('button', { name: labels.display }).click()
    await page.locator('.remote-desktop-display-card .remote-desktop-menu-item').nth(1).click()
    const pending = await page.evaluate(() => window.saves.length - 1)
    await page.getByRole('button', { name: labels.reconnect, exact: true }).click()
    if (interruption === 'hide') {
      await page.evaluate(() => window.renderDesktop(false))
      await page.evaluate(() => window.renderDesktop(true))
    } else if (interruption === 'lock') {
      await page.evaluate(() => window.renderDesktop(true, 'one', true, 'profile', false, false))
      await page.evaluate(() => window.renderDesktop())
    } else if (interruption === 'revision') {
      await page.evaluate(() => window.renderDesktop(true, 'two'))
    } else {
      await page.evaluate(() => window.renderDesktop(true, 'one', true, 'replacement'))
    }
    await page.evaluate((index) => window.saves[index].resolve(), pending)
    await page.waitForTimeout(100)
    assert.equal(await page.evaluate(() => window.reconnects), 0, interruption)
    await page.evaluate(() => window.renderDesktop(true, 'one', false))
  }
  await page.evaluate(() => window.renderDesktop())
  await page.getByRole('button', { name: labels.display }).click()
  await page.locator('.remote-desktop-display-card .remote-desktop-menu-item').nth(1).click()
  await page.waitForTimeout(25)
  const saveCount = await page.evaluate(() => window.saves.length)
  await page.getByRole('button', { name: labels.display }).click()
  await page.locator('.remote-desktop-preset-chip').first().click()
  await page.evaluate(() => window.renderDesktop(false))
  await page.evaluate(() => window.renderDesktop(true))
  await page.evaluate((index) => window.saves[index].resolve(), saveCount - 1)
  await page.waitForTimeout(100)
  assert.equal(await page.evaluate(() => window.saves.length), saveCount, 'hidden queued display change must not save')
  await page.evaluate(() => window.renderDesktop(true, 'one', false))
  await page.evaluate(() => window.renderDesktop())
  await page.getByRole('button', { name: labels.display }).click()
  await page.locator('.remote-desktop-display-card .remote-desktop-menu-item').nth(1).click()
  const pending = await page.evaluate(() => window.saves.length - 1)
  await page.getByRole('button', { name: labels.reconnect, exact: true }).click()
  await page.evaluate((index) => window.saves[index].resolve(), pending)
  await page.waitForFunction(() => window.reconnects === 1)
  await page.evaluate(() => window.renderDesktop(true, 'one', false))
  await page.evaluate(() => window.renderDesktop(true, 'one', true, 'profile', true))
  await page.getByRole('button', { name: labels.display }).click()
  await page.locator('.remote-desktop-preset-chip').first().click()
  const resolution = await page.evaluate(() => window.saves.length - 1)
  await page.evaluate(() => window.renderDesktop(true, 'two', true, 'profile', true))
  await page.evaluate((index) => window.saves[index].resolve(), resolution)
  await page.waitForTimeout(100)
  assert.equal(await page.evaluate(() => window.reconnects), 1, 'old display save must not reconnect the new session')
  console.log('desktop connection queue lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
