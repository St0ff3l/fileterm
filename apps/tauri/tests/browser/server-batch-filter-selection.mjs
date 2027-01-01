// Run with ESBUILD_MODULE_PATH and PLAYWRIGHT_MODULE_PATH when tools are not installed locally.
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { readFileSync, mkdtempSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-batch-filter-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { ServerManagementOverview } from './apps/tauri/src/renderer/features/server-management/server-management-overview'
import { setLocale } from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
setLocale('enUS')
window.fileterm={getUiStateItem:async()=>null,setUiStateItem:async()=>{}}
const profiles=[{id:'a',name:'Alpha',type:'ssh',host:'a.example',username:'demo'},{id:'b',name:'Beta',type:'ssh',host:'b.example',username:'demo'}]
const tabs=profiles.map(p=>({id:'tab-'+p.id,profileId:p.id,sessionType:'ssh',status:'connected'}))
const sessions=Object.fromEntries(profiles.map(p=>['tab-'+p.id,{profileId:p.id,connected:true,capabilities:{shellIntegration:true},aiSessionRevision:'1'}]))
const noop=()=>{}
createRoot(document.getElementById('root')).render(<ServerManagementOverview profiles={profiles} folders={[]} commandFolders={[]} commandTemplates={[{id:'cmd',name:'Example',command:'echo demo'}]} maskConnectionAddresses={false} sessions={sessions} workspaceTabs={tabs} selectedFolderId={null} onSelectFolder={noop} onConnectProfile={noop} onDisconnectSession={noop} onActivateSession={noop} onCreateConnection={noop} onEditConnection={noop} onDeleteConnection={noop} onUpdateConnectionOrder={noop}/>)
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
  const page = await browser.newPage({ viewport: { width: 1440, height: 900 } })
  page.setDefaultTimeout(5000)
  page.on('pageerror', (error) => console.error(error))
  await page.route('https://fixture.test/', (route) =>
    route.fulfill({
      contentType: 'text/html',
      body: '<html data-theme="fileterm-light"><body><div id="root"></div></body></html>'
    })
  )
  await page.goto('https://fixture.test/')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  const search = page.locator('.server-dashboard-search input')
  const alpha = page.getByRole('checkbox', { name: 'Select Alpha' })
  const beta = page.getByRole('checkbox', { name: 'Select Beta' })
  await alpha.check()
  await search.fill('Beta')
  assert.equal(await alpha.count(), 0)
  await search.fill('')
  assert.equal(await alpha.isChecked(), true, 'filter alone preserves the hidden selection')
  await search.fill('Beta')
  await beta.check()
  await search.fill('')
  assert.equal(await alpha.isChecked(), false, 'changing visible selection drops hidden selections')
  assert.equal(await beta.isChecked(), true)
  await alpha.check()
  await page
    .locator('.ft-segmented-control__option')
    .filter({ has: page.getByRole('radio', { name: 'List' }) })
    .click()
  await page.locator('.server-management-list-sort').first().click()
  await page.locator('.server-management-list-sort').first().click()
  assert.deepEqual(await page.locator('.server-management-list tbody th').allTextContents(), ['Beta', 'Alpha'])
  await page.getByRole('button', { name: 'Run batch command (2)' }).click()
  assert.deepEqual(await page.locator('.server-command-batch-targets strong').allTextContents(), ['Alpha', 'Beta'])
  console.log('server batch filter selection passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
