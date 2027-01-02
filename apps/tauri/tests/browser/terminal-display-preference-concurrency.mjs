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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-terminal-display-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react';import {createRoot} from 'react-dom/client'
import {SettingsModalProvider} from './apps/tauri/src/renderer/features/settings/settings-modal/context'
import {TerminalDisplaySettingsSection} from './apps/tauri/src/renderer/features/settings/settings-modal/panels/terminal-display-settings-section'
import {TerminalInteractionSettingsSection} from './apps/tauri/src/renderer/features/settings/settings-modal/panels/terminal-interaction-settings-section'
window.listeners=new Set();window.writes=[];window.reads=[];window.hold=false
window.server={terminalFontWeight:400,terminalLineHeight:1.2,terminalInteraction:{scrollbackLines:6000,unlimitedScrollback:false,copyOnSelect:false,rightClickPaste:false}}
const api={platform:'darwin',getUiPreferences:()=>{const p=structuredClone(window.server);return window.hold?new Promise(resolve=>window.reads.push(()=>resolve(p))):Promise.resolve(p)},setUiPreferences:input=>new Promise((resolve,reject)=>window.writes.push({input,resolve,reject})),onUiPreferencesChanged:cb=>{window.listeners.add(cb);return()=>window.listeners.delete(cb)}}
window.fileterm=api;window.emit=p=>window.listeners.forEach(cb=>cb(p))
const t=new Proxy({}, {get:(_,key)=>String(key)})
createRoot(document.getElementById('root')).render(<SettingsModalProvider value={{t,desktopApi:api,terminalRenderer:'dom',terminalZoomLocked:false}}><TerminalDisplaySettingsSection/><TerminalInteractionSettingsSection/></SettingsModalProvider>)
`
    },
    bundle: true,
    loader: { '.css': 'empty', '.svg': 'text' },
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'process.env.NODE_ENV': JSON.stringify('production') },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(5000)
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.listeners.size === 2)
    const weight = page.getByRole('combobox', { name: 'terminalFontWeight' })
    await page.evaluate(() => {
      window.server.terminalFontWeight = 500
      window.emit({ terminalFontWeight: 600, terminalLineHeight: 1.2 })
    })
    await page.waitForFunction(
      () => document.documentElement.style.getPropertyValue('--terminal-font-weight') === '500'
    )
    assert.equal(await weight.inputValue(), '500')

    await weight.selectOption('600')
    await page.waitForFunction(() => window.writes.length === 1)
    await page.evaluate(() => {
      window.server.terminalFontWeight = 400
      window.emit({ terminalFontWeight: 600, terminalLineHeight: 1.2 })
      window.writes.shift().resolve({ terminalFontWeight: 600, terminalLineHeight: 1.2 })
    })
    await page.waitForFunction(
      () => document.documentElement.style.getPropertyValue('--terminal-font-weight') === '400'
    )
    assert.equal(await weight.inputValue(), '400')

    await page.evaluate(() => {
      window.hold = true
      window.server.terminalFontWeight = 500
      window.emit(window.server)
    })
    await page.waitForFunction(() => window.reads.length === 2)
    await page.evaluate(() => {
      window.hold = false
      window.server.terminalFontWeight = 600
      window.emit(window.server)
    })
    await page.waitForFunction(
      () => document.documentElement.style.getPropertyValue('--terminal-font-weight') === '600'
    )
    await page.evaluate(() => window.reads.splice(0).forEach((resolve) => resolve()))
    await page.waitForTimeout(50)
    assert.equal(await weight.inputValue(), '600')

    const copy = page.getByRole('checkbox', { name: 'terminalCopyOnSelect' })
    await copy.click()
    await page.waitForFunction(() => window.writes.length === 1)
    assert.deepEqual(await page.evaluate(() => window.writes[0].input), { terminalInteraction: { copyOnSelect: true } })
    await page.evaluate(() => {
      window.server.terminalInteraction.copyOnSelect = false
      window.server.terminalInteraction.rightClickPaste = true
      window.emit(window.server)
      window.writes.shift().resolve({ terminalInteraction: { copyOnSelect: true } })
    })
    await page.waitForFunction(() => !document.querySelector('[aria-label="terminalCopyOnSelect"]').checked)
    assert.equal(await page.getByRole('checkbox', { name: 'terminalRightClickPaste' }).isChecked(), true)
    const scrollback = page.getByRole('spinbutton', { name: 'terminalScrollbackLines' })
    await scrollback.fill('7777')
    await scrollback.blur()
    await page.waitForFunction(() => window.writes.length === 1)
    await page.evaluate(() => window.writes.shift().reject(new Error('failed')))
    await page.waitForFunction(
      () => document.querySelector('[aria-label="terminalScrollbackLines"]').disabled === false
    )
    assert.equal(await scrollback.inputValue(), '7777', 'a failed save retains the input draft')
  } finally {
    await browser.close()
  }
  process.stdout.write('terminal display preference concurrency passed\n')
} finally {
  rmSync(directory, { recursive: true, force: true })
}
