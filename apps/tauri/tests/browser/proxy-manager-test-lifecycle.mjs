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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-proxy-row-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {flushSync} from 'react-dom'
import {useProxyLibrary} from './apps/tauri/src/renderer/hooks/use-proxy-library'
import {ProxyManagerPage} from './apps/tauri/src/renderer/features/proxies/proxy-manager-page'
import {t} from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
window.rows = [{id:'proxy',name:'Saved proxy',type:'socks5',host:'127.0.0.1',port:1080,username:'alice',hasPassword:true,updatedAt:1}]
window.requests = []; window.listReads = []; window.holdLists = false
window.fileterm = {
 listProxyProfiles: () => window.holdLists ? new Promise(resolve => window.listReads.push(resolve)) : Promise.resolve(window.rows.map(row => ({...row}))),
 onProxiesChanged: callback => { window.changed = callback; return () => {} },
 listTunnelProfiles: async () => [], onTunnelsChanged: () => () => {},
 testProxyProfile: input => new Promise(resolve => window.requests.push({input,resolve})),
 saveProxyProfile: async input => ({...input,id:'proxy',updatedAt:6}), deleteProxyProfile: async () => {}
}
window.testLabel = t.testProxy
const root = createRoot(document.getElementById('root'))
function HookHarness() { const library = useProxyLibrary(); React.useEffect(() => {window.hook = library}); return null }
window.renderHook = () => flushSync(() => root.render(<React.StrictMode><HookHarness /></React.StrictMode>))
root.render(<React.StrictMode><ProxyManagerPage /></React.StrictMode>)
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
  page.setDefaultTimeout(5000)
  page.on('pageerror', (error) => console.error(error))
  await page.route('http://localhost:31367/', (route) =>
    route.fulfill({
      contentType: 'text/html',
      body: '<html data-theme="fileterm-light"><body><div id="root"></div></body></html>'
    })
  )
  await page.goto('http://localhost:31367/')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const label = await page.evaluate(() => window.testLabel)
  const button = page.getByRole('button', { name: label, exact: true })
  await button.click()
  await page.waitForFunction(() => window.requests.length === 1)
  assert.equal(
    await page.evaluate(() => window.requests[0].input.id),
    'proxy',
    'saved test must load stored credentials'
  )
  await page.evaluate(() => {
    window.rows = [{ ...window.rows[0], host: '127.0.0.2', updatedAt: 2 }]
    window.changed()
  })
  await page.getByText('127.0.0.2').waitFor()
  await button.waitFor({ state: 'visible' })
  assert.equal(await button.isDisabled(), false, 'changed proxy must allow a new test')
  await button.click()
  await page.waitForFunction(() => window.requests.length === 2)
  await page.evaluate(() => window.requests[0].resolve({ success: true, latencyMs: 9 }))
  await page.waitForTimeout(75)
  assert.equal(await button.isDisabled(), true, 'old result cannot release new test')
  await page.evaluate(() => window.requests[1].resolve({ success: true, latencyMs: 21 }))
  await page.waitForFunction(() => document.querySelector('button[title="21ms"]'))
  await page.evaluate(() => {
    window.rows = [{ ...window.rows[0], usageCount: 2 }]
    window.changed()
  })
  await page.waitForTimeout(75)
  assert.equal(await button.getAttribute('title'), '21ms', 'unchanged proxy keeps the result')
  await page.evaluate(() => {
    window.rows = [{ ...window.rows[0], username: 'bob' }]
    window.changed()
  })
  await page.waitForFunction(
    (label) => document.querySelector('button[aria-label="' + label + '"]')?.title === label,
    label
  )
  await page.evaluate(() => {
    window.rows = []
    window.changed()
  })
  await page.waitForFunction(() => !document.querySelector('button[title="21ms"]'))
  await page.evaluate(() => {
    window.rows = [{ id: 'proxy', name: 'Replacement', type: 'socks5', host: '127.0.0.3', port: 1080, updatedAt: 3 }]
    window.changed()
  })
  await page.getByText('Replacement').waitFor()
  assert.equal(await button.getAttribute('title'), label, 'replacement must not inherit old success')
  await page.evaluate(() => {
    window.holdLists = true
    window.changed()
    window.changed()
  })
  await page.waitForFunction(() => window.listReads.length === 2)
  await page.evaluate(() =>
    window.listReads[1]([{ id: 'proxy', name: 'Newest', type: 'socks5', host: '127.0.0.5', port: 1080, updatedAt: 5 }])
  )
  await page.getByText('Newest').waitFor()
  await page.evaluate(() =>
    window.listReads[0]([{ id: 'proxy', name: 'Stale', type: 'socks5', host: '127.0.0.4', port: 1080, updatedAt: 4 }])
  )
  await page.waitForTimeout(100)
  assert.equal(await page.getByText('Newest').count(), 1, 'older list must not replace a newer refresh')
  await page.evaluate(() => {
    window.holdLists = false
    window.renderHook()
  })
  await page.waitForFunction(() => window.hook?.proxies.length === 1)
  await page.evaluate(() => {
    window.holdLists = true
    void window.hook.refresh()
  })
  await page.waitForFunction(() => window.listReads.length === 3)
  await page.evaluate(() =>
    window.hook.saveProxy({ id: 'proxy', name: 'Saved new', type: 'socks5', host: '127.0.0.6', port: 1080 })
  )
  await page.waitForFunction(() => window.hook.proxies[0]?.name === 'Saved new')
  await page.evaluate(() =>
    window.listReads[2]([
      { id: 'proxy', name: 'Before save', type: 'socks5', host: '127.0.0.3', port: 1080, updatedAt: 3 }
    ])
  )
  await page.waitForTimeout(75)
  assert.equal(await page.evaluate(() => window.hook.proxies[0]?.name), 'Saved new', 'old refresh cannot undo a save')
  await page.evaluate(() => {
    void window.hook.refresh()
  })
  await page.waitForFunction(() => window.listReads.length === 4)
  await page.evaluate(() => window.hook.deleteProxy('proxy'))
  await page.waitForFunction(() => window.hook.proxies.length === 0)
  await page.evaluate(() =>
    window.listReads[3]([
      { id: 'proxy', name: 'Before deletion', type: 'socks5', host: '127.0.0.6', port: 1080, updatedAt: 6 }
    ])
  )
  await page.waitForTimeout(75)
  assert.equal(await page.evaluate(() => window.hook.proxies.length), 0, 'old refresh cannot undo deletion')
  console.log('saved proxy test lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
