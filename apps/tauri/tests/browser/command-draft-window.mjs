// Run with ESBUILD_MODULE_PATH and PLAYWRIGHT_MODULE_PATH when tools are not installed locally.
/* global document, window */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-command-draft-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  plugins: [
    {
      name: 'synthetic-file-icon',
      setup(api) {
        api.onResolve({ filter: /^\.\/file-icon$/ }, () => ({ path: 'file-icon', namespace: 'fixture' }))
        api.onLoad({ filter: /.*/, namespace: 'fixture' }, () => ({
          contents: 'export function FileIcon(){return null}',
          loader: 'tsx'
        }))
        api.onResolve({ filter: /\?worker$/ }, () => ({ path: 'worker', namespace: 'worker-fixture' }))
        api.onLoad({ filter: /.*/, namespace: 'worker-fixture' }, () => ({
          contents: 'export default class Worker {}',
          loader: 'js'
        }))
      }
    }
  ],
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {CommandCenter} from './apps/tauri/src/renderer/features/commands/command-center'
import {CommandManagerModal} from './apps/tauri/src/renderer/features/commands/command-manager-modal'
import {WebWindowOverlayHost} from './apps/tauri/src/renderer/features/layout/web-window-overlay-host'
import {AppStandaloneWindows} from './apps/tauri/src/renderer/features/layout/app-standalone-windows'
import {dispatchAppEvent,APP_EVENT} from './apps/tauri/src/renderer/lib/app-events'
import {setLocale} from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
setLocale('enUS')
window.saved=[]
window.fileterm={getTerminalCommandHistory:async()=>[],getCommandSendPreferences:async()=>({sendScope:'current',selectedTabIds:[],rememberSelection:false}),setCommandSendPreferences:async()=>{}}
const model={route:{},shell:{workspace:{commandTemplates:[],commandFolders:[]},hasLoadedInitialSnapshot:true,isBusy:false},workspace:{},data:{saveCommandTemplate:async(id,input)=>{window.saved.push({id,input});return true}}}
const root=createRoot(document.getElementById('root'))
window.showCenter=()=>root.render(<><CommandCenter activeTab={{id:'tab',profileId:'profile',sessionType:'ssh',status:'connected',title:'Server'}} commandFolders={[]} commandTemplates={[]} isBusy={false} sendTargets={[]} onExecute={()=>{}} onSendTerminalCommand={async()=>{}} onSaveTemporaryCommand={(command,appendCarriageReturn)=>dispatchAppEvent(APP_EVENT.webOpenWindow,{kind:'command-form',mode:'create',command,appendCarriageReturn})} onUpdateCommand={()=>true} paneWidth={600} onPaneWidthChange={()=>{}}/><WebWindowOverlayHost model={model}/></>)
window.openLegacy=()=>dispatchAppEvent(APP_EVENT.webOpenWindow,{kind:'command-form',mode:'create',command:'pwd'})
window.showStandalone=(append)=>root.render(<AppStandaloneWindows model={{...model,route:{isCommandFormWindow:true,formWindowMode:'create',formWindowCommand:"printf 'a&b=中'",formWindowAppendCarriageReturn:append},isWindowsDesktop:false}}/>)
const original={id:'cmd',type:'command-template',name:'Example',command:'echo original',order:1,appendCarriageReturn:true}
window.calls=[]
window.deferred=false
function EditHarness(){
 const [templates,setTemplates]=React.useState([original])
 window.changeTemplate=(value)=>setTemplates(value===null?[]:[{...original,command:value}])
 const state={...model,shell:{...model.shell,workspace:{commandTemplates:templates,commandFolders:[]}},data:{saveCommandTemplate:async(id,input,expected)=>{window.calls.push({id,input,expected});if(window.deferred)return new Promise(resolve=>{window.resolveSave=resolve});return false}}}
 return <><div id="host-ready"/><WebWindowOverlayHost model={state}/></>
}
window.showEditHarness=()=>root.render(<EditHarness/>)
window.openEdit=()=>dispatchAppEvent(APP_EVENT.webOpenWindow,{kind:'command-form',mode:'edit',commandId:'cmd'})
window.openCreate=()=>dispatchAppEvent(APP_EVENT.webOpenWindow,{kind:'command-form',mode:'create',command:'new'})
function NativeEditHarness(){
 const [templates,setTemplates]=React.useState([])
 const [loaded,setLoaded]=React.useState(false)
 window.loadNative=()=>{setTemplates([original]);setLoaded(true)}
 window.changeNative=()=>setTemplates([{...original,command:'native changed'}])
 const state={...model,route:{isCommandFormWindow:true,formWindowMode:'edit',formWindowCommandId:'cmd'},shell:{...model.shell,hasLoadedInitialSnapshot:loaded,workspace:{commandTemplates:templates,commandFolders:[]},closeCurrentWindow:()=>{}},data:{saveCommandTemplate:async(id,input,expected)=>{window.calls.push({id,input,expected});return false}},isWindowsDesktop:false}
 return <AppStandaloneWindows model={state}/>
}
window.showNativeEdit=()=>root.render(<NativeEditHarness/>)
function ManagerHarness(){
 const [templates,setTemplates]=React.useState([original])
 window.changeManager=()=>setTemplates([{...original,command:'manager changed'}])
 const noop=()=>{}
 return <CommandManagerModal standalone commandFolders={[]} commandTemplates={templates} onClose={noop} onCreateFolder={noop} onDeleteFolder={noop} onUpdateFolder={noop} onUpdateOrder={noop} onCreateCommand={noop} onDeleteCommand={noop} onUpdateCommand={async(id,input,expected)=>{window.calls.push({id,input,expected});return false}}/>
}
window.showManager=()=>{window.fileterm=undefined;root.render(<ManagerHarness/>)}
`
  },
  bundle: true,
  outfile: join(directory, 'bundle.js'),
  jsx: 'automatic',
  loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl', '.md': 'text' },
  logLevel: 'silent'
})
const browser = await chromium.launch({ headless: true })
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  page.setDefaultTimeout(5000)
  page.on('pageerror', (error) => console.error(error))
  await page.route('https://fixture.test/**', (route) =>
    route.fulfill({
      contentType: 'text/html',
      body: '<html data-theme="fileterm-light"><body><div id="root"></div></body></html>'
    })
  )
  await page.goto('https://fixture.test/')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  await page.evaluate(() => window.showCenter())
  await page.getByRole('button', { name: 'Temporary Editor' }).click()
  await page.locator('.command-temporary-editor textarea').fill("printf 'a&b=中'")
  const append = page.locator('.command-temporary-pane-head input[type=checkbox]')
  await append.focus()
  await page.keyboard.press('Space')
  assert.equal(await append.isChecked(), false)
  await page.getByRole('button', { name: 'Save to Command Manager' }).click()
  const form = page.locator('.web-overlay-frame .command-form-standalone')
  await form.waitFor()
  assert.equal(await form.locator('.command-editor-checkbox-row input').isChecked(), false)
  assert.equal(await form.locator('textarea').inputValue(), "printf 'a&b=中'")
  await form.locator('.command-editor-field input').first().fill('Fixture')
  await form.locator('.command-editor-footer button.primary-button').click()
  await form.waitFor({ state: 'detached' })
  assert.equal((await page.evaluate(() => window.saved[0].input)).appendCarriageReturn, false)
  await page.evaluate(() => window.openLegacy())
  await form.waitFor()
  assert.equal(await form.locator('.command-editor-checkbox-row input').isChecked(), true)
  await page.evaluate(() => window.showStandalone(false))
  const nativeForm = page.locator('.command-form-standalone')
  await nativeForm.waitFor()
  assert.equal(await nativeForm.locator('.command-editor-checkbox-row input').isChecked(), false)
  assert.equal(await nativeForm.locator('textarea').inputValue(), "printf 'a&b=中'")
  await page.evaluate(() => window.showStandalone(true))
  await page.waitForFunction(() => document.querySelector('.command-editor-checkbox-row input')?.checked === true)
  await page.evaluate(() => window.showEditHarness())
  await page.locator('#host-ready').waitFor({ state: 'attached' })
  await page.evaluate(() => window.openEdit())
  await form.waitFor()
  await form.locator('textarea').fill('local draft')
  await page.evaluate(() => window.changeTemplate('changed elsewhere'))
  assert.equal(await form.locator('textarea').inputValue(), 'local draft', 'external changes preserve the form')
  await form.locator('.command-editor-footer button.primary-button').click()
  await form.getByRole('alert').waitFor()
  assert.equal(await form.locator('textarea').inputValue(), 'local draft', 'failed save keeps the draft open')
  assert.equal((await page.evaluate(() => window.calls[0])).expected.command, 'echo original')
  await page.keyboard.press('Escape')
  await form.waitFor({ state: 'detached' })
  await page.evaluate(() => window.changeTemplate(null))
  await page.evaluate(() => window.openEdit())
  const missing = page.locator('.web-overlay-frame [role=alert]')
  await missing.waitFor()
  assert.match(await missing.innerText(), /removed or could not be loaded/)
  assert.equal(
    await page.locator('.web-overlay-frame textarea').count(),
    0,
    'a missing edit target cannot become a new command'
  )
  await page.keyboard.press('Escape')
  await missing.waitFor({ state: 'detached' })
  await page.evaluate(() => {
    window.changeTemplate('echo original')
    window.deferred = true
  })
  await page.evaluate(() => window.openEdit())
  await form.waitFor()
  await form.locator('.command-editor-footer button.primary-button').click()
  await page.waitForFunction(() => typeof window.resolveSave === 'function')
  await page.keyboard.press('Escape')
  assert.equal(await form.count(), 1, 'Escape cannot dismiss a save in progress')
  await page.evaluate(() => window.openCreate())
  await page.waitForFunction(() => document.querySelectorAll('.web-overlay-frame').length === 2)
  await page.evaluate(() => window.resolveSave(true))
  await page.waitForFunction(() => document.querySelectorAll('.web-overlay-frame').length === 1)
  assert.equal(
    await page.locator('.web-overlay-frame textarea').inputValue(),
    'new',
    'a completed background save closes only its own overlay'
  )
  await page.evaluate(() => window.showNativeEdit())
  await page.getByRole('status').waitFor()
  assert.equal(await page.locator('.command-form-standalone textarea').count(), 0, 'native edit waits for initial data')
  await page.evaluate(() => window.loadNative())
  await nativeForm.waitFor()
  await nativeForm.locator('textarea').fill('native draft')
  await page.evaluate(() => window.changeNative())
  assert.equal(await nativeForm.locator('textarea').inputValue(), 'native draft')
  await nativeForm.locator('.command-editor-footer button.primary-button').click()
  await nativeForm.getByRole('alert').waitFor()
  assert.equal((await page.evaluate(() => window.calls.at(-1))).expected.command, 'echo original')
  assert.equal(await nativeForm.locator('textarea').inputValue(), 'native draft')
  await page.evaluate(() => window.showManager())
  const row = page.locator('.manager-row[data-fileterm-sort-id="cmd"]')
  await row.dblclick()
  const managerForm = page.locator('.command-editor-page')
  await managerForm.waitFor()
  await managerForm.locator('textarea').fill('manager draft')
  await page.evaluate(() => window.changeManager())
  assert.equal(await managerForm.locator('textarea').inputValue(), 'manager draft')
  await managerForm.locator('.command-editor-footer button.primary-button').click()
  await managerForm.getByRole('alert').waitFor()
  assert.equal((await page.evaluate(() => window.calls.at(-1))).expected.command, 'echo original')
  assert.equal(await managerForm.locator('textarea').inputValue(), 'manager draft')
  console.log('command draft window preserves carriage return')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
