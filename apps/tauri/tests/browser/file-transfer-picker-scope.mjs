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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-picker-scope-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useFileOperationsTransfers} from './apps/tauri/src/renderer/hooks/file-operations-transfers'
window.calls=[]; window.errors=[]
const api={isDesktop:true,onTransferUpdate:()=>()=>{},
 selectLocalFiles:()=>new Promise((resolve,reject)=>{window.resolvePicker=resolve;window.rejectPicker=reject}),
 selectLocalDirectory:()=>new Promise((resolve,reject)=>{window.resolvePicker=resolve;window.rejectPicker=reject}),
 uploadFile:async(...args)=>{window.calls.push(['upload',...args]);return {}},
 downloadRemotePath:async(...args)=>{window.calls.push(['download',...args]);return {}}}
function App(){
 const [scope,setScope]=React.useState({tab:'tab-a',revision:'one',remotePath:'/remote',fileAccessMode:'user',connected:true,files:[{path:'/remote/a',name:'a',type:'file',size:'1',modified:'now'}]})
 window.setScope=patch=>setScope(current=>({...current,...patch})); window.scope=scope
 const noop=()=>{}
 const handlers=useFileOperationsTransfers({desktopApi:api,isMainWorkspaceWindow:true,workspace:{tabs:[]},
  activeTab:{id:scope.tab},activeSession:{profileId:'profile',aiSessionRevision:scope.revision,connected:scope.connected,remotePath:scope.remotePath,fileAccessMode:scope.fileAccessMode,remoteFiles:scope.files},
  localPath:'/local',localItems:[],onApplySnapshot:noop,onBusyChange:noop,onStatusMessage:message=>window.errors.push(message),
  reportStatusError:(_,error)=>window.errors.push(String(error)),ensureActiveRemoteSessionConnected:()=>scope.connected,
  nativeDropScopeRef:React.useRef({scopeRevision:0,startedRevision:null,remoteTargetAt:0}),nativeDropConsumedAtRef:React.useRef(0)},
  {openLocalDirectory:async()=>{},openRemoteDirectory:async()=>{},refreshCurrentPane:async()=>{}})
 window.upload=()=>handlers.handleChooseUploadFiles()
 window.download=()=>handlers.handleDownloadFiles([{path:'/remote/a',name:'a',type:'file',size:'1',modified:'now'}],null)
 return <output>{JSON.stringify(scope)}</output>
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
    const page = await browser.newPage()
    page.setDefaultTimeout(5000)
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.locator('output').waitFor()
    await page.evaluate(() => window.upload())
    await page.waitForFunction(() => typeof window.resolvePicker === 'function')
    await page.evaluate(() => window.setScope({ revision: 'two' }))
    await page.waitForFunction(() => window.scope.revision === 'two')
    await page.evaluate(() => window.resolvePicker(['/local/a']))
    await page.waitForTimeout(100)
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'reconnect while choosing upload cancels it')
    await page.evaluate(() => {
      window.resolvePicker = null
      window.download()
    })
    await page.waitForFunction(() => typeof window.resolvePicker === 'function')
    await page.evaluate(() => window.setScope({ tab: 'tab-b' }))
    await page.waitForFunction(() => window.scope.tab === 'tab-b')
    await page.evaluate(() => window.resolvePicker('/chosen'))
    await page.waitForTimeout(100)
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'tab switch while choosing download cancels it')
    const choose = async (kind, changes, result) => {
      await page.evaluate((action) => {
        window.resolvePicker = null
        window[action]()
      }, kind)
      await page.waitForFunction(() => typeof window.resolvePicker === 'function')
      for (const change of changes) {
        await page.evaluate((patch) => window.setScope(patch), change)
        await page.waitForFunction(
          (patch) =>
            Object.entries(patch).every(([key, value]) => JSON.stringify(window.scope[key]) === JSON.stringify(value)),
          change
        )
      }
      await page.evaluate((choice) => window.resolvePicker(choice), result)
      await page.waitForTimeout(100)
      return page.evaluate(() => window.calls.splice(0))
    }
    assert.deepEqual(
      await choose('upload', [{ remotePath: '/other' }, { remotePath: '/remote' }], ['/local/a']),
      [],
      'directory reuse cancels upload'
    )
    assert.deepEqual(
      await choose('upload', [{ fileAccessMode: 'root' }, { fileAccessMode: 'user' }], ['/local/a']),
      [],
      'access mode reuse cancels upload'
    )
    const oldFiles = await page.evaluate(() => window.scope.files)
    const changedFiles = [...oldFiles, { path: '/remote/b', name: 'b', type: 'file', size: '2', modified: 'now' }]
    assert.deepEqual(
      await choose('download', [{ files: changedFiles }, { files: oldFiles }], '/chosen'),
      [],
      'changed listing cancels download'
    )
    assert.deepEqual(
      await choose('upload', [{ files: oldFiles.map((item) => ({ ...item })) }], ['/local/a']),
      [['upload', 'tab-b', '/local/a', '/remote']],
      'equal refresh preserves upload'
    )
    assert.deepEqual(
      await choose('download', [], '/chosen'),
      [['download', 'tab-b', '/remote/a', 'file', '/chosen', { conflictPolicy: 'skip' }]],
      'unchanged scope downloads normally'
    )
    assert.deepEqual(await choose('upload', [], []), [], 'cancelled picker does not upload')
    await page.evaluate(() => {
      window.resolvePicker = null
      window.upload()
    })
    await page.waitForFunction(() => typeof window.resolvePicker === 'function')
    await page.evaluate(() => window.rejectPicker(new Error('picker unavailable')))
    await page.waitForFunction(() => window.errors.length === 1)
    assert.match(await page.evaluate(() => window.errors.pop()), /picker unavailable/)
    await page.evaluate(() => {
      window.resolvePicker = null
      window.download()
    })
    await page.waitForFunction(() => typeof window.resolvePicker === 'function')
    await page.evaluate(() => window.setScope({ revision: 'three' }))
    await page.waitForFunction(() => window.scope.revision === 'three')
    await page.evaluate(() => window.rejectPicker(new Error('stale picker error')))
    await page.waitForTimeout(100)
    assert.deepEqual(await page.evaluate(() => window.errors), [])
    assert.deepEqual(errors, [])
    console.log('Passed: delayed upload and download pickers respect file session scope.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
