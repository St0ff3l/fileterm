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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-layout-prefs-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react';import {createRoot} from 'react-dom/client'
import {useCompactTabBar} from './apps/tauri/src/renderer/features/layout/use-compact-tab-bar'
import {usePillButtons} from './apps/tauri/src/renderer/features/layout/use-pill-buttons'
window.listeners=new Set();window.server={compactTabBar:false,pillButtons:false};window.reads=[];window.hold=false
const api={getUiPreferences:()=>{const value={...window.server};return window.hold?new Promise(resolve=>window.reads.push(()=>resolve(value))):Promise.resolve(value)},onUiPreferencesChanged:cb=>{window.listeners.add(cb);return()=>window.listeners.delete(cb)}}
window.emit=payload=>{for(const cb of window.listeners)cb(payload)}
function App(){const [compact,setCompact]=useCompactTabBar(api,false);const [pill,setPill]=usePillButtons(api,false);window.values={compact,pill};window.setCompact=setCompact;window.setPill=setPill;return null}
createRoot(document.getElementById('root')).render(<App/>);
`
    },
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'process.env.NODE_ENV': JSON.stringify('production') },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(4000)
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.listeners.size === 2)
    await page.evaluate(() => window.emit({ compactTabBar: true, pillButtons: true }))
    await page.waitForTimeout(80)
    assert.deepEqual(
      await page.evaluate(() => window.values),
      { compact: false, pill: false },
      'old event must not replace saved preferences'
    )
    await page.evaluate(() => {
      window.server = { compactTabBar: true, pillButtons: true }
      window.emit({ compactTabBar: false, pillButtons: false })
    })
    await page.waitForFunction(() => window.values.compact && window.values.pill)
    await page.evaluate(() => {
      window.hold = true
      window.server = { compactTabBar: false, pillButtons: false }
      window.emit(window.server)
    })
    await page.waitForFunction(() => window.reads.length === 2)
    await page.evaluate(() => {
      window.hold = false
      window.server = { compactTabBar: true, pillButtons: true }
      window.emit(window.server)
    })
    await page.waitForTimeout(50)
    await page.evaluate(() => window.reads.splice(0).forEach((resolve) => resolve()))
    await page.waitForTimeout(50)
    assert.deepEqual(
      await page.evaluate(() => window.values),
      { compact: true, pill: true },
      'old reads must not override newer events'
    )
    await page.evaluate(() => {
      window.hold = true
      window.server = { compactTabBar: false, pillButtons: false }
      window.emit(window.server)
    })
    await page.waitForFunction(() => window.reads.length === 2)
    await page.evaluate(() => {
      window.setCompact(true)
      window.setPill(true)
      window.reads.splice(0).forEach((resolve) => resolve())
    })
    await page.waitForTimeout(50)
    assert.deepEqual(
      await page.evaluate(() => window.values),
      { compact: true, pill: true },
      'local updates invalidate older reads'
    )
    console.log('Passed: layout preferences ignore stale events and reads.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
