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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-network-scope-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { NetworkConnectionsWorkspace } from './apps/tauri/src/renderer/features/system/network-connections-workspace'
import './apps/tauri/src/renderer/styles/index.css'
const root = createRoot(document.getElementById('root'))
window.requests = []
window.rejections = []
window.fileterm = {getNetworkConnections: () => new Promise((resolve, reject) => { window.requests.push(resolve); window.rejections.push(reject) })}
window.renderNetwork = (accessMode, connected = true, sessionRevision = 'one') => flushSync(() => root.render(
  <NetworkConnectionsWorkspace tabId="tab" connected={connected} isActive sessionRevision={sessionRevision} accessMode={accessMode}
    accessUser={accessMode === 'root' ? 'root' : 'user'} maskConnectionAddresses={false}
    privilegeBusy={false} onToggleAccessMode={() => {}} />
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
  const page = await browser.newPage({ viewport: { width: 1000, height: 760 } })
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  await page.evaluate(() => window.renderNetwork('root'))
  await page.waitForFunction(() => window.requests.length === 1)
  await page.evaluate(() =>
    window.requests[0]({
      source: 'ss',
      sockets: [
        {
          protocol: 'tcp',
          listening: true,
          localPort: 7351,
          pid: 1,
          localAddress: '127.0.0.1',
          process: 'private-root',
          remoteAddress: '',
          remotePort: 0
        }
      ]
    })
  )
  await page.getByText('private-root').waitFor()
  await page.waitForTimeout(400)
  await page.locator('.network-connections-refresh').click()
  await page.waitForFunction(() => window.requests.length === 2)
  await page.evaluate(() => window.renderNetwork('user'))
  assert.equal(await page.getByText('private-root').count(), 0, 'previous privileged data must be hidden immediately')
  await page.waitForFunction(() => window.requests.length === 3)
  await page.evaluate(() =>
    window.requests[2]({
      source: 'ss',
      sockets: [
        {
          protocol: 'tcp',
          listening: true,
          localPort: 7352,
          pid: 2,
          localAddress: '127.0.0.1',
          process: 'current-user',
          remoteAddress: '',
          remotePort: 0
        }
      ]
    })
  )
  await page.getByText('current-user').waitFor()
  await page.waitForFunction(() => window.requests.length === 4, null, { timeout: 6000 })
  await page.evaluate(() => window.requests[1]({ source: 'ss', sockets: [] }))
  await page.waitForTimeout(450)
  await page.locator('.network-connections-refresh').click()
  await page.waitForTimeout(150)
  assert.equal(await page.evaluate(() => window.requests.length), 4, 'old response must not release current poll')
  await page.evaluate(() =>
    window.requests[3]({
      source: 'ss',
      sockets: [
        {
          protocol: 'tcp',
          listening: true,
          localPort: 7352,
          pid: 2,
          localAddress: '127.0.0.1',
          process: 'current-user',
          remoteAddress: '',
          remotePort: 0
        }
      ]
    })
  )
  await page.evaluate(() => window.renderNetwork('user', true, 'two'))
  assert.equal(await page.getByText('current-user').count(), 0, 'reconnect must hide the old generation')
  await page.waitForFunction(() => window.requests.length === 5)
  await page.evaluate(() =>
    window.requests[4]({
      source: 'ss',
      sockets: [
        {
          protocol: 'tcp',
          listening: true,
          localPort: 7353,
          pid: 3,
          localAddress: '127.0.0.1',
          process: 'new-generation',
          remoteAddress: '',
          remotePort: 0
        }
      ]
    })
  )
  await page.getByText('new-generation').waitFor()
  await page.waitForTimeout(400)
  await page.locator('.network-connections-refresh').click()
  await page.waitForFunction(() => window.requests.length === 6)
  await page.evaluate(() => window.rejections[5](new Error('synthetic failure')))
  await page.waitForTimeout(400)
  assert.equal(await page.getByText('new-generation').count(), 1, 'same-scope failures retain the previous sample')
  await page.evaluate(() => window.renderNetwork('user', false, 'two'))
  assert.equal(await page.getByText('new-generation').count(), 0, 'disconnect must hide the previous sample')
  await page.evaluate(() => window.renderNetwork('user', true, 'two'))
  assert.equal(await page.getByText('new-generation').count(), 0, 'reconnection must wait for a fresh sample')
  console.log('network scope lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
