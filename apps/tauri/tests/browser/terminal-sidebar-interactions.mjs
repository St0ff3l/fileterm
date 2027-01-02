// Real TerminalView/xterm and sidebar interactions; only the desktop IPC is stubbed.
/* global window, document */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium, webkit } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-terminal-sidebar-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import { useState } from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { Terminal } from '@xterm/xterm'
import { SettingsModalProvider } from './apps/tauri/src/renderer/features/settings/settings-modal/context'
import { TerminalInteractionSettingsSection } from './apps/tauri/src/renderer/features/settings/settings-modal/panels/terminal-interaction-settings-section'
import { ShortcutSettingsPanel } from './apps/tauri/src/renderer/features/settings/settings-modal/panels/shortcut-settings-panel'
import { FeedbackBubbleViewport } from './apps/tauri/src/renderer/components/common/feedback-bubble/feedback-bubble'
import { TerminalView } from './apps/tauri/src/renderer/components/terminal-view'
import {getTerminalZoomLockedPreference} from './apps/tauri/src/renderer/app/terminal-zoom-lock-preference'
window.zoomLocked=getTerminalZoomLockedPreference
import { SystemSidebarShell } from './apps/tauri/src/renderer/features/system/system-sidebar-shell'
import { t } from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
window.labels = { paste: t.paste }
const open = Terminal.prototype.open
Terminal.prototype.open = function (...args) {
  window.terminal = this
  return open.apply(this, args)
}
window.mountSettings = () => {
  const root = document.body.appendChild(document.createElement('div'))
  root.id = 'preferences'
  createRoot(root).render(<SettingsModalProvider value={{t, desktopApi: window.fileterm}}>
    <TerminalInteractionSettingsSection />
  </SettingsModalProvider>)
}
function Fixture() {
  const [connected, setConnected] = useState(false)
  const [active, setActive] = useState(true)
  const [session, setSession] = useState('original')
  window.switchPane = (active) => flushSync(() => setActive(active))
  window.replaceSession = () => flushSync(() => setSession((id) => id + '-next'))
  const [collapsed, setCollapsed] = useState(false)
  const [width, setWidth] = useState(214)
  const [revision, setRevision] = useState(0)
  const [capability, setCapability] = useState(true)
  window.updateFixture = (next) => flushSync(() => {
    setCapability(next)
    setRevision((value) => value + 1)
  })
  window.connectFixture = () => flushSync(() => setConnected(true))
  return <div style={{display:'flex',height:700,width:1000}}>
    <div style={{width:collapsed ? 44 : width, flexShrink:0}}>
      <SystemSidebarShell activeProfile={{type:'ssh',host:'fixture-host'}}
        activeTabId="tab" connectionStatus={connected ? 'connected' : 'connecting'} collapsed={collapsed}
        activeSession={{profileId:'profile',connected,
          capabilities:{resourceMonitoring:capability},
          monitoring:{phase:capability ? 'healthy' : 'unsupported',reason:capability ? undefined : 'target-identity-invalid',generation:1,revision},
          systemMetrics:capability ? {cpuPercent:5,memoryPercent:10,
            networkInterfaces:['eth0'],activeNetworkInterface:'eth0',networkSamples:[],
            fileSystemRows:[]} : undefined}}
        showResourceMeters={capability} visibleMetrics={['cpu','memory','disk','network']}
        isResizing={false} onMonitoringSnapshot={() => {}} onOpenSystemInfo={() => {}}
        onResizeStart={() => {}} onRestoreWidth={() => setWidth(214)} onToggleCollapsed={setCollapsed}/>
    </div>
    <div style={{flex:1,minWidth:0}}>
      <TerminalView profileId="profile" tabId="tab" sessionType="ssh" deviceMode="network-device" connected={connected}
        isActive={active} sessionRevision={session} connecting={!connected} bootText={connected ? 'fixture shell\\r\\n$ ' : ''}
        onActivate={() => {}} onStatus={() => {}}/>
    </div>
  </div>
}
const app = createRoot(document.getElementById('root'))
app.render(<Fixture/>)
window.mountShortcuts = () => app.render(<SettingsModalProvider value={{t}}>
  <ShortcutSettingsPanel />
  <FeedbackBubbleViewport />
</SettingsModalProvider>)
`
  },
  bundle: true,
  outfile: join(directory, 'bundle.js'),
  jsx: 'automatic',
  define: { 'process.env.NODE_ENV': JSON.stringify('production'), 'import.meta.env.DEV': 'false' },
  loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
  plugins: [
    {
      name: 'stub-fig-specs',
      setup(plugin) {
        plugin.onResolve({ filter: /^\.\/fig-spec-loader$/ }, () => ({ path: 'fig-spec-loader', namespace: 'fixture' }))
        plugin.onLoad({ filter: /.*/, namespace: 'fixture' }, () => ({
          contents: 'export const FIG_COMMANDS = []; export const loadCommandSpec = async () => null'
        }))
      }
    }
  ],
  logLevel: 'silent'
})
const engine = process.env.PLAYWRIGHT_ENGINE === 'webkit' ? webkit : chromium
let browser
try {
  browser = await engine.launch({ headless: true, channel: process.env.PLAYWRIGHT_CHANNEL })
  const page = await browser.newPage({ viewport: { width: 1100, height: 800 } })
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  page.on('pageerror', (error) => console.error(error.message))
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(message.text())
  })
  // Give shortcut preferences a real storage origin without using the network.
  await page.route('http://localhost/', (route) =>
    route.fulfill({
      contentType: 'text/html',
      body: '<html data-platform="darwin" data-theme="fileterm-light"><body><div id="root"></div></body></html>'
    })
  )
  await page.goto('http://localhost/')
  await page.evaluate(() => {
    window.prefListeners = new Set()
    window.persistedZoomLock = false
    window.pendingZoomReads = []
    window.holdZoomReads = false
    window.completedZoomReads = 0
    window.emitZoomPreference = (value) => {
      for (const callback of window.prefListeners) callback({ terminalZoomLocked: value })
    }
    window.writes = []
    window.clipboardReads = 0
    window.clipboardText = 'printf paste-fixture'
    window.fileterm = {
      platform: 'darwin',
      getSnapshot: async () => ({ profiles: [], sessions: {} }),
      onWorkspaceSnapshot: async () => () => {},
      getTerminalCommandHistory: async () => [],
      getUiPreferences: async () => {
        const value = window.persistedZoomLock
        if (window.holdZoomReads) await new Promise((resolve) => window.pendingZoomReads.push(resolve))
        window.completedZoomReads++
        return { terminalZoomLocked: value }
      },
      getUiStateItem: async () => null,
      setUiStateItem: async () => {},
      setUiPreferences: async (patch) => patch,
      writeClipboardText: async (value) => {
        window.copied = value
      },
      onUiPreferencesChanged: (callback) => {
        window.prefListeners.add(callback)
        return () => window.prefListeners.delete(callback)
      },
      onTerminalData: () => () => {},
      onTerminalState: () => () => {},
      onTerminalZoomRequest: () => () => {},
      onTerminalGestureZoomRequest: () => () => {},
      resizeTerminal: async () => {},
      writeDiagnosticLog: async () => {},
      writeTerminal: async (_tabId, data) => window.writes.push(data),
      readClipboardText: async () => {
        window.clipboardReads++
        await new Promise((resolve) => window.setTimeout(resolve, 10))
        return window.clipboardText
      }
    }
  })
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const host = page.locator('.terminal-inner')
  await page.locator('.xterm-helper-textarea').waitFor({ state: 'attached' })
  await page.evaluate(() => {
    window.persistedZoomLock = true
    window.emitZoomPreference(false)
  })
  await page.waitForTimeout(100)
  assert.equal(await page.evaluate(() => window.zoomLocked()), true, 'stale events must not unlock terminal zoom')
  await page.evaluate(() => {
    window.persistedZoomLock = false
    window.emitZoomPreference(true)
  })
  await page.waitForFunction(() => window.zoomLocked() === false)
  await page.evaluate(() => {
    window.holdZoomReads = true
    window.persistedZoomLock = true
    window.emitZoomPreference(true)
  })
  await page.waitForFunction(() => window.pendingZoomReads.length === 1)
  const completedZoomReads = await page.evaluate(() => {
    const before = window.completedZoomReads
    window.holdZoomReads = false
    window.persistedZoomLock = false
    window.emitZoomPreference(false)
    return before
  })
  await page.waitForFunction((count) => window.completedZoomReads > count, completedZoomReads)
  await page.evaluate(() => window.pendingZoomReads.shift()())
  await page.waitForTimeout(100)
  assert.equal(await page.evaluate(() => window.zoomLocked()), false, 'old reads must not relock terminal zoom')
  const toggle = page.locator('.system-sidebar-toggle')
  const paste = await page.evaluate(() => window.labels.paste)
  // Connect and right-click immediately, before any paste/clipboard action.
  await page.evaluate(() => window.connectFixture())
  for (const edge of [false, true]) {
    const bounds = await host.boundingBox()
    const position = edge ? { x: bounds.width - 8, y: bounds.height - 8 } : { x: 100, y: 80 }
    await host.click({ button: 'right', position })
    await page.locator('.terminal-context-menu').waitFor()
    for (let update = 0; update < 80; update++) {
      await page.evaluate(() => window.updateFixture(true))
    }
    assert.equal(await page.evaluate(() => window.clipboardReads), 0)
    assert.equal(await page.locator('.terminal-context-menu').count(), 1)
    await page.keyboard.press('Escape')
    await page.locator('.terminal-context-menu').waitFor({ state: 'detached' })
  }
  for (const capability of [true, false]) {
    await page.evaluate((value) => window.updateFixture(value), capability)
    for (let cycle = 0; cycle < 20; cycle++) {
      // Update the parent while an actual xterm context menu is open.
      await host.click({ button: 'right', position: { x: 100, y: 80 } })
      const menu = page.locator('.terminal-context-menu')
      await menu.waitFor()
      for (let update = 0; update < 5; update++) {
        await page.evaluate((value) => window.updateFixture(value), capability)
      }
      await menu.getByRole('menuitem', { name: `${paste} ⌘V`, exact: true }).click()
      await menu.waitFor({ state: 'detached' })
      await page.waitForFunction((count) => window.clipboardReads === count, cycle + (capability ? 0 : 20) + 1)
      await page.waitForFunction(() => document.activeElement?.classList.contains('xterm-helper-textarea'))
      await toggle.click()
      assert.equal(await page.locator('.fs-sidebar').evaluate((el) => el.classList.contains('is-collapsed')), true)
      await toggle.click()
      assert.equal(await page.locator('.fs-sidebar').evaluate((el) => el.classList.contains('is-collapsed')), false)
      assert.equal(await page.locator('.connection-summary').count(), 1)
    }
  }
  await page.waitForFunction(() => window.writes.filter((value) => value === window.clipboardText).length === 40)
  assert.equal(await page.evaluate(() => window.clipboardReads), 40)
  await page.addStyleTag({ content: 'html, body, #root { height: 100%; margin: 0; }' })
  await page.evaluate(() => {
    const fixture = document.querySelector('#root > div')
    fixture.style.width = '100%'
    fixture.style.height = '100%'
  })
  for (const viewport of [
    { width: 1073, height: 546 },
    { width: 800, height: 500 }
  ]) {
    await page.setViewportSize(viewport)
    const terminal = await host.boundingBox()
    const sidebar = await toggle.boundingBox()
    assert.ok(terminal.width > 300 && terminal.height > 300, JSON.stringify({ viewport, terminal }))
    assert.ok(sidebar.x >= 0 && sidebar.y >= 0 && sidebar.y + sidebar.height <= viewport.height)
    await toggle.click()
    await toggle.click()
  }
  await page.evaluate(() => window.mountSettings())
  const panel = page.locator('#preferences')
  const lines = panel.locator('input[type="number"]')
  const toggles = panel.locator('input[type="checkbox"]')
  assert.equal(await lines.inputValue(), '6000')
  assert.deepEqual(
    await lines.evaluate((input) => {
      const style = window.getComputedStyle(input)
      return [style.appearance, style.fontSize, input.parentElement.getBoundingClientRect().height]
    }),
    ['textfield', '13px', 36]
  )
  await lines.press('ArrowUp')
  assert.equal(await lines.inputValue(), '6001')
  await lines.press('ArrowDown')
  assert.equal(await lines.inputValue(), '6000')
  for (const invalid of ['', '-1', '1.5', '4294967296']) {
    await lines.fill(invalid)
    assert.equal(await lines.evaluate((input) => input.validity.valid), false)
    await lines.press('Tab')
    assert.equal(await lines.inputValue(), '6000')
  }
  assert.equal(await page.evaluate(() => window.terminal.options.scrollback), 6000)
  await lines.fill('12')
  await lines.press('Enter')
  await page.waitForFunction(() => window.terminal.options.scrollback === 12)
  await toggles.nth(0).click()
  await page.waitForFunction(() => window.terminal.options.scrollback === 0xffffffff)
  assert.equal(await lines.isDisabled(), true)
  await toggles.nth(0).click()
  await page.waitForFunction(() => window.terminal.options.scrollback === 12)
  await toggles.nth(1).click()
  await toggles.nth(2).click()
  await page.evaluate(
    () =>
      new Promise((resolve) => {
        window.terminal.write('\x1b[2J\x1b[Hcopy-me', resolve)
      })
  )
  await page.evaluate(() => window.terminal.select(0, 0, 4))
  assert.equal(await page.evaluate(() => window.copied), undefined)
  await page.evaluate(() => window.terminal.clearSelection())
  await host.scrollIntoViewIfNeeded()
  const screen = await host.locator('.xterm-screen').boundingBox()
  const { cols, rows } = await page.evaluate(() => ({ cols: window.terminal.cols, rows: window.terminal.rows }))
  await page.mouse.move(screen.x + 1, screen.y + screen.height / rows / 2)
  await page.mouse.down()
  await page.mouse.move(screen.x + (screen.width / cols) * 7, screen.y + screen.height / rows / 2, { steps: 5 })
  assert.equal(await page.evaluate(() => window.copied), undefined)
  await page.mouse.up()
  await page.waitForFunction(() => window.copied === 'copy-me', undefined, { timeout: 3000 })
  await host.click({ button: 'right', position: { x: 100, y: 80 } })
  await page.waitForFunction(() => window.clipboardReads === 41, undefined, { timeout: 3000 })
  assert.equal(await page.locator('.terminal-context-menu').count(), 0)
  await host.click({ button: 'right', modifiers: ['Shift'], position: { x: 100, y: 80 } })
  await page.locator('.terminal-context-menu').waitFor({ timeout: 3000 })
  assert.equal(await page.evaluate(() => window.clipboardReads), 41)
  await page.keyboard.press('Escape')
  await page.locator('.terminal-context-menu').waitFor({ state: 'detached' })
  await page.evaluate(() => {
    window.clipboardText = 'first\nsecond'
  })
  await host.click({ button: 'right', position: { x: 100, y: 80 } })
  await page.locator('.confirm-action-dialog').waitFor({ timeout: 3000 })
  await page.keyboard.press('Escape')
  await page.locator('.confirm-action-dialog').waitFor({ state: 'detached' })
  assert.equal(await page.evaluate(() => window.writes.some((text) => text.includes('first'))), false)
  await host.click({ button: 'right', modifiers: ['Shift'], position: { x: 100, y: 80 } })
  await page.locator('.terminal-context-menu').waitFor()
  await page.evaluate(() => window.replaceSession())
  await page.locator('.terminal-context-menu').waitFor({ state: 'detached', timeout: 2000 })
  for (const change of ['pane', 'session', 'focus']) {
    await page.evaluate(() => {
      window.fileterm.readClipboardText = () =>
        new Promise((resolve) => {
          window.finishRead = resolve
        })
    })
    await host.click({ button: 'right', position: { x: 100, y: 80 } })
    await page.waitForFunction(() => Boolean(window.finishRead))
    await page.evaluate(async (change) => {
      if (change === 'pane') {
        window.switchPane(false)
        window.switchPane(true)
      } else if (change === 'session') window.replaceSession()
      const input = document.body.appendChild(document.createElement('input'))
      input.id = 'next-target'
      input.focus()
      window.finishRead('stale-paste')
      window.finishRead = null
      await new Promise((resolve) => window.requestAnimationFrame(resolve))
    }, change)
    assert.equal(await page.evaluate(() => document.activeElement.id), 'next-target')
    assert.equal(await page.evaluate(() => window.writes.some((text) => text.includes('stale-paste'))), false)
    await page.locator('#next-target').evaluate((node) => node.remove())
  }
  await page.evaluate(() => {
    window.fileterm.platform = 'win32'
    document.documentElement.dataset.platform = 'win32'
    window.mountShortcuts()
  })
  const reset = page.locator('[data-shortcut="zoomReset"]')
  await reset.click()
  const row = reset.locator('xpath=ancestor::div[contains(@class,"shortcut-row")]')
  const height = await row.evaluate((element) => element.offsetHeight)
  await page.keyboard.press('Control+Shift+Minus')
  await page.locator('.feedback-bubble--warning').waitFor({ timeout: 3000 })
  assert.equal(await row.evaluate((element) => element.offsetHeight), height)
  assert.equal(await reset.getAttribute('aria-pressed'), 'true')
  await page.keyboard.press('Control+Shift+G')
  assert.equal(await reset.innerText(), 'Ctrl+Shift+G')
  await page.locator('[data-shortcut-reset="zoomReset"]').click()
  assert.equal(await reset.innerText(), 'Ctrl+0')
  assert.deepEqual(errors, [])
  console.log(
    'PASS: connect then immediately right-click without paste, production React, 40 real xterm pastes, 360 open-menu parent updates, 40 sidebar cycles, live scrollback, selection copy, right-click paste, Shift menu, multiline confirmation and stale clipboard reads'
  )
} finally {
  await browser?.close()
  rmSync(directory, { recursive: true, force: true })
}
