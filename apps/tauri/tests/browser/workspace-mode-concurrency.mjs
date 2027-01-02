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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-workspace-mode-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useWorkspaceMode} from './apps/tauri/src/renderer/features/layout/use-workspace-mode'
import {useLayoutSettingsController} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/layout'
import {WorkspaceModeSettingsPanel} from './apps/tauri/src/renderer/features/settings/settings-modal/panels/workspace-mode-settings-panel'
import {SettingsModalProvider} from './apps/tauri/src/renderer/features/settings/settings-modal/context'
import {t,setLocale} from './apps/tauri/src/renderer/i18n'
setLocale('enUS')
window.listeners = new Set()
window.server = {workspaceMode:'standard', compactTabBar:false, pillButtons:false}
window.pending = []
window.pendingReads = []
window.completedReads = 0
window.holdRead = false
window.failBefore = false
window.failRead = false
const snapshot = () => ({...window.server})
window.emit = mode => { window.server.workspaceMode = mode; for (const cb of window.listeners) cb(snapshot()) }
window.emitStale = mode => { for (const cb of window.listeners) cb({...snapshot(),workspaceMode:mode}) }
window.emitLayout = patch => {window.server={...window.server,...patch};for(const cb of window.listeners)cb(snapshot())}
const api = { platform:'web', isDesktop:false,
 getUiPreferences: async () => {const current=snapshot();if(window.holdRead)await new Promise(resolve=>window.pendingReads.push(resolve));window.completedReads++;if(window.failRead)throw new Error("read failed");return current},
 onUiPreferencesChanged: cb => {window.listeners.add(cb);return () => window.listeners.delete(cb)},
 setUiPreferences: patch => { if(window.failBefore){window.failBefore=false;return Promise.reject(new Error('save failed'))} window.server = {...window.server,...patch}; const result=snapshot(); for (const cb of window.listeners) cb(result); return new Promise((resolve,reject)=>window.pending.push({resolve:()=>resolve(result),reject:()=>reject(new Error('save failed'))})) }
}
function App() {
 const [appMode] = useWorkspaceMode(api)
 const layout = useLayoutSettingsController({state:{desktopApi:api},initialWorkspaceMode:'standard',uiPreferences:{compactTabBar:false,pillButtons:false}})
 window.layout = layout
 window.chooseMode = layout.setWorkspaceModePreference
 const context={...layout,t,desktopApi:api,topologyServiceProbeIntervalSeconds:5,overviewSectionOrder:[], overviewSectionMeta:{},suppressOverviewCardClickRef:{current:false}}
 return <SettingsModalProvider value={context}><output data-app>{appMode}</output><output data-error>{layout.workspaceModeError}</output><WorkspaceModeSettingsPanel/></SettingsModalProvider>
}
const reactRoot=createRoot(document.getElementById('root'))
let generation=0
window.remount = () => reactRoot.render(<App key={++generation}/>)
window.remount()
`
    },
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    await page.setContent('<div id="root"></div>')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    const standard = page.locator('input[value="standard"]')
    const server = page.locator('input[value="server-management"]')
    await standard.waitFor()
    await server.check()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => {
      window.chooseMode('server-management')
      window.chooseMode('server-management')
    })
    assert.equal(await page.evaluate(() => window.pending.length), 1, 'repeated submits must be blocked')
    await page.waitForFunction(() => document.querySelector('[data-app]').textContent === 'server-management')
    await page.evaluate(() => window.emit('standard'))
    await page.waitForFunction(() => document.querySelector('[data-app]').textContent === 'standard')
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('input[value="standard"]').disabled)
    assert.equal(await standard.isChecked(), true, 'late success must not restore the old mode')
    await server.check()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.emit('server-management'))
    await page.waitForFunction(() => document.querySelector('[data-app]').textContent === 'server-management')
    await page.evaluate(() => window.pending.shift().reject())
    await page.waitForFunction(() => !document.querySelector('input[value="server-management"]').disabled)
    assert.equal(await server.isChecked(), true, 'late failure must not roll back a newer mode')
    await page.evaluate(() => window.emitStale('standard'))
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(await server.isChecked(), true, 'an old event must not overwrite the current persisted mode')
    assert.equal(await page.locator('[data-app]').textContent(), 'server-management')
    await page.evaluate(() => {
      window.holdRead = true
      window.emit('standard')
    })
    await page.waitForFunction(() => window.pendingReads.length === 4)
    const beforeNewReads = await page.evaluate(() => {
      const count = window.completedReads
      window.holdRead = false
      window.emit('server-management')
      return count
    })
    await page.waitForFunction((count) => window.completedReads >= count + 4, beforeNewReads)
    const beforeOldReads = await page.evaluate(() => {
      const count = window.completedReads
      for (const release of window.pendingReads.splice(0)) release()
      return count
    })
    await page.waitForFunction((count) => window.completedReads >= count + 4, beforeOldReads)
    await page.evaluate(
      () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
    )
    assert.equal(await server.isChecked(), true, 'an older read must not override the latest mode')
    assert.equal(await page.locator('[data-app]').textContent(), 'server-management')
    await page.evaluate(() => {
      window.failBefore = true
    })
    await standard.click()
    await page.waitForFunction(() => !window.failBefore && !document.querySelector('input[value="standard"]').disabled)
    assert.equal(await server.isChecked(), true, 'a rejected write rolls back when there is no newer update')
    await standard.check()
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !document.querySelector('input[value="standard"]').disabled)
    await page.waitForFunction(() => document.querySelector('[data-app]').textContent === 'standard')
    assert.equal(await standard.isChecked(), true, 'retry persists the selected mode')
    await page.evaluate(() => {
      window.failRead = true
      window.emit('server-management')
    })
    await page.waitForFunction(() => document.querySelector('[data-error]').textContent.includes('Unable to load'))
    assert.equal(await standard.isChecked(), true, 'a failed refresh keeps the last known mode')
    await page.evaluate(() => {
      window.failRead = false
      window.emit('server-management')
    })
    await page.waitForFunction(() => document.querySelector('[data-app]').textContent === 'server-management')
    await page.waitForFunction(() => document.querySelector('[data-error]').textContent === '')
    assert.equal(await server.isChecked(), true, 'a later successful event recovers the mode')
    await page.evaluate(() => window.remount())
    await page.waitForFunction(() => document.querySelector('[data-app]').textContent === 'server-management')
    await page.waitForFunction(() => document.querySelector('input[value="server-management"]').checked)
    assert.equal(await server.isChecked(), true, 'opening settings reconciles a stale initial mode')

    await page.evaluate(() => window.layout.setCompactTabBarPreference(true))
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.emitLayout({ compactTabBar: false }))
    await page.waitForFunction(() => window.layout.compactTabBar === false)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !window.layout.isSavingCompactTabBar)
    assert.equal(
      await page.evaluate(() => window.layout.compactTabBar),
      false,
      'late compact bar save must not override a newer event'
    )
    await page.evaluate(() => window.layout.setPillButtonsPreference(true))
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.emitLayout({ pillButtons: false }))
    await page.waitForFunction(() => window.layout.pillButtons === false)
    await page.evaluate(() => window.pending.shift().resolve())
    await page.waitForFunction(() => !window.layout.isSavingPillButtons)
    assert.equal(
      await page.evaluate(() => window.layout.pillButtons),
      false,
      'late button shape save must not override a newer event'
    )
    await page.evaluate(() => window.layout.setCompactTabBarPreference(true))
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.emitLayout({ compactTabBar: false }))
    await page.waitForFunction(() => window.layout.compactTabBar === false)
    await page.evaluate(() => window.pending.shift().reject())
    await page.waitForFunction(() => !window.layout.isSavingCompactTabBar)
    assert.equal(
      await page.evaluate(() => window.layout.compactTabBar),
      false,
      'late failed compact bar save must not undo newer settings'
    )
    assert.ok(await page.evaluate(() => window.layout.compactTabBarError))
    await page.evaluate(() => window.layout.setPillButtonsPreference(true))
    await page.waitForFunction(() => window.pending.length === 1)
    await page.evaluate(() => window.emitLayout({ pillButtons: false }))
    await page.waitForFunction(() => window.layout.pillButtons === false)
    await page.evaluate(() => window.pending.shift().reject())
    await page.waitForFunction(() => !window.layout.isSavingPillButtons)
    assert.equal(
      await page.evaluate(() => window.layout.pillButtons),
      false,
      'late failed button shape save must not undo newer settings'
    )
    assert.ok(await page.evaluate(() => window.layout.pillButtonsError))
    console.log('workspace mode save and event ordering passed')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
