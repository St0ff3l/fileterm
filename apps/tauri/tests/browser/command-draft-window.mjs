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
import {WebWindowOverlayHost} from './apps/tauri/src/renderer/features/layout/web-window-overlay-host'
import {AppStandaloneWindows} from './apps/tauri/src/renderer/features/layout/app-standalone-windows'
import {dispatchAppEvent,APP_EVENT} from './apps/tauri/src/renderer/lib/app-events'
import {setLocale} from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
setLocale('enUS')
window.saved=[]
window.fileterm={getTerminalCommandHistory:async()=>[],getCommandSendPreferences:async()=>({sendScope:'current',selectedTabIds:[],rememberSelection:false}),setCommandSendPreferences:async()=>{}}
const model={route:{},shell:{workspace:{commandTemplates:[],commandFolders:[]},isBusy:false},workspace:{},data:{saveCommandTemplate:async(id,input)=>{window.saved.push({id,input});return true}}}
const root=createRoot(document.getElementById('root'))
window.showCenter=()=>root.render(<><CommandCenter activeTab={{id:'tab',profileId:'profile',sessionType:'ssh',status:'connected',title:'Server'}} commandFolders={[]} commandTemplates={[]} isBusy={false} sendTargets={[]} onExecute={()=>{}} onSendTerminalCommand={async()=>{}} onSaveTemporaryCommand={(command,appendCarriageReturn)=>dispatchAppEvent(APP_EVENT.webOpenWindow,{kind:'command-form',mode:'create',command,appendCarriageReturn})} onUpdateCommand={()=>true} paneWidth={600} onPaneWidthChange={()=>{}}/><WebWindowOverlayHost model={model}/></>)
window.openLegacy=()=>dispatchAppEvent(APP_EVENT.webOpenWindow,{kind:'command-form',mode:'create',command:'pwd'})
window.showStandalone=(append)=>root.render(<AppStandaloneWindows model={{...model,route:{isCommandFormWindow:true,formWindowMode:'create',formWindowCommand:"printf 'a&b=中'",formWindowAppendCarriageReturn:append},isWindowsDesktop:false}}/>)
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
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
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
  console.log('command draft window preserves carriage return')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
