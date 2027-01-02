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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-key-folders-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))

try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { SshKeyManagerPage } from './apps/tauri/src/renderer/features/ssh-keys/ssh-key-manager-page'
import { setLocale } from './apps/tauri/src/renderer/i18n'
import data from './apps/gpui/src/visual/key_regions.json'
import './apps/tauri/src/renderer/styles/index.css'
setLocale(new URLSearchParams(location.search).get('locale'))
let raw=JSON.stringify({...data.state,extension:{keep:true}})
window.remoteChange=()=>{const state=JSON.parse(raw);state.folders.push({id:'external',name:'External'});state.assignments.k0='external';raw=JSON.stringify(state)}
window.remoteRename=()=>{const state=JSON.parse(raw);state.folders.find(folder=>folder.id==='external').name='Renamed';raw=JSON.stringify(state)}
window.remoteBump=()=>{const state=JSON.parse(raw);state.extension.version=2;raw=JSON.stringify(state)}
window.currentState=()=>JSON.parse(raw)
window.fileterm={
  listSshKeys:async()=>data.keys,
  onSshKeysChanged:()=>()=>{},
  updateSshKeyNote:async(id,note)=>({...data.keys.find(key=>key.id===id),note}),
  getUiStateItem:async()=>raw,
  compareAndSetUiStateItem:async(_key,expected,value)=>{if(expected!==raw)return false;raw=value;return true}
}
createRoot(document.getElementById('root')).render(<SshKeyManagerPage/>)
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
    for (const locale of ['zhCN', 'enUS']) {
      const page = await browser.newPage({ viewport: { width: 1040, height: 680 } })
      page.setDefaultTimeout(5000)
      await page.route('https://fixture.test/**', (route) =>
        route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
      )
      await page.goto(`https://fixture.test/?locale=${locale}`)
      await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
      await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
      await page.locator('.ssh-key-folder-row[data-fileterm-sort-id="demo"]').click({ button: 'right' })
      await page
        .locator('.context-menu')
        .getByText(locale === 'zhCN' ? '删除文件夹' : 'Delete folder', { exact: true })
        .click()
      const dialog = page.locator('.confirm-action-dialog')
      assert.match(await dialog.innerText(), locale === 'zhCN' ? /密钥将移回全部密钥/ : /keys will return to All keys/)
      await page.evaluate(() => globalThis.remoteChange())
      await dialog.locator('.confirm-action-dialog__button--danger').click()
      await dialog.getByRole('alert').waitFor()
      assert.match(await dialog.innerText(), locale === 'zhCN' ? /文件夹已变化/ : /Folders changed/)
      let state = await page.evaluate(() => globalThis.currentState())
      assert.equal(state.folders.length, 2, 'a stale deletion must preserve both folders')
      assert.equal(state.assignments.k2, 'demo')
      await dialog.locator('.confirm-action-dialog__button--danger').click()
      await dialog.waitFor({ state: 'detached' })
      state = await page.evaluate(() => globalThis.currentState())
      assert.deepEqual(
        state.folders.map(({ id }) => id),
        ['external']
      )
      assert.equal(state.assignments.k0, 'external')
      assert.equal(state.assignments.k2, undefined)
      assert.deepEqual(state.extension, { keep: true })
      await page.locator('.ssh-key-folder-row[data-fileterm-sort-id="external"]').click({ button: 'right' })
      await page
        .locator('.context-menu')
        .getByText(locale === 'zhCN' ? '删除文件夹' : 'Delete folder', { exact: true })
        .click()
      await page.evaluate(() => globalThis.remoteRename())
      await dialog.locator('.confirm-action-dialog__button--danger').click()
      await dialog.getByRole('alert').waitFor()
      await dialog.locator('.confirm-action-dialog__button--danger').click()
      assert.equal((await page.evaluate(() => globalThis.currentState())).folders[0].name, 'Renamed')
      assert.equal(await dialog.isVisible(), true, 'a renamed target must be reviewed again')
      await page.keyboard.press('Escape')
      await dialog.waitFor({ state: 'detached' })
      await page.locator('.ssh-key-folder-row[data-fileterm-sort-id="external"]').click()
      await page.locator('.ssh-key-manager-row[data-fileterm-sort-id="k0"]').click({ button: 'right' })
      await page
        .locator('.context-menu')
        .getByText(locale === 'zhCN' ? '修改备注' : 'Edit note', { exact: true })
        .click()
      const noteDialog = page.locator('.ssh-key-import-dialog')
      const note = noteDialog.locator('input').first()
      await note.fill('changed note')
      await page.evaluate(() => globalThis.remoteBump())
      await noteDialog.locator('.confirm-action-dialog__button--primary').click()
      await noteDialog.getByRole('alert').waitFor()
      assert.match(await noteDialog.innerText(), locale === 'zhCN' ? /备注已保存/ : /note was saved/)
      assert.equal(await note.inputValue(), 'changed note', 'a conflict preserves the draft')
      await noteDialog.locator('.confirm-action-dialog__button--primary').click()
      await noteDialog.waitFor({ state: 'detached' })
      assert.equal((await page.evaluate(() => globalThis.currentState())).extension.version, 2)
      await page.close()
    }
    console.log('key folder conflict and retry passed in Chinese and English')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
