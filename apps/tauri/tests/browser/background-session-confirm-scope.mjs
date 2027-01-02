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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-background-scope-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react';import {createRoot} from 'react-dom/client'
import {BackgroundSessionsPage} from './apps/tauri/src/renderer/features/workspace/background-sessions-page'
import {setLocale} from './apps/tauri/src/renderer/i18n'
setLocale('enUS');window.calls=[]
function App(){
 const [tabs,setTabs]=React.useState([{id:'t',profileId:'p',title:'Test',sessionType:'ssh',status:'connected',isBackground:true}]);window.setTabs=setTabs;window.tabs=tabs
 const [revision,setRevision]=React.useState('one');window.setRevision=setRevision;window.revision=revision
 const session={profileId:'p',connected:true,aiSessionRevision:revision,sshConnectionId:revision,remotePath:'/',remoteFiles:[]}
 return <BackgroundSessionsPage profiles={[]} tabs={tabs} sessions={{t:session}} onAttach={()=>{}} onReconnect={()=>{}} onClose={id=>window.calls.push(id)}/>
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
    page.on('pageerror', (e) => errors.push(e.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.getByRole('button', { name: 'Close session: Test', exact: true }).click()
    await page.getByRole('dialog').waitFor()
    await page.evaluate(() => window.setTabs([]))
    await page.waitForFunction(() => window.tabs.length === 0)
    await page.getByRole('dialog').getByRole('button', { name: 'Close session' }).click()
    assert.deepEqual(
      await page.evaluate(() => window.calls),
      [],
      'foreground or missing session must not be closed by stale confirmation'
    )
    const restore = () =>
      page.evaluate(() =>
        window.setTabs([
          { id: 't', profileId: 'p', title: 'Test', sessionType: 'ssh', status: 'connected', isBackground: true }
        ])
      )
    const open = () => page.getByRole('button', { name: 'Close session: Test', exact: true }).click()
    const confirm = () => page.getByRole('dialog').getByRole('button', { name: 'Close session' }).click()
    await restore()
    await open()
    await page.evaluate(() => window.setRevision('two'))
    await page.waitForFunction(() => window.revision === 'two')
    await confirm()
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'a replacement session must not be closed')
    await open()
    await page.evaluate(() => window.setTabs(window.tabs.map((tab) => ({ ...tab, isBackground: false }))))
    await page.waitForFunction(() => window.tabs[0].isBackground === false)
    await confirm()
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'a foreground session must not be closed')
    await restore()
    await open()
    await confirm()
    assert.deepEqual(await page.evaluate(() => window.calls), ['t'], 'an unchanged background session closes')
    assert.deepEqual(errors, [])
    console.log('Passed: stale background-session confirmation is ignored.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
