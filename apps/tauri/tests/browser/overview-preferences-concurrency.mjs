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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-overview-prefs-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useSettingsModalState} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/state'
import {useSettingsModalEffects} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/effects'
import {useOverviewSettingsController} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/overview'
import {useAgentSettingsController} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/agent'
import {OverviewContentSettingsSection} from './apps/tauri/src/renderer/features/settings/settings-modal/panels/overview-content-settings-section'
import {SettingsModalProvider} from './apps/tauri/src/renderer/features/settings/settings-modal/context'
import {t,setLocale} from './apps/tauri/src/renderer/i18n'
setLocale('enUS')
window.listeners = new Set()
window.pending = []
window.pendingReads = []
window.holdRead = false
window.failRead = false
window.silentSave = false
window.failBefore = false
window.deferCommit = false
window.readsCompleted = 0
window.server = {overviewShowStats:true,overviewShowRecent:true,overviewShowAllConnections:true,overviewShowQuickActions:true,overviewSectionOrder:['stats','recent','allConnections','quickActions']}
const snapshot = () => structuredClone(window.server)
window.emit = patch => {window.server={...window.server,...patch};for(const cb of window.listeners)cb(snapshot())}
window.emitStale = patch => {for(const cb of window.listeners)cb({...snapshot(),...patch})}
const api = {platform:'web',isDesktop:false,
 listImportedFonts:async()=>[],getUpdateStatus:async()=>({state:'idle'}),onUpdateStatus:()=>()=>{},
 getUiPreferences:async()=>{const current=snapshot();if(window.holdRead)await new Promise(resolve=>window.pendingReads.push(resolve));window.readsCompleted++;if(window.failRead)throw new Error("read failed");return current},
 onUiPreferencesChanged:cb=>{window.listeners.add(cb);return()=>window.listeners.delete(cb)},
 setUiPreferences:patch=>{if(window.failBefore){window.failBefore=false;return Promise.reject(new Error("save failed"))}if(window.deferCommit)return new Promise((resolve,reject)=>window.pending.push({resolve:()=>{window.server={...window.server,...patch};resolve(snapshot())},reject:()=>reject(new Error('save failed'))}));window.server={...window.server,...patch};const saved=snapshot();if(!window.silentSave)for(const cb of window.listeners)cb(saved);if(window.fastSave)return Promise.resolve(saved);return new Promise((resolve,reject)=>window.pending.push({resolve:()=>resolve(saved),reject:()=>reject(new Error('save failed'))}))}
}
window.fileterm=api
const initial=snapshot()
const tabs=new Set(['workspace-mode'])
function App(){
 const [prefsProp,setPrefsProp]=React.useState(initial);window.replacePrefs=setPrefsProp
 const state=useSettingsModalState('workspace-mode',initial);window.settingsState=state
 const overview=useOverviewSettingsController({state});window.agent=useAgentSettingsController({state})
 window.chooseStats=overview.setOverviewShowStatsPreference
 useSettingsModalEffects({state,initialTab:'workspace-mode',visibleSettingsTabs:tabs,uiPreferences:prefsProp})
 return <SettingsModalProvider value={{...overview,t,desktopApi:api}}><output data-error>{overview.overviewPreferenceError}</output><OverviewContentSettingsSection/></SettingsModalProvider>
}
createRoot(document.getElementById('root')).render(<App/>)
`
    },
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'import.meta.env.DEV': 'false', 'process.env.NODE_ENV': JSON.stringify('production') },
    loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage({ viewport: { width: 800, height: 800 } })
    page.setDefaultTimeout(5000)
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addStyleTag({
      content:
        '.overview-preference-row{display:flex;align-items:center;height:70px;gap:20px}.overview-preference-copy{flex:1}'
    })
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    const stats = page.locator('[data-fileterm-sort-id="stats"] input')
    const recent = page.locator('[data-fileterm-sort-id="recent"] input')
    await stats.waitFor()
    await stats.uncheck()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => {
      window.chooseStats(false)
      window.chooseStats(false)
    })
    assert.equal(await page.evaluate(() => window.pending.length), 1, 'duplicate submissions must be blocked')
    await page.evaluate(() => window.emit({ overviewShowRecent: false }))
    await page.waitForFunction(() => !document.querySelector('[data-fileterm-sort-id="recent"] input').checked)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('.overview-preference-list').inert)
    assert.equal(await recent.isChecked(), false, 'a late reply must preserve another window’s change')
    await stats.check()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.emit({ overviewShowStats: true }))
    await page.evaluate(() => window.pending.shift().reject())
    await page.waitForFunction(() => !document.querySelector('.overview-preference-list').inert)
    assert.equal(await stats.isChecked(), true, 'a late failure must not roll back a newer update')
    await page.evaluate(() => window.emitStale({ overviewShowRecent: true }))
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(await recent.isChecked(), false, 'an older event must not replace persisted settings')
    await recent.check()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('.overview-preference-list').inert)
    await recent.uncheck()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('.overview-preference-list').inert)
    await page.evaluate(() => {
      window.holdRead = true
      window.emit({ overviewShowRecent: true })
    })
    await page.waitForFunction(() => window.pendingReads.length >= 2)
    const newRead = await page.evaluate(() => {
      const count = window.readsCompleted
      window.holdRead = false
      window.emit({ overviewShowRecent: false })
      return count
    })
    await page.waitForFunction((count) => window.readsCompleted > count, newRead)
    const oldRead = await page.evaluate(() => {
      const count = window.readsCompleted
      window.pendingReads.splice(0).forEach((resolve) => resolve())
      return count
    })
    await page.waitForFunction((count) => window.readsCompleted > count, oldRead)
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(await recent.isChecked(), false, 'an old read must not replace a newer read')
    await page.evaluate(() => {
      window.failRead = true
      window.emit({ overviewShowRecent: true })
    })
    await page.waitForFunction(() => document.querySelector('[data-error]').textContent.includes('Unable to load'))
    assert.equal(await recent.isChecked(), false, 'a failed refresh keeps the last known preference')
    await page.evaluate(() => {
      window.failRead = false
      window.emit({ overviewShowRecent: true })
    })
    await page.waitForFunction(() => document.querySelector('[data-error]').textContent === '')
    await page.waitForFunction(() => document.querySelector('[data-fileterm-sort-id="recent"] input').checked)
    const source = await page.locator('[data-fileterm-sort-id="quickActions"]').boundingBox()
    const target = await page.locator('[data-fileterm-sort-id="stats"]').boundingBox()
    assert.ok(source && target)
    await page.mouse.move(source.x + 15, source.y + 20)
    await page.mouse.down()
    await page.mouse.move(target.x + 15, target.y + 10, { steps: 8 })
    await page.mouse.up()
    await page.waitForFunction(() => window.pending.length === 1)
    const externalOrder = ['recent', 'stats', 'allConnections', 'quickActions']
    await page.evaluate((order) => window.emit({ overviewSectionOrder: order }), externalOrder)
    await page.waitForFunction(
      () => document.querySelector('.overview-preference-row').dataset.filetermSortId === 'recent'
    )
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('.overview-preference-list').inert)
    assert.deepEqual(
      await page
        .locator('.overview-preference-row')
        .evaluateAll((rows) => rows.map((row) => row.dataset.filetermSortId)),
      externalOrder,
      'a late sort reply must preserve the latest order'
    )
    await page.evaluate(() => {
      window.holdRead = true
      window.emitStale({})
    })
    await page.waitForFunction(() => window.pendingReads.length >= 2)
    await page.evaluate(() => {
      window.holdRead = false
      window.silentSave = true
    })
    await stats.uncheck()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('.overview-preference-list').inert)
    const beforeHeldRead = await page.evaluate(() => {
      const count = window.readsCompleted
      window.pendingReads.splice(0).forEach((resolve) => resolve())
      return count
    })
    await page.waitForFunction((count) => window.readsCompleted > count, beforeHeldRead)
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(await stats.isChecked(), false, 'a read started before a successful save must not replace it')
    await page.evaluate(() => {
      window.silentSave = false
      window.failBefore = true
    })
    await stats.click()
    await page.waitForFunction(() => !window.failBefore && !document.querySelector('.overview-preference-list').inert)
    assert.equal(await stats.isChecked(), false, 'a failed save without a newer event rolls back')
    await stats.check()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('.overview-preference-list').inert)
    assert.equal(await stats.isChecked(), true, 'the same option can be retried')

    await page.evaluate(() =>
      window.emit({
        mcpAgent: { connectionScope: 'all-saved-connections', operationPolicy: 'full-access', allowedProfileIds: [] }
      })
    )
    await page.waitForFunction(() => window.settingsState.mcpAgentPreferences.operationPolicy === 'full-access')
    await page.evaluate(() =>
      window.emitStale({
        mcpAgent: { connectionScope: 'all-saved-connections', operationPolicy: 'read-only', allowedProfileIds: [] }
      })
    )
    await page.waitForTimeout(100)
    assert.equal(
      await page.evaluate(() => window.settingsState.mcpAgentPreferences.operationPolicy),
      'full-access',
      'stale events must not misrepresent MCP permissions'
    )
    await page.evaluate(() => {
      window.holdRead = true
      window.emit({
        mcpAgent: { connectionScope: 'all-saved-connections', operationPolicy: 'full-access', allowedProfileIds: [] }
      })
    })
    await page.waitForFunction(() => window.pendingReads.length >= 2)
    await page.evaluate(() => {
      window.holdRead = false
      window.silentSave = true
      window.agent.saveMcpAgentPreferences({ operationPolicy: 'read-only' })
    })
    await page.waitForFunction(() => window.pending.length === 1 && window.settingsState.mcpAgentOperation === 'save')
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => window.settingsState.mcpAgentOperation === null)
    await page.evaluate(() => window.pendingReads.splice(0).forEach((resolve) => resolve()))
    await page.waitForTimeout(100)
    assert.equal(
      await page.evaluate(() => window.settingsState.mcpAgentPreferences.operationPolicy),
      'read-only',
      'a read started before a permission save must not undo it'
    )
    await page.evaluate(() => {
      window.failRead = true
      window.emitStale({ mcpAgent: { operationPolicy: 'full-access' } })
    })
    await page.waitForFunction(
      () => window.settingsState.mcpAgentMessage === 'Unable to load the latest MCP / CLI permissions.'
    )
    assert.equal(
      await page.evaluate(() => window.settingsState.mcpAgentPreferences.operationPolicy),
      'read-only',
      'a failed refresh retains the last known permissions'
    )
    await page.evaluate(() => {
      window.failRead = false
      window.emit({})
    })
    await page.waitForFunction(() => window.settingsState.mcpAgentMessage === null)
    assert.equal(
      await page.evaluate(() => window.settingsState.mcpAgentPreferences.operationPolicy),
      'read-only',
      'a later event reloads permissions'
    )
    await page.evaluate(() =>
      window.emit({
        mcpAgent: { connectionScope: 'all-saved-connections', operationPolicy: 'full-access', allowedProfileIds: [] }
      })
    )
    await page.waitForFunction(() => window.settingsState.mcpAgentPreferences.operationPolicy === 'full-access')
    await page.evaluate(() => {
      window.holdRead = true
      window.emit({})
    })
    await page.waitForFunction(() => window.pendingReads.length >= 2)
    await page.evaluate(() => {
      window.holdRead = false
      window.fastSave = true
      window.silentSave = true
      window.agent.saveMcpAgentPreferences({ operationPolicy: 'read-only' })
    })
    await page.waitForFunction(() => window.settingsState.mcpAgentPreferences.operationPolicy === 'read-only')
    await page.evaluate(() => window.pendingReads.splice(0).forEach((resolve) => resolve()))
    await page.waitForTimeout(100)
    assert.equal(
      await page.evaluate(() => window.settingsState.mcpAgentPreferences.operationPolicy),
      'read-only',
      'a quick permission save also invalidates old reads'
    )
    await page.evaluate(() => {
      window.holdRead = true
      window.emit({
        mcpAgent: { connectionScope: 'all-saved-connections', operationPolicy: 'full-access', allowedProfileIds: [] }
      })
    })
    await page.waitForFunction(() => window.pendingReads.length >= 2)
    await page.evaluate(() => {
      window.holdRead = false
      window.replacePrefs({ ...window.server })
    })
    await page.waitForFunction(() => window.settingsState.mcpAgentPreferences.operationPolicy === 'full-access')
    await page.evaluate(() => window.pendingReads.splice(0).forEach((resolve) => resolve()))
    await page.waitForTimeout(50)
    assert.equal(
      await page.evaluate(() => window.settingsState.mcpAgentPreferences.operationPolicy),
      'full-access',
      'a shell rerender must restart the pending permission refresh'
    )
    const originalStats = await stats.isChecked()
    await page.evaluate((next) => {
      window.deferCommit = true
      window.chooseStats(next)
    }, !originalStats)
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.emit({}))
    await page.waitForTimeout(30)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(
      (expected) => document.querySelector('[data-fileterm-sort-id="stats"] input').checked === expected,
      !originalStats
    )
    assert.deepEqual(errors, [])
    console.log('overview preference concurrency passed')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
