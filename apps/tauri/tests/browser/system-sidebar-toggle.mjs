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
import { NetworkConnectionsWorkspace } from './apps/tauri/src/renderer/features/system/network-connections-workspace'
import { ProcessWorkspace } from './apps/tauri/src/renderer/features/system/process-workspace'
import './apps/tauri/src/renderer/styles/index.css'
const topProcesses = [
  {pid:42,user:'alice',cpu:'10.0',memory:'800M',command:'python train.py --epochs 50'},
  {pid:421,user:'root',cpu:'2.0',memory:'2G',command:'/usr/bin/node server.js'}
]
function Fixture({ capability, hasMetrics }) {
  const [collapsed, setCollapsed] = useState(false)
  const [width, setWidth] = useState(214)
  return <div style={{width: collapsed ? 44 : width}}>
    <SystemSidebarShell activeProfile={{type:'ssh',host:'test-host'}}
      activeTabId="tab" connectionStatus="connected" collapsed={collapsed}
      activeSession={{profileId:'profile',connected:true,capabilities:{resourceMonitoring:capability},
        systemMetrics: hasMetrics ? {topProcesses,cpuPercent:5,memoryPercent:10,memoryUsage:'100.0 MB / 1000.0 MB',memoryAppUsage:'100 MB',
          gpuInfoRows:[1,2].map(id=>({model:'Example long graphics processor '+id,temperatureCelsius:39,usagePercent:0})),
          networkInterfaces:['eth0'],activeNetworkInterface:'eth0',networkSamples:[],
          fileSystemRows:[{name:'/dev/root',mountPoint:'/',size:'10G',available:'5G',used:'5G',usePercent:50}]} : undefined}}
      showResourceMeters={capability !== false} visibleMetrics={['gpu','gpuTemperature','cpu','memory','disk','network','processes']}
      isResizing={false} onMonitoringSnapshot={() => {}} onOpenSystemInfo={() => window.openedInfo++}
      onOpenProcesses={pid => window.openProcess(pid)}
      onResizeStart={() => {}} onRestoreWidth={() => setWidth(214)} onToggleCollapsed={setCollapsed}/>
  </div>
}
const root = createRoot(document.getElementById('root'))
window.openNetwork = () => flushSync(() => root.render(
  <NetworkConnectionsWorkspace tabId="tab" connected isActive accessMode="user" accessUser="user"
    maskConnectionAddresses={false} privilegeBusy={false} onToggleAccessMode={() => {}}/>
))
window.openProcess = (initialPid, connected = true, rows = topProcesses) => flushSync(() => root.render(
  <ProcessWorkspace key={initialPid} initialPid={initialPid} session={{connected, systemMetrics:{topProcesses:rows}}}/>
))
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
          await page.mouse.move(500, 400)
          await gpu.first().hover()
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
  await page.evaluate(() => window.renderFixture(true, true))
  const sortLabels = page.locator('.mini-tabs > span > [data-aligned-label]')
  assert.equal(await sortLabels.count(), 3)
  await sortLabels.first().click()
  await page.locator('button.process-row').first().press('Enter')
  const filter = page.getByRole('searchbox')
  assert.equal(await page.locator('.is-selected .network-port-button').textContent(), '421')
  assert.equal(await page.locator('.process-command-detail code').textContent(), '/usr/bin/node server.js')
  const selectedRow = page.locator('.network-socket-row.is-selected')
  const clickPageMargin = () => page.locator('.network-connections-workspace').click({ position: { x: 8, y: 12 } })
  const clickBelowRows = () =>
    page
      .locator('.network-sockets-scroll')
      .first()
      .click({ position: { x: 40, y: 90 } })
  await filter.click()
  await page.locator('.process-command-detail code').click()
  assert.equal(await selectedRow.count(), 1)
  await clickPageMargin()
  assert.equal(await selectedRow.count(), 0)
  assert.equal(await page.locator('.process-command-detail').count(), 0)
  await page.locator('.network-port-button').first().click()
  assert.equal(await selectedRow.count(), 1)
  await clickBelowRows()
  assert.equal(await selectedRow.count(), 0)
  await page.evaluate(() => window.renderFixture(true, true))
  await page.locator('.process-details-trigger').click()
  const pids = () => page.locator('.network-port-button').allTextContents()
  await page.locator('.network-port-button').first().waitFor()
  const rowHeights = () =>
    page
      .locator('.network-sockets-table')
      .evaluateAll((tables) =>
        tables.map((table) => [
          ...new Set(
            [...table.querySelectorAll('thead tr, tr.network-socket-row')].map(
              (row) => row.getBoundingClientRect().height
            )
          )
        ])
      )
  const checkFullRows = async () => {
    for (const scroll of await page.locator('.network-sockets-scroll').all()) {
      assert.equal(await scroll.evaluate((el) => el.clientHeight % 24), 0)
    }
  }
  assert.deepEqual(await rowHeights(), [[24]])
  await checkFullRows()
  const user = page.locator('.network-socket-row').first().locator('td').nth(1)
  const box = await user.boundingBox()
  await page.mouse.move(box.x + 12, box.y + 12)
  await page.mouse.down()
  await page.mouse.move(box.x + box.width + 48, box.y + 12, { steps: 6 })
  await page.mouse.up()
  assert.match(await page.evaluate(() => window.getSelection().toString()), /alice\s+800M/)
  assert.equal(await page.locator('.process-command-detail').count(), 0)
  assert.equal(
    await user.evaluate((cell) => {
      const background = (node) => window.getComputedStyle(node, '::selection').backgroundColor
      return background(cell) !== background(cell.querySelector('.metric-hover-detail-text'))
    }),
    true
  )
  assert.equal((await page.locator('.process-cpu .meter-track').first().boundingBox()).height, 4)
  assert.equal((await page.locator('.process-cpu .meter-fill').last().boundingBox()).width, 3)
  assert.deepEqual(await pids(), ['42', '421'])
  await page.locator('.network-sockets-sort').nth(2).click()
  await page.locator('.network-sockets-sort').nth(2).press('Enter')
  assert.deepEqual(await pids(), ['421', '42'])
  await filter.fill('ALICE')
  assert.deepEqual(await pids(), ['42'])
  await filter.fill('server.js')
  assert.deepEqual(await pids(), ['421'])
  await filter.fill('421')
  assert.deepEqual(await pids(), ['421'])
  await filter.fill('missing')
  assert.deepEqual(await pids(), [])
  await filter.press('Escape')
  assert.deepEqual(await pids(), ['421', '42'])
  await page.evaluate(() => window.openProcess(undefined, false))
  assert.deepEqual(await pids(), [])
  await page.evaluate(() => {
    const listener = {
      protocol: 'tcp',
      localAddress: '0.0.0.0',
      localPort: 443,
      remoteAddress: '*',
      remotePort: 0,
      pid: 42,
      process: 'nginx',
      state: 'LISTEN',
      listening: true,
      txBytes: null,
      rxBytes: null
    }
    const peer = { ...listener, remoteAddress: '192.0.2.1', remotePort: 10001, state: 'ESTAB', listening: false }
    window.fileterm.getNetworkConnections = async () => ({ sockets: [listener, peer], source: 'ss' })
    window.openNetwork()
  })
  await page.locator('.network-sockets-table').last().locator('.network-socket-row').waitFor()
  assert.deepEqual(await rowHeights(), [[24], [24]])
  await checkFullRows()
  await page.locator('.network-sockets-sort').first().click()
  assert.equal(await selectedRow.count(), 1)
  await clickBelowRows()
  assert.equal(await selectedRow.count(), 0)
  assert.equal(await page.locator('.network-connections-selected-endpoint').count(), 0)
  await page.locator('.network-port-button').click()
  assert.equal(await selectedRow.count(), 1)
  await clickPageMargin()
  assert.equal(await selectedRow.count(), 0)
  await page.setViewportSize({ width: 410, height: 600 })
  await page.evaluate(() =>
    window.openProcess(
      1072,
      true,
      Array.from({ length: 98 }, (_, index) => ({
        pid: 1000 + index,
        user: '',
        memory: '1M',
        cpu: '0.0',
        command: 'worker' + index
      }))
    )
  )
  const target = page.locator('.network-socket-row.is-selected')
  await target.waitFor()
  await checkFullRows()
  assert.equal(await target.locator('.process-cpu').textContent(), '0.0%')
  assert.equal(await target.locator('.meter-track').isVisible(), false)
  assert.equal(
    await target.evaluate((row) => {
      const bounds = row.getBoundingClientRect()
      const table = row.closest('table')
      const scroll = table.parentElement
      return (
        bounds.top >= table.tHead.getBoundingClientRect().bottom &&
        bounds.bottom <= scroll.getBoundingClientRect().bottom &&
        scroll.scrollWidth === scroll.clientWidth
      )
    }),
    true
  )
  const scroll = page.locator('.network-sockets-scroll')
  await scroll.evaluate((el) => (el.scrollTop = 137))
  await page.waitForFunction(() => document.querySelector('.network-sockets-scroll').scrollTop === 144)
  await scroll.evaluate((el) => (el.scrollTop = el.scrollHeight))
  await page.getByRole('button', { name: '1097', exact: true }).waitFor()
  assert.equal(await scroll.evaluate((el) => el.scrollHeight - el.scrollTop - el.clientHeight), 0)
  await filter.fill('worker83')
  assert.deepEqual(await pids(), ['1083'])
  await page.setViewportSize({ width: 1000, height: 760 })
  await page.locator('.process-cpu .meter-track').waitFor()
  assert.equal(await page.locator('.process-cpu .meter-fill').count(), 0)
  assert.deepEqual(errors, [])
  console.log(
    'PASS: 180 sidebar collapse/expand cycles, three platform branches, unavailable/pending metrics, process details navigation, sorting, filtering and scrolling'
  )
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
