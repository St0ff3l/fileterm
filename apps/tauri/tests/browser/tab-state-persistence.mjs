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
window.writes=[];window.saved=null;window.holdWrite=true;window.failWrite=false;window.errors=[]
const api={platform:'web',getUiStateItem:async()=>window.saved && JSON.stringify(window.saved),
 setUiStateItem:async(key,value)=>{window.writes.push(JSON.parse(value));const fail=window.failWrite;window.failWrite=false;if(window.holdWrite){window.holdWrite=false;await new Promise(resolve=>window.releaseWrite=resolve)}if(fail)throw new Error('save failed');window.saved=JSON.parse(value)},
 writeDiagnosticLog:async()=>{}}
const noop=()=>{}
function App(){
 const tabs=useWorkspaceTabs({desktopApi:api,workspace:emptyState,isMainWorkspaceWindow:true,hasLoadedInitialSnapshot:true,
 locale:'enUS',transferSidebarCollapsedByDefault:false,isBusy:false,newTabRequestVersion:0,splitPaneRequest:null,paneFocusRequest:null,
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
    assert.deepEqual(errors, [])
    console.log('Passed: tab state persistence preserves write order.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
