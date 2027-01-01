// Run with ESBUILD_MODULE_PATH and PLAYWRIGHT_MODULE_PATH when tools are not installed locally.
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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-command-delivery-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {flushSync} from 'react-dom'
import {CommandCenter} from './apps/tauri/src/renderer/features/commands/command-center'
import './apps/tauri/src/renderer/styles/index.css'
const root = createRoot(document.getElementById('root'))
window.executions = []
window.fileterm = {getTerminalCommandHistory: async () => [], getCommandSendPreferences:async () => ({sendScope:'current',selectedTabIds:[],rememberSelection:false}),setCommandSendPreferences:async () => {}}
window.renderCenter = (command) => flushSync(() => root.render(<CommandCenter key={command}
 activeTab={{id:'tab',profileId:'profile',sessionType:'ssh',status:'connected',title:'Server'}}
 commandFolders={[]} commandTemplates={[{id:'template',name:'Example',command}]} isBusy={false}
 sendTargets={[{tabId:'tab',index:1,title:'Server',label:'Server',isCurrent:true}]}
 onExecute={(...args)=>window.executions.push(args)} onSendTerminalCommand={async()=>{}} onSaveTemporaryCommand={()=>true} onUpdateCommand={()=>true} paneWidth={600} onPaneWidthChange={()=>{}} />))
`
  },
  bundle: true,
  outfile: join(directory, 'bundle.js'),
  jsx: 'automatic',
  loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
  logLevel: 'silent'
})
const browser = await chromium.launch({ headless: true, channel: process.env.PLAYWRIGHT_CHANNEL })
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  page.setDefaultTimeout(5000)
  page.on('pageerror', (error) => console.error(error))
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const template = 'echo [p#3] [p#1] [p#1000000000] [p#3]'
  await page.evaluate((command) => window.renderCenter(command), template)
  const fields = page.locator('.command-param-chip input')
  await fields.nth(0).fill('one')
  await fields.nth(1).fill('$three [p#1]')
  await fields.nth(2).fill('big')
  await page.locator('.command-template-pane-head .command-pane-actions button.primary-button').click()
  const request = await page.evaluate(() => window.executions[0])
  assert.deepEqual(
    request[2].parameterValues,
    { 1: 'one', 3: '$three [p#1]', 1000000000: 'big' },
    'sparse parameter IDs must survive dispatch'
  )
  assert.deepEqual(request[1], ['one', '$three [p#1]', 'big'], 'legacy positional arguments remain available')
  assert.equal(request[2].expectedTemplate, template)
  await page.locator('.command-template-pane-head .command-pane-edit-actions button').first().click()
  assert.equal(
    await page.locator('.command-template-pane-head .command-pane-actions button.primary-button').isDisabled(),
    true,
    'editing must block sends'
  )
  await page.evaluate(() => window.renderCenter('[p#3]'))
  assert.equal(
    await page.locator('.command-template-pane-head .command-pane-actions button.primary-button').isDisabled(),
    true,
    'resolved empty command must not send'
  )
  console.log('command template delivery passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
