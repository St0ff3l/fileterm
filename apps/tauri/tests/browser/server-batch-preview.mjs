// Run with ESBUILD_MODULE_PATH and PLAYWRIGHT_MODULE_PATH when tools are not installed locally.
/* global window, document, getComputedStyle */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join, resolve } from 'node:path'
import { fileURLToPath } from 'node:url'
const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-batch-preview-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {flushSync} from 'react-dom'
import {ServerCommandBatchDialog} from './apps/tauri/src/renderer/features/server-management/server-command-batch-dialog'
import {setLocale} from './apps/tauri/src/renderer/i18n'
setLocale('zhCN')
import './apps/tauri/src/renderer/styles/index.css'
window.requests = []
window.fileterm = {runCommandBatch: async (...args) => {window.requests.push(args); return {id:'run',results:[]}}}
const root = createRoot(document.getElementById('root'))
window.render = command => flushSync(() => root.render(<ServerCommandBatchDialog key={command}
 mode={{type:'run',targets:[{profileId:'p',tabId:'t',sessionRevision:'rev',name:'Host',address:'masked'}]}}
 folders={[]} templates={[{id:'template',name:'Example',command}]} onClose={()=>{}} />))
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
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const command = 'echo [p#3]|[p#1]|[p#0]|[p#3]'
  await page.evaluate((command) => window.render(command), command)
  const preview = page.locator('.command-code-area textarea[readonly]')
  assert.equal(await preview.inputValue(), 'echo |||', 'empty inputs must show the actual command')
  const inputs = page.locator('.server-command-batch-field input')
  await inputs.nth(0).fill('$1 [p#3]')
  await inputs.nth(1).fill('three')
  assert.equal(await preview.inputValue(), 'echo three|$1 [p#3]||three')
  await page.locator('.server-command-batch-dialog .ft-dialog__footer button').last().click()
  await page.waitForFunction(() => window.requests.length === 1)
  assert.deepEqual(await page.evaluate(() => window.requests[0].slice(0, 3)), [
    'template',
    command,
    { 1: '$1 [p#3]', 3: 'three' }
  ])
  await page.evaluate(() => window.render('[p#3]'))
  assert.equal(await preview.inputValue(), '')
  assert.equal(await page.locator('.server-command-batch-dialog .ft-dialog__footer button').last().isDisabled(), true)
  if (process.env.BATCH_PREVIEW_DIR) {
    await page.setViewportSize({ width: 1280, height: 820 })
    await page.evaluate((command) => window.render(command), command)
    await inputs.nth(0).fill('$1 [p#3]')
    await inputs.nth(1).fill('three')
    await page.waitForTimeout(600)
    const metrics = []
    for (const variant of ['dark', 'light', 'dark-classic', 'light-classic']) {
      await page.evaluate((variant) => {
        document.documentElement.dataset.theme = variant.startsWith('dark') ? 'fileterm-dark' : 'fileterm-light'
        document.documentElement.dataset.buttonShape = variant.endsWith('classic') ? 'classic' : 'pill'
      }, variant)
      await page.waitForTimeout(400)
      const geometry = await page.locator('.server-command-batch-dialog').evaluate((element) => {
        const rect = element.getBoundingClientRect()
        const style = getComputedStyle(element)
        return {
          x: rect.x,
          y: rect.y,
          width: rect.width,
          height: rect.height,
          background: style.backgroundColor,
          borderRadius: style.borderRadius,
          headerBackground: null,
          titleFont: null,
          titleColor: null
        }
      })
      metrics.push({
        id: 'batch-preview-resolved',
        title: '批量命令 · 已替换参数的实际预览',
        variant: variant.startsWith('dark') ? 'dark' : 'light',
        shape: variant.endsWith('classic') ? 'classic' : 'pill',
        target: '.server-command-batch-dialog',
        ...geometry,
        viewport: { width: 1280, height: 820 }
      })
      await page.screenshot({ path: resolve(process.env.BATCH_PREVIEW_DIR, variant, 'batch-preview-resolved.png') })
    }
    if (process.env.BATCH_PREVIEW_METRICS)
      writeFileSync(process.env.BATCH_PREVIEW_METRICS, JSON.stringify(metrics, null, 2))
  }
  console.log('server batch preview passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
