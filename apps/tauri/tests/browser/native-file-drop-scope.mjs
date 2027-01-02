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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-native-drop-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useFileOperations} from './apps/tauri/src/renderer/hooks/use-file-operations'
window.calls=[];window.status=[];window.consumed=0
const api={isDesktop:true,onTransferUpdate:()=>()=>{},listLocalDirectory:async()=>({path:'/local',items:[]}),
 uploadFile:async(...args)=>{window.calls.push(args);return {tabs:[]}}}
window.fileterm=api
const noop=()=>{}
function App(){
 const [scope,setScope]=React.useState({tab:'tab-a',revision:'one',remotePath:'/remote',fileAccessMode:'user',connected:true})
 const [localPath,setLocalPath]=React.useState('/local');const [localItems,setLocalItems]=React.useState([]);const [,setLoading]=React.useState(false)
 window.scope=scope;window.setScope=patch=>setScope(current=>({...current,...patch}))
 const activeTab={id:scope.tab,profileId:'profile',sessionType:'ssh'}
 const handlers=useFileOperations({desktopApi:api,isMainWorkspaceWindow:true,workspace:{tabs:[activeTab]},activeTab,
 activeSession:{profileId:'profile',aiSessionRevision:scope.revision,connected:scope.connected,remotePath:scope.remotePath,fileAccessMode:scope.fileAccessMode,remoteFiles:[]},activeProfile:null,
 locale:'enUS',localPath,localItems,setLocalPath,setLocalItems,setIsLocalDirectoryLoading:setLoading,onApplySnapshot:noop,onBusyChange:noop,
 onStatusMessage:message=>window.status.push(message),formatError:(_,error)=>String(error),openLocalFile:noop,openRemoteFile:noop})
 window.domDrop=()=>handlers.handleDropUpload({preventDefault:noop,dataTransfer:{files:[{path:'/local/file.txt'}],items:[]}},scope.remotePath)
 return <><div className="local-pane" data-file-drop-pane="local" data-file-drop-current-path="/local" style={{position:'absolute',left:0,top:0,width:200,height:200}}/>
 <div className="remote-pane" data-file-drop-pane="remote" data-file-drop-current-path={scope.remotePath} style={{position:'absolute',left:200,top:0,width:200,height:200}}/>
 <output>{JSON.stringify(scope)}</output></>
}
window.over=(x,y,paths=[])=>window.dispatchEvent(new CustomEvent('fileterm:tauri-native-drag-over',{detail:{paths,position:{x:x*devicePixelRatio,y:y*devicePixelRatio}}}))
window.leave=()=>window.dispatchEvent(new Event('fileterm:tauri-native-drag-leave'))
window.drop=(x,y)=>window.dispatchEvent(new CustomEvent('fileterm:tauri-native-drop',{detail:{paths:['/local/file.txt'],position:{x:x*devicePixelRatio,y:y*devicePixelRatio},consume:()=>window.consumed++}}))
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
    for (const deviceScaleFactor of [1, 2]) {
      const page = await browser.newPage({ deviceScaleFactor })
      page.setDefaultTimeout(5000)
      const errors = []
      page.on('pageerror', (error) => errors.push(error.message))
      await page.route('https://fixture.test/**', (route) =>
        route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
      )
      await page.goto('https://fixture.test/')
      await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
      await page.waitForFunction(() => window.scope && document.querySelector('.remote-pane'))
      await page.waitForTimeout(50)
      await page.evaluate(() => {
        window.over(250, 100, ['/local/file.txt'])
        window.over(100, 100)
        window.drop(100, 100)
      })
      await page.waitForTimeout(100)
      assert.deepEqual(
        await page.evaluate(() => window.calls),
        [],
        'drop on local pane after remote hover must not upload'
      )
      await page.evaluate(() => {
        window.over(250, 100, ['/local/file.txt'])
        window.drop(600, 300)
      })
      await page.waitForTimeout(50)
      assert.deepEqual(await page.evaluate(() => window.calls), [], 'drop outside remote pane must not upload')
      await page.evaluate(() => {
        window.over(250, 100, ['/local/file.txt'])
        window.drop(250, 100)
        void window.domDrop()
      })
      await page.waitForFunction(() => window.calls.length === 1)
      await page.waitForTimeout(50)
      assert.deepEqual(
        await page.evaluate(() => window.calls.splice(0)),
        [['tab-a', '/local/file.txt', '/remote']],
        'native and DOM drop submit only once'
      )
      await page.evaluate(() => {
        window.over(250, 100, ['/local/file.txt'])
        window.setScope({ revision: 'two' })
      })
      await page.waitForFunction(() => window.scope.revision === 'two')
      await page.evaluate(() => {
        window.drop(250, 100)
        void window.domDrop()
      })
      await page.waitForTimeout(50)
      assert.deepEqual(await page.evaluate(() => window.calls), [], 'reconnect cancels native and DOM fallback')
      await page.evaluate(() => {
        window.over(250, 100, ['/local/file.txt'])
        window.setScope({ remotePath: '/other' })
      })
      await page.waitForFunction(() => window.scope.remotePath === '/other')
      await page.evaluate(() => window.setScope({ remotePath: '/remote' }))
      await page.waitForFunction(() => window.scope.remotePath === '/remote')
      await page.evaluate(() => window.drop(250, 100))
      await page.waitForTimeout(50)
      assert.deepEqual(await page.evaluate(() => window.calls), [], 'returning to the same path still cancels old drag')
      await page.evaluate(() => {
        window.over(250, 100, ['/local/file.txt'])
        window.leave()
        window.over(250, 100, ['/local/file.txt'])
        window.drop(250, 100)
      })
      await page.waitForFunction(() => window.calls.length === 1)
      assert.deepEqual(
        await page.evaluate(() => window.calls.splice(0)),
        [['tab-a', '/local/file.txt', '/remote']],
        'new drag after leave works'
      )
      assert.deepEqual(errors, [])
      await page.close()
    }
    console.log('Passed: native drop target, scope, cancellation, duplicate suppression and simulated DPI.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
