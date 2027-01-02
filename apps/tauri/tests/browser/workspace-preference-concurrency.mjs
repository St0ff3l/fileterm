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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-workspace-prefs-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useWorkspaceIpcSync} from './apps/tauri/src/renderer/hooks/use-workspace-ipc-sync'
import {DEFAULT_SSH_CONNECTION_DEFAULTS,DEFAULT_RESOURCE_MONITORING_METRICS,DEFAULT_RESOURCE_MONITORING_METRIC_ORDER,DEFAULT_OVERVIEW_SECTION_ORDER,createDefaultThemeConfig} from '@fileterm/core'
const initial={followSystemTheme:false,theme:'fileterm-dark',themeConfig:createDefaultThemeConfig('dark'),customThemes:[],locale:'enUS',connectionDefaults:structuredClone(DEFAULT_SSH_CONNECTION_DEFAULTS),terminalZoomLocked:false,uiZoomLocked:false,uiZoomPercent:100,uiFontScalePercent:100,rememberWindowSize:false,filePanelRememberRatio:true,transferSidebarCollapsedByDefault:true,resourceMonitoringMetrics:[...DEFAULT_RESOURCE_MONITORING_METRICS],resourceMonitoringMetricOrder:[...DEFAULT_RESOURCE_MONITORING_METRIC_ORDER],overviewShowStats:true,overviewShowRecent:true,overviewShowAllConnections:true,overviewShowQuickActions:true,overviewSectionOrder:[...DEFAULT_OVERVIEW_SECTION_ORDER],terminalFontWeight:400,terminalLineHeight:1,terminalRenderer:'webgl'}
window.resetServer=()=>{window.server=structuredClone(initial);window.server.overviewShowRecent=false}
window.resetServer()
window.calls=[];window.listeners=new Set();window.holdWrite=false;window.failWrite=false;window.holdRead=false;window.failRead=false;window.completedReads=0;window.initialOverride={};window.provideInitial=true
window.emitStale=()=>{for(const cb of window.listeners)cb(structuredClone(initial))}
window.emit=patch=>{window.server={...window.server,...patch};for(const cb of window.listeners)cb(structuredClone(window.server))}
const noop=()=>()=>{}
const api=new Proxy({platform:'web',isDesktop:false,
 getUiPreferences:async()=>{const value=structuredClone(window.server);if(window.holdRead){window.holdRead=false;await new Promise(resolve=>window.releaseRead=resolve)}window.completedReads++;if(window.failRead)throw new Error('read unavailable');return value},
 setUiPreferences:async patch=>{window.calls.push(structuredClone(patch));if(window.holdWrite){window.holdWrite=false;await new Promise(resolve=>window.releaseWrite=resolve)}if(window.failWrite){window.failWrite=false;throw new Error('write unavailable')}window.server={...window.server,...patch,connectionDefaults:{...window.server.connectionDefaults,...patch.connectionDefaults}};for(const cb of window.listeners)cb(structuredClone(window.server));return structuredClone(window.server)},
 onUiPreferencesChanged:cb=>{window.listeners.add(cb);return()=>window.listeners.delete(cb)},
 onWorkspaceSnapshot:async()=>()=>{},getConnectionLibrary:async()=>({profiles:[],folders:[]}),writeDiagnosticLog:async()=>{}
},{get(target,key){if(key in target)return target[key];if(String(key).startsWith('on'))return noop}})
window.fileterm=api
function App(){
 const [prefs,setPrefs]=React.useState(()=>({...structuredClone(initial),...window.initialOverride}))
 window.changeLocal=patch=>setPrefs(value=>({...value,...patch}))
 const update=key=>value=>setPrefs(current=>({...current,[key]:value}))
 useWorkspaceIpcSync({desktopApi:api,isConnectionFormWindow:true,isMainWorkspaceWindow:false,isConnectionManagerWindow:false,
  ...prefs,themeMode:prefs.theme,initialUiPreferences:window.provideInitial?initial:undefined,
  onFollowSystemThemeChange:update('followSystemTheme'),onThemeModeChange:update('theme'),onThemeConfigChange:update('themeConfig'),onCustomThemesChange:update('customThemes'),onLocaleChange:update('locale'),onConnectionDefaultsChange:update('connectionDefaults'),onTerminalZoomLockedChange:update('terminalZoomLocked'),onUiZoomLockedChange:update('uiZoomLocked'),onUiZoomPercentChange:update('uiZoomPercent'),onUiFontScalePercentChange:update('uiFontScalePercent'),onRememberWindowSizeChange:update('rememberWindowSize'),onFilePanelRememberRatioChange:update('filePanelRememberRatio'),onTransferSidebarCollapsedByDefaultChange:update('transferSidebarCollapsedByDefault'),onResourceMonitoringMetricsChange:update('resourceMonitoringMetrics'),onResourceMonitoringMetricOrderChange:update('resourceMonitoringMetricOrder'),onOverviewShowStatsChange:update('overviewShowStats'),onOverviewShowRecentChange:update('overviewShowRecent'),onOverviewShowAllConnectionsChange:update('overviewShowAllConnections'),onOverviewShowQuickActionsChange:update('overviewShowQuickActions'),onOverviewSectionOrderChange:update('overviewSectionOrder'),onError:(scope,error)=>window.errors.push(scope+': '+String(error)),onStatusMessage:()=>{}})
 return <output data-prefs>{JSON.stringify(prefs)}</output>
}
window.errors=[]
const reactRoot=createRoot(document.getElementById('root'))
let generation=0
window.remount=()=>reactRoot.render(<App key={++generation}/>)
window.remount()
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
    const page = await browser.newPage()
    page.setDefaultTimeout(5000)
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.locator('[data-prefs]').waitFor()
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(
      await page.evaluate(() => window.server.overviewShowRecent),
      false,
      'startup must not overwrite newer settings'
    )
    await page.evaluate(() => window.changeLocal({ terminalZoomLocked: true }))
    await page.waitForFunction(() => window.calls.some((call) => call.terminalZoomLocked === true))
    assert.equal(
      await page.evaluate(() => window.server.overviewShowRecent),
      false,
      'an unrelated edit must preserve newer settings'
    )
    assert.deepEqual(await page.evaluate(() => window.calls.at(-1)), { terminalZoomLocked: true })
    await page.waitForFunction(
      () => JSON.parse(document.querySelector('[data-prefs]').textContent).overviewShowRecent === false
    )
    await page.evaluate(() => {
      window.server.connectionDefaults.useEmptyPassword = true
      const local = JSON.parse(document.querySelector('[data-prefs]').textContent).connectionDefaults
      window.changeLocal({ connectionDefaults: { ...local, enableExecChannel: false } })
    })
    await page.waitForFunction(() => window.calls.some((call) => call.connectionDefaults?.enableExecChannel === false))
    assert.deepEqual(await page.evaluate(() => window.calls.at(-1)), {
      connectionDefaults: { enableExecChannel: false }
    })
    assert.equal(await page.evaluate(() => window.server.connectionDefaults.useEmptyPassword), true)
    await page.waitForFunction(
      () => JSON.parse(document.querySelector('[data-prefs]').textContent).connectionDefaults.useEmptyPassword
    )
    const callCount = await page.evaluate(() => {
      const count = window.calls.length
      window.holdWrite = true
      window.changeLocal({ overviewShowStats: false })
      return count
    })
    await page.waitForFunction(() => typeof window.releaseWrite === 'function')
    await page.evaluate(() => window.emit({ overviewShowRecent: true }))
    await page.evaluate(() => window.changeLocal({ overviewShowStats: true }))
    await page.waitForFunction(() => JSON.parse(document.querySelector('[data-prefs]').textContent).overviewShowStats)
    assert.equal(
      await page.evaluate(() => window.calls.length),
      callCount + 1,
      'later writes wait for the in-flight write'
    )
    await page.evaluate(() => window.releaseWrite())
    await page.waitForFunction((count) => window.calls.length === count + 2, callCount)
    await page.waitForFunction(() => window.server.overviewShowStats && window.server.overviewShowRecent)
    await page.waitForFunction(() => JSON.parse(document.querySelector('[data-prefs]').textContent).overviewShowRecent)
    const staleEventRead = await page.evaluate(() => {
      const count = window.completedReads
      window.emitStale()
      return count
    })
    await page.waitForFunction((count) => window.completedReads > count, staleEventRead)
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(
      JSON.parse(await page.locator('[data-prefs]').textContent()).overviewShowRecent,
      true,
      'old event payload cannot replace current preferences'
    )
    const reads = await page.evaluate(() => {
      const count = window.completedReads
      window.holdRead = true
      window.emit({ overviewShowRecent: false })
      return count
    })
    await page.waitForFunction(() => typeof window.releaseRead === 'function')
    await page.evaluate(() => window.emit({ overviewShowRecent: true }))
    await page.waitForFunction((count) => window.completedReads > count, reads)
    await page.evaluate(() => window.releaseRead())
    await page.waitForFunction((count) => window.completedReads > count + 1, reads)
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(
      JSON.parse(await page.locator('[data-prefs]').textContent()).overviewShowRecent,
      true,
      'an older read cannot replace the latest state'
    )
    await page.evaluate(() => {
      window.failWrite = true
      window.changeLocal({ terminalZoomLocked: false })
    })
    await page.waitForFunction(() => window.errors.some((error) => error.includes('write unavailable')))
    await page.waitForFunction(() => JSON.parse(document.querySelector('[data-prefs]').textContent).terminalZoomLocked)
    assert.equal(await page.evaluate(() => window.server.overviewShowRecent), true)
    await page.evaluate(() => window.changeLocal({ terminalZoomLocked: false }))
    await page.waitForFunction(() => !window.server.terminalZoomLocked)
    await page.waitForFunction(() => !JSON.parse(document.querySelector('[data-prefs]').textContent).terminalZoomLocked)
    await page.evaluate(() => {
      window.holdRead = true
      window.releaseRead = undefined
      window.emitStale()
    })
    await page.waitForFunction(() => typeof window.releaseRead === 'function')
    await page.evaluate(() => window.changeLocal({ uiZoomLocked: true }))
    await page.waitForFunction(() => window.server.uiZoomLocked)
    const beforeHeld = await page.evaluate(() => {
      const count = window.completedReads
      window.releaseRead()
      return count
    })
    await page.waitForFunction((count) => window.completedReads > count, beforeHeld)
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(
      JSON.parse(await page.locator('[data-prefs]').textContent()).uiZoomLocked,
      true,
      'a pending old read cannot undo a local save'
    )
    assert.deepEqual(errors, [])
    assert.equal(await page.evaluate(() => window.errors.length), 1)
    await page.evaluate(() => {
      window.resetServer()
      window.calls = []
      window.errors = []
      window.initialOverride = { locale: 'zhCN', theme: 'fileterm-light' }
      window.provideInitial = true
      window.remount()
    })
    await page.waitForFunction(() => window.calls.some((call) => call.locale === 'zhCN'))
    assert.deepEqual(
      await page.evaluate(() => window.calls.at(-1)),
      { locale: 'zhCN', theme: 'fileterm-light' },
      'startup theme and locale persist as a partial patch'
    )
    assert.equal(await page.evaluate(() => window.server.overviewShowRecent), false)
    await page.waitForFunction(
      () => JSON.parse(document.querySelector('[data-prefs]').textContent).overviewShowRecent === false
    )
    await page.evaluate(() => {
      window.resetServer()
      window.calls = []
      window.errors = []
      window.initialOverride = {}
      window.provideInitial = false
      window.failRead = true
      window.remount()
    })
    await page.waitForFunction(() => window.errors.some((error) => error.includes('read unavailable')))
    await page.evaluate(() => window.changeLocal({ terminalZoomLocked: true }))
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(await page.evaluate(() => window.calls.length), 0, 'failed initial load cannot write defaults')
    await page.evaluate(() => {
      window.failRead = false
      window.emitStale()
    })
    await page.waitForFunction(() => window.server.terminalZoomLocked)
    assert.deepEqual(
      await page.evaluate(() => window.calls.at(-1)),
      { terminalZoomLocked: true },
      'a local change survives failed initial loading'
    )
    assert.equal(await page.evaluate(() => window.server.overviewShowRecent), false)
    const beforeUnmountWrites = await page.evaluate(() => {
      window.holdWrite = true
      const count = window.calls.length
      window.changeLocal({ overviewShowStats: false })
      return count
    })
    await page.waitForFunction(() => typeof window.releaseWrite === 'function')
    await page.evaluate(() => window.changeLocal({ overviewShowStats: true }))
    await page.waitForFunction(() => JSON.parse(document.querySelector('[data-prefs]').textContent).overviewShowStats)
    await page.evaluate(() => {
      window.provideInitial = true
      window.remount()
    })
    await page.evaluate(() => window.releaseWrite())
    await page.waitForFunction((count) => window.calls.length >= count + 2, beforeUnmountWrites)
    await page.waitForFunction(() => window.server.overviewShowStats)
    assert.equal(
      await page.evaluate(() => window.server.overviewShowRecent),
      false,
      'queued writes survive unmount without replacing unrelated fields'
    )
    assert.deepEqual(errors, [])
    console.log('workspace preference concurrency passed')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
