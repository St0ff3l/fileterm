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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-topology-probe-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useTopologyServiceProbes} from './apps/tauri/src/renderer/features/server-management/server-topology/use-topology-service-probes'
window.pending = []
window.fileterm = {probeTopologyServices: targets => new Promise(resolve => window.pending.push({targets, resolve}))}
const profiles = [{id:'node', type:'ssh'}]
function Fixture() {
  const [service, setService] = React.useState({id:'service', name:'Test', host:'example.test', port:22})
  window.setService = setService
  const board = {nodes:[{id:'node', services:service ? [service] : []}], links:[]}
  window.results = useTopologyServiceProbes(board, profiles, 300)
  return null
}
createRoot(document.getElementById('root')).render(<Fixture/>)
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
    await page.route('https://fixture.test/', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => {
      const request = window.pending[0]
      request.resolve([{ id: request.targets[0].id, status: 'reachable', latencyMs: 3, checkedAt: Date.now() }])
    })
    await page.waitForFunction(() => Object.values(window.results)[0]?.status === 'reachable')
    await page.evaluate(() => window.setService((service) => ({ ...service, port: 23 })))
    await page.waitForFunction(
      () => window.pending.length === 2 && Object.values(window.results)[0]?.status === 'unknown'
    )
    await page.evaluate(() => window.setService((service) => ({ ...service, host: 'new.example' })))
    await page.waitForFunction(() => window.pending.length === 3)
    await page.evaluate(() => {
      const old = window.pending[1]
      old.resolve([{ id: old.targets[0].id, status: 'reachable', latencyMs: 1, checkedAt: Date.now() }])
    })
    await page.waitForTimeout(25)
    assert.equal(await page.evaluate(() => Object.values(window.results)[0]?.status), 'unknown')
    await page.evaluate(() => {
      const current = window.pending[2]
      current.resolve([{ id: current.targets[0].id, status: 'unreachable', latencyMs: null, checkedAt: Date.now() }])
    })
    await page.waitForFunction(() => Object.values(window.results)[0]?.status === 'unreachable')
    await page.evaluate(() => window.setService((service) => ({ ...service, name: 'Renamed' })))
    await page.waitForTimeout(25)
    assert.equal(await page.evaluate(() => window.pending.length), 3)
    assert.equal(await page.evaluate(() => Object.values(window.results)[0]?.status), 'unreachable')
    await page.evaluate(() => window.setService(null))
    await page.waitForFunction(() => Object.keys(window.results).length === 0)
    console.log('topology probe target scope passed')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
