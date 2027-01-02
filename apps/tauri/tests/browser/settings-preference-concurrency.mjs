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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-settings-pref-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))

try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'; import {createRoot} from 'react-dom/client'
import {useSettingsModalState} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/state'
import {useSettingsPreferencesController} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/preferences'
import {useSettingsModalEffects} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/effects'
import {SettingsModalProvider} from './apps/tauri/src/renderer/features/settings/settings-modal/context'
import {ConnectionsSettingsPanel} from './apps/tauri/src/renderer/features/settings/settings-modal/panels/connections-settings-panel'
import {DEFAULT_SSH_CONNECTION_DEFAULTS} from '@fileterm/core'
window.listeners=new Set();window.reads=[];window.writes=[];window.holdRead=false
window.server={autoCheckUpdates:true,updateChannel:'beta',terminalZoomLocked:false,terminalRenderer:'dom',uiZoomLocked:false,localTerminalShells:{darwin:'/bin/zsh',linux:'/bin/bash',win32:'pwsh.exe'},filePanelRememberRatio:true,rememberWindowSize:false,showMacosMenuBarIcon:true,appIcon:'glass-light',uiZoomPercent:100,uiFontScalePercent:100,maskConnectionAddresses:false,topologyServiceProbeIntervalSeconds:30,connectionDefaults:{...DEFAULT_SSH_CONNECTION_DEFAULTS},mcpAgent:{},overviewSectionOrder:[]}
window.initial=structuredClone(window.server)
window.fileterm={platform:'darwin',arch:'arm64',listImportedFonts:async()=>[],getUpdateStatus:async()=>({}),onUpdateStatus:()=>()=>{},getUiPreferences:()=>{const value=structuredClone(window.server);return window.holdRead?new Promise(resolve=>window.reads.push(()=>resolve(value))):Promise.resolve(value)},setUiPreferences:input=>new Promise((resolve,reject)=>window.writes.push({input,resolve,reject})),onUiPreferencesChanged:cb=>{window.listeners.add(cb);return()=>window.listeners.delete(cb)}}
window.emit=payload=>{for(const cb of window.listeners)cb(payload)}
const t=new Proxy({}, {get:(_,key)=>String(key)})
function App(){const state=useSettingsModalState('general',window.initial);const prefs=useSettingsPreferencesController({state});useSettingsModalEffects({state,initialTab:'general',visibleSettingsTabs:new Set(['general']),uiPreferences:window.initial});window.state=state;window.prefs=prefs;return <SettingsModalProvider value={{...prefs,t,desktopApi:window.fileterm}}><ConnectionsSettingsPanel/></SettingsModalProvider>}
createRoot(document.getElementById('root')).render(<App/>);
`
    },
    bundle: true,
    loader: { '.css': 'empty', '.svg': 'text' },
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'process.env.NODE_ENV': JSON.stringify('production'), 'import.meta.env.DEV': 'false' },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(5000)
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.listeners.size > 0)
    const socket = page.getByRole('textbox', { name: 'sshAgentSocketPath' })
    await socket.fill('/draft/agent.sock')
    await page.evaluate(() => {
      window.prefs.updateLocalTerminalShellDraft('darwin', '/custom/shell')
      window.server.autoCheckUpdates = false
      window.server.localTerminalShells.darwin = '/new/shell'
      window.server.connectionDefaults.sshAgentSocketPath = '/remote/agent.sock'
      window.emit(window.initial)
    })
    await page.waitForFunction(() => window.state.autoCheckUpdates === false)
    assert.equal(await page.evaluate(() => window.state.localTerminalShellDrafts.darwin), '/custom/shell')
    assert.equal(await page.evaluate(() => window.state.localTerminalShells.darwin), '/new/shell')
    assert.equal(await socket.inputValue(), '/draft/agent.sock')

    await page.evaluate(() => window.prefs.setUpdateCheckPreference(true))
    await page.waitForFunction(() => window.writes.length === 1)
    await page.evaluate(() => {
      window.server.autoCheckUpdates = false
      window.emit({ ...window.initial, autoCheckUpdates: true })
      window.writes.shift().resolve({ ...window.initial, autoCheckUpdates: true })
    })
    await page.waitForFunction(() => !window.state.isSavingUpdatePreference && !window.state.autoCheckUpdates)

    await page.evaluate(() => window.prefs.setUpdateCheckPreference(true))
    await page.waitForFunction(() => window.writes.length === 1)
    await page.evaluate(() => {
      window.server.autoCheckUpdates = true
      window.holdRead = true
      window.emit({ ...window.initial, autoCheckUpdates: false })
      window.writes.shift().reject(new Error('save failed'))
    })
    await page.waitForFunction(() => !window.state.isSavingUpdatePreference)
    assert.equal(await page.evaluate(() => window.state.autoCheckUpdates), true, 'an old failure must not roll back')
    await page.evaluate(() => {
      window.holdRead = false
      window.reads.splice(0).forEach((resolve) => resolve())
      window.emit(window.initial)
    })
    await page.waitForFunction(() => window.state.autoCheckUpdates)
    assert.ok(await page.evaluate(() => window.state.updatePreferenceError))
    assert.equal(await page.evaluate(() => window.state.localTerminalShellDrafts.darwin), '/custom/shell')

    await page.evaluate(() => {
      window.holdRead = true
      window.server.autoCheckUpdates = false
      window.emit(window.initial)
    })
    await page.waitForFunction(() => window.reads.length >= 2)
    await page.evaluate(() => {
      window.holdRead = false
      window.server.autoCheckUpdates = true
      window.emit(window.initial)
    })
    await page.waitForTimeout(50)
    await page.evaluate(() => window.reads.splice(0).forEach((resolve) => resolve()))
    await page.waitForTimeout(50)
    assert.equal(await page.evaluate(() => window.state.autoCheckUpdates), true)
  } finally {
    await browser.close()
  }
  process.stdout.write('settings preference concurrency passed\n')
} finally {
  rmSync(directory, { recursive: true, force: true })
}
