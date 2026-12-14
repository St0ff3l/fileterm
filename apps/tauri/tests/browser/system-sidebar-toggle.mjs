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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-sidebar-toggle-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React, { useState } from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { SystemSidebarShell } from './apps/tauri/src/renderer/features/system/system-sidebar-shell'
import './apps/tauri/src/renderer/styles/index.css'
function Fixture({ capability, hasMetrics }) {
  const [collapsed, setCollapsed] = useState(false)
  const [width, setWidth] = useState(214)
  return <div style={{width: collapsed ? 44 : width}}>
    <SystemSidebarShell activeProfile={{type:'ssh',host:'test-host'}}
      activeTabId="tab" connectionStatus="connected" collapsed={collapsed}
      activeSession={{profileId:'profile',connected:true,capabilities:{resourceMonitoring:capability},
        systemMetrics: hasMetrics ? {cpuPercent:5,memoryPercent:10,memoryUsage:'100.0 MB / 1000.0 MB',memoryAppUsage:'100 MB',
          gpuInfoRows:[1,2].map(id=>({model:'Example long graphics processor '+id,temperatureCelsius:39,usagePercent:0})),
          networkInterfaces:['eth0'],activeNetworkInterface:'eth0',networkSamples:[],
          fileSystemRows:[{name:'/dev/root',mountPoint:'/',size:'10G',available:'5G',used:'5G',usePercent:50}]} : undefined}}
      showResourceMeters={capability !== false} visibleMetrics={['gpu','gpuTemperature','cpu','memory','disk','network','processes']}
      isResizing={false} onMonitoringSnapshot={() => {}} onOpenSystemInfo={() => window.openedInfo++}
      onResizeStart={() => {}} onRestoreWidth={() => setWidth(214)} onToggleCollapsed={setCollapsed}/>
  </div>
}
const root = createRoot(document.getElementById('root'))
window.renderFixture = (capability, hasMetrics) => flushSync(() => root.render(<Fixture key={String(capability)+hasMetrics} capability={capability} hasMetrics={hasMetrics}/>))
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
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  for (const platform of ['darwin', 'win32', 'linux']) {
    await page.evaluate((platform) => {
      document.documentElement.dataset.platform = platform
      window.fileterm = { platform }
    }, platform)
    for (const capability of [true, false, undefined]) {
      for (const hasMetrics of [true, false]) {
        await page.evaluate(({ capability, hasMetrics }) => window.renderFixture(capability, hasMetrics), {
          capability,
          hasMetrics
        })
        if (capability === true && hasMetrics) {
          await page.evaluate(() => {
            window.openedInfo = 0
          })
          const gpu = page.locator('.gpu-monitor-card .metric-caption')
          const tooltip = page.locator('.metric-hover-detail-tooltip')
          await gpu.first().hover()
          await tooltip.waitFor()
          const metrics = page.locator('.system-metrics-scroll')
          assert.equal(await metrics.evaluate((el) => el.scrollTop), 0)
          // At the top of the panel a wheel gesture produces no scroll event.
          await page.mouse.wheel(0, -120)
          await tooltip.waitFor({ state: 'hidden', timeout: 2000 })
          await page.mouse.move(500, 400)
          await gpu.first().hover()
          await tooltip.waitFor()
          await page.mouse.wheel(0, 120)
          await page.waitForFunction(() => {
            const panel = document.querySelector('.system-metrics-scroll')
            return panel.scrollTop > 0 && panel.scrollTop + panel.clientHeight >= panel.scrollHeight - 1
          })
          await tooltip.waitFor({ state: 'hidden' })
          await gpu.nth(1).hover()
          await tooltip.waitFor()
          await metrics.evaluate((el) => (el.scrollTop = 0))
          await tooltip.waitFor({ state: 'hidden' })
          await gpu.nth(1).hover()
          await tooltip.waitFor()
          await page.evaluate(() => window.dispatchEvent(new window.Event('blur')))
          await tooltip.waitFor({ state: 'hidden' })
          const temperature = page.locator('.gpu-monitor-line .metric-hover-detail-text').first()
          assert.equal(await temperature.textContent(), '39°C')
          if (platform === 'win32') {
            assert.equal(await temperature.evaluate((el) => window.getComputedStyle(el).fontWeight), '400')
            assert.equal(await temperature.evaluate((el) => window.getComputedStyle(el).fontSize), '11px')
          }
          await temperature.click()
          await page.locator('.gpu-monitor-line button').first().press('Enter')
          assert.equal(await page.evaluate(() => window.openedInfo), 2)
          await page.locator('.memory-hover-value').hover()
          await page.locator('.memory-hover-popover').waitFor()
          assert.equal(await page.getByRole('tooltip').count(), 1)
          await page.mouse.wheel(0, 120)
          await page.locator('.memory-hover-popover').waitFor({ state: 'hidden', timeout: 2000 })
          await page.mouse.move(500, 400)
          await page.locator('.memory-hover-value').hover()
          await page.locator('.memory-hover-popover').waitFor()
          await page.mouse.move(500, 400)
          await page.locator('.memory-hover-popover').waitFor({ state: 'hidden' })
          const positions = await page.evaluate(() => {
            const wrapper = document.querySelector('.fs-sidebar').parentElement
            const card = document.querySelector('.sys-card')
            const elements = [document.querySelector('.connection-summary'), document.querySelector('.mini-tabs')]
            return [214, 100, 60, 214].map((width) => {
              wrapper.style.width = `${width}px`
              const top = card.getBoundingClientRect().top
              return elements.map((element) => element.getBoundingClientRect().top - top)
            })
          })
          for (const position of positions.slice(1))
            assert.deepEqual(position, positions[0], 'sidebar rows must not move while width changes')
        }
        const toggle = page.locator('.system-sidebar-toggle')
        await toggle.waitFor()
        for (let cycle = 0; cycle < 10; cycle++) {
          const controlOffsets = () =>
            page.locator('.system-sidebar-controls').evaluate((controls) => {
              const top = controls.closest('.fs-sidebar').getBoundingClientRect().top
              return Array.from(controls.querySelectorAll('button')).map(
                (button) => button.getBoundingClientRect().top - top
              )
            })
          const expandedOffsets = await controlOffsets()
          await toggle.click()
          assert.deepEqual(
            await controlOffsets(),
            expandedOffsets,
            'control buttons must keep their vertical positions'
          )
          assert.equal(await page.locator('.fs-sidebar').evaluate((el) => el.classList.contains('is-collapsed')), true)
          await toggle.click()
          assert.equal(await page.locator('.fs-sidebar').evaluate((el) => el.classList.contains('is-collapsed')), false)
          assert.equal(await page.locator('.connection-summary').count(), 1)
          assert.equal(await page.locator('.system-metrics-scroll-region').count(), capability === false ? 0 : 1)
          assert.equal(await page.locator('.disk-table').count(), capability === false ? 0 : 1)
        }
      }
    }
  }
  assert.deepEqual(errors, [])
  console.log(
    'PASS: 180 sidebar collapse/expand cycles, three platform branches, unavailable/pending metrics, no React errors'
  )
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
