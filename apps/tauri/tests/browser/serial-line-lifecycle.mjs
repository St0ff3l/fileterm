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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-serial-lines-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { SerialToolbar } from './apps/tauri/src/renderer/features/serial/serial-toolbar'
import { localizeSerialTerminalText, setLocale } from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
const root = createRoot(document.getElementById('root'))
window.requests = []
setLocale('enUS')
window.translateSerial = localizeSerialTerminalText
window.fileterm = { serialControl: (...args) => new Promise((resolve, reject) => window.requests.push({args, resolve, reject})) }
window.renderSerial = (revision = 'one', connected = true) => flushSync(() => root.render(
  <SerialToolbar tabId="serial" profileId="synthetic" revision={revision} connected={connected} />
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
  assert.equal(
    await page.evaluate(() => window.translateSerial('串口会话已更改，请重试')),
    'The serial session has changed. Please try again.'
  )
  await page.waitForFunction(() => window.requests.length === 1)
  await page.waitForTimeout(1100)
  assert.equal(await page.evaluate(() => window.requests.length), 1, 'slow status queries must not overlap')
  const buttons = page.locator('.serial-toolbar__controls > button')
  assert.equal(await page.evaluate(() => window.requests[0].args[4]), 'one')
  await buttons.nth(6).click()
  assert.equal(await page.getByRole('dialog').count(), 1)
  await page.evaluate(() => window.renderSerial('two'))
  assert.equal(await page.getByRole('dialog').count(), 0, 'an old reset confirmation must disappear')
  await page.waitForFunction(() => window.requests.length === 2)
  await page.evaluate(() => window.requests[0].resolve({ dtr: true, rtsManual: true }))
  assert.equal(await buttons.first().getAttribute('aria-pressed'), 'false', 'old status cannot update the new session')
  await buttons.first().click()
  await page.waitForFunction(() => window.requests.length === 3)
  assert.deepEqual(await page.evaluate(() => window.requests[2].args), ['serial', 'set-dtr', true, undefined, 'two'])
  await page.evaluate(() => window.requests[1].resolve({ dtr: false, rtsManual: true }))
  await page.evaluate(() => window.requests[2].resolve({ dtr: true, rtsManual: true }))
  await page.waitForFunction(
    () => document.querySelector('.serial-toolbar__controls button').getAttribute('aria-pressed') === 'true'
  )
  await buttons.nth(1).click()
  await page.waitForFunction(() => window.requests.length === 4)
  await page.evaluate(() => window.renderSerial('three'))
  await page.waitForFunction(() => window.requests.length === 5)
  await page.waitForFunction(() => !document.querySelector('.serial-toolbar__controls button').disabled)
  await buttons.first().click()
  await page.waitForFunction(() => window.requests.length === 6)
  await page.evaluate(() => window.requests[3].reject(new Error('old failure')))
  assert.equal(await page.locator('.serial-toolbar__error').count(), 0, 'old errors cannot affect a new session')
  assert.equal(await buttons.first().isDisabled(), true, 'old completion cannot unlock a new operation')
  await page.evaluate(() => window.requests[5].resolve({ dtr: true, rtsManual: true }))
  await page.waitForFunction(() => !document.querySelector('.serial-toolbar__controls button').disabled)
  assert.equal(await buttons.first().isDisabled(), false, 'old busy state cannot disable the new session')
  await buttons.nth(5).click()
  assert.equal(await page.getByRole('dialog').count(), 1)
  await page.evaluate(() => window.renderSerial('three', false))
  assert.equal(await page.getByRole('dialog').count(), 0, 'disconnect must retire confirmation')
  await page.evaluate(() => window.renderSerial(null, true))
  assert.equal(await buttons.first().isDisabled(), true, 'missing revision cannot control a serial session')
  console.log('serial line lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
