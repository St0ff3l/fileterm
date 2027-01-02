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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-mask-preferences-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react';import {createRoot} from 'react-dom/client'
import {useMaskConnectionAddresses} from './apps/tauri/src/renderer/features/layout/use-mask-connection-addresses'
window.reads=[];window.current=true;window.listener=null
const api={getUiPreferences:()=>new Promise(resolve=>window.reads.push(resolve)),onUiPreferencesChanged:cb=>{window.listener=cb;return ()=>{window.listener=null}}}
function App(){const [masked,setMasked]=useMaskConnectionAddresses(api);window.masked=masked;window.setMasked=setMasked;return <output>{String(masked)}</output>}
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
    page.setDefaultTimeout(3000)
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.reads.length === 1 && window.listener)
    await page.evaluate(() => window.listener({ maskConnectionAddresses: true }))
    await page.waitForFunction(() => window.reads.length === 2)
    await page.evaluate(() => window.reads[1]({ maskConnectionAddresses: true }))
    await page.waitForFunction(() => window.masked === true)
    await page.evaluate(() => window.reads[0]({ maskConnectionAddresses: false }))
    await page.waitForTimeout(50)
    assert.equal(await page.evaluate(() => window.masked), true, 'late startup read cannot unmask addresses')
    await page.evaluate(() => window.listener({ maskConnectionAddresses: false }))
    await page.waitForFunction(() => window.reads.length === 3)
    assert.equal(await page.evaluate(() => window.masked), true, 'old event cannot expose addresses')
    await page.evaluate(() => window.reads[2]({ maskConnectionAddresses: true }))
    await page.waitForTimeout(30)
    assert.equal(await page.evaluate(() => window.masked), true)
    await page.evaluate(() => window.listener({ maskConnectionAddresses: false }))
    await page.waitForFunction(() => window.reads.length === 4)
    await page.evaluate(() => window.listener({ maskConnectionAddresses: true }))
    await page.waitForFunction(() => window.reads.length === 5)
    await page.evaluate(() => window.reads[4]({ maskConnectionAddresses: true }))
    await page.evaluate(() => window.reads[3]({ maskConnectionAddresses: false }))
    await page.waitForTimeout(30)
    assert.equal(await page.evaluate(() => window.masked), true, 'older read cannot override a newer preference')
    await page.evaluate(() => window.listener({ maskConnectionAddresses: false }))
    await page.waitForFunction(() => window.reads.length === 6)
    await page.evaluate(() => window.reads[5]({ maskConnectionAddresses: false }))
    await page.waitForFunction(() => window.masked === false)
    await page.evaluate(() => window.listener({ maskConnectionAddresses: true }))
    await page.waitForFunction(() => window.reads.length === 7 && window.masked === true)
    await page.evaluate(() => window.setMasked(false))
    await page.waitForFunction(() => window.masked === false)
    await page.evaluate(() => window.reads[6]({ maskConnectionAddresses: true }))
    await page.waitForTimeout(30)
    assert.equal(await page.evaluate(() => window.masked), false, 'local updates invalidate earlier reads')
    console.log('Passed: address masking ignores stale reads and event payloads.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
