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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-tab-state-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useWorkspaceTabs} from './apps/tauri/src/renderer/hooks/use-workspace-tabs'
import {emptyState} from './apps/tauri/src/renderer/app/app-data'
window.writes=[];window.saved=null;window.holdWrite=true;window.failWrite=false;window.holdRead=false;window.failRead=false;window.errors=[]
const api={platform:'web',getUiStateItem:async()=>{const value=window.saved && JSON.stringify(window.saved);const fail=window.failRead;window.failRead=false;if(window.holdRead){window.holdRead=false;await new Promise(resolve=>window.releaseRead=resolve)}if(fail)throw new Error('read failed');return value},
 setUiStateItem:async(key,value)=>{window.writes.push(JSON.parse(value));const fail=window.failWrite;window.failWrite=false;if(window.holdWrite){window.holdWrite=false;await new Promise(resolve=>window.releaseWrite=resolve)}if(fail)throw new Error('save failed');window.saved=JSON.parse(value)},
 writeDiagnosticLog:async()=>{}}
const noop=()=>{}
function App(){
 const [shortcut,setShortcut]=React.useState(0);window.requestShortcut=()=>setShortcut(value=>value+1)
 const tabs=useWorkspaceTabs({desktopApi:api,workspace:emptyState,isMainWorkspaceWindow:true,hasLoadedInitialSnapshot:true,
 locale:'enUS',transferSidebarCollapsedByDefault:false,isBusy:false,newTabRequestVersion:shortcut,splitPaneRequest:null,paneFocusRequest:null,
 onSnapshot:noop,onBusyChange:noop,onStatusMessage:noop,onError:(...args)=>window.errors.push(args),onCloseCurrentWindow:noop,onRequestQuit:noop})
 window.tabs=tabs
 return <output>{JSON.stringify({tabs:tabs.localTabs,ready:tabs.hasHydratedMainTabUiState})}</output>
}
const root=createRoot(document.getElementById('root'));let generation=0;window.remount=()=>root.render(<App key={++generation}/>);window.remount()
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
    await page.waitForFunction(() => window.tabs?.hasHydratedMainTabUiState && window.releaseWrite)
    await page.evaluate(() => window.tabs.addHomeTab())
    await page.waitForFunction(() => window.tabs.localTabs.length === 2)
    await page.waitForTimeout(100)
    assert.equal(await page.evaluate(() => window.writes.length), 1, 'newer tab state must wait for earlier write')
    await page.evaluate(() => window.releaseWrite())
    await page.waitForFunction(() => window.saved?.localTabs.length === 2)
    await page.evaluate(() => {
      window.holdWrite = true
      window.releaseWrite = null
      window.tabs.addHomeTab()
    })
    await page.waitForFunction(() => window.releaseWrite && window.tabs.localTabs.length === 3)
    await page.evaluate(() => window.remount())
    await page.waitForFunction(() => !window.tabs.hasHydratedMainTabUiState)
    await page.evaluate(() => window.releaseWrite())
    await page.waitForFunction(() => window.tabs.hasHydratedMainTabUiState && window.tabs.localTabs.length === 3)
    assert.equal(
      await page.evaluate(() => window.saved.localTabs.length),
      3,
      'remount waits for pending write before reading'
    )
    await page.evaluate(() => {
      window.holdWrite = true
      window.failWrite = true
      window.releaseWrite = null
      window.tabs.addHomeTab()
    })
    await page.waitForFunction(() => window.releaseWrite && window.tabs.localTabs.length === 4)
    await page.evaluate(() => window.tabs.addHomeTab())
    await page.waitForFunction(() => window.tabs.localTabs.length === 5)
    await page.evaluate(() => window.releaseWrite())
    await page.waitForFunction(() => window.saved?.localTabs.length === 5 && window.errors.length === 1)
    assert.match(await page.evaluate(() => String(window.errors[0][1])), /save failed/)
    await page.evaluate(() => {
      window.saved.nextHomeTabNumber = 1
      window.holdRead = true
      window.releaseRead = null
      window.remount()
    })
    await page.waitForFunction(() => window.releaseRead && !window.tabs.hasHydratedMainTabUiState)
    await page.evaluate(() => {
      window.tabs.addHomeTab()
      window.tabs.addHomeTab()
      window.requestShortcut()
      window.requestShortcut()
    })
    await page.waitForTimeout(100)
    await page.evaluate(() => window.releaseRead())
    await page.waitForFunction(() => window.tabs.hasHydratedMainTabUiState)
    await page.waitForTimeout(100)
    const restored = await page.evaluate(() => ({ tabs: window.tabs.localTabs, active: window.tabs.activeLocalTabId }))
    assert.equal(restored.tabs.length, 9, 'new tabs requested while restoring must survive')
    assert.equal(new Set(restored.tabs.map((tab) => tab.id)).size, 9, 'restored and new tab IDs must be unique')
    assert.equal(restored.active, restored.tabs.at(-1).id, 'the last requested tab becomes active')
    await page.waitForFunction(() => window.saved?.localTabs.length === 9)
    await page.evaluate(() => {
      window.saved.nextHomeTabNumber = Number.MAX_SAFE_INTEGER
      window.holdRead = true
      window.releaseRead = null
      window.remount()
    })
    await page.waitForFunction(() => window.releaseRead && !window.tabs.hasHydratedMainTabUiState)
    await page.evaluate(() => {
      window.tabs.addHomeTab()
      window.tabs.addHomeTab()
      window.releaseRead()
    })
    await page.waitForFunction(() => window.tabs.localTabs.length === 11)
    assert.equal(
      await page.evaluate(() => new Set(window.tabs.localTabs.map((tab) => tab.id)).size),
      11,
      'large stored counters do not collide or loop'
    )
    await page.waitForFunction(() => window.saved?.localTabs.length === 11)
    await page.evaluate(() => {
      window.holdRead = true
      window.failRead = true
      window.releaseRead = null
      window.remount()
    })
    await page.waitForFunction(() => window.releaseRead && !window.tabs.hasHydratedMainTabUiState)
    await page.evaluate(() => {
      window.tabs.addHomeTab()
      window.tabs.addHomeTab()
      window.requestShortcut()
      window.releaseRead()
    })
    await page.waitForFunction(() => window.tabs.hasHydratedMainTabUiState && window.tabs.localTabs.length === 4)
    assert.deepEqual(
      await page.evaluate(() => window.tabs.localTabs.map((tab) => tab.id)),
      ['home-1', 'home-2', 'home-3', 'home-4'],
      'read failure preserves queued tabs'
    )
    await page.evaluate(() => {
      window.requestShortcut()
      window.requestShortcut()
    })
    await page.waitForFunction(() => window.tabs.localTabs.length === 6)
    assert.equal(
      await page.evaluate(() => new Set(window.tabs.localTabs.map((tab) => tab.id)).size),
      6,
      'batched shortcuts create unique tabs after hydration'
    )
    assert.deepEqual(errors, [])
    console.log('Passed: tab state ordering and requests during restoration.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
