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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-manager-delete-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))

try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { ConnectionManagerModal } from './apps/tauri/src/renderer/features/connections/connection-manager-modal'
import { CommandManagerModal } from './apps/tauri/src/renderer/features/commands/command-manager-modal'
import { setLocale } from './apps/tauri/src/renderer/i18n'
import data from './apps/gpui/src/visual/manager_regions.json'
import './apps/tauri/src/renderer/styles/index.css'
setLocale(new URLSearchParams(location.search).get('locale'))
window.fileterm={getUiStateItem:async()=>null,setUiStateItem:async()=>{}}
const noop=()=>{}
const common={standalone:true,onClose:noop,onCreateFolder:noop,onDeleteFolder:noop,onUpdateFolder:noop,onUpdateOrder:noop}
const command=new URLSearchParams(location.search).get('manager')==='command'
createRoot(document.getElementById('root')).render(command
  ? <CommandManagerModal {...common} commandFolders={data.commandFolders} commandTemplates={data.commandTemplates} onCreateCommand={noop} onUpdateCommand={noop} onDeleteCommand={noop}/>
  : <ConnectionManagerModal {...common} profiles={data.profiles} folders={data.folders} onCreate={noop} onDeleteProfile={noop} onEditProfile={noop} onOpenProfile={noop}/>)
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
      for (const manager of ['connection', 'command']) {
        const page = await browser.newPage({ viewport: { width: 1040, height: 680 } })
        page.setDefaultTimeout(5000)
        await page.route('https://fixture.test/**', (route) =>
          route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
        )
        await page.goto(`https://fixture.test/?locale=${locale}&manager=${manager}`)
        await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
        await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
        const folder = manager === 'connection' ? 'operations' : 'ops'
        const item = manager === 'connection' ? 'production' : 'restart'
        const deleteLabel = locale === 'zhCN' ? '删除' : 'Delete'
        const dialog = page.locator('.confirm-action-dialog')
        await page
          .locator(`.connection-manager-sidebar-item[data-fileterm-sort-id="${folder}"]`)
          .click({ button: 'right' })
        await page.locator('.context-menu').getByText(deleteLabel, { exact: true }).click()
        const folderText = await dialog.innerText()
        assert.match(folderText, locale === 'zhCN' ? /子文件夹将移至上一级/ : /subfolders will move up one level/)
        assert.match(
          folderText,
          manager === 'connection'
            ? locale === 'zhCN'
              ? /连接/
              : /Connections/
            : locale === 'zhCN'
              ? /命令/
              : /Commands/
        )
        await page.keyboard.press('Escape')
        await dialog.waitFor({ state: 'detached' })
        await page.locator(`.manager-row[data-fileterm-sort-id="${folder}"]`).click()
        await page.locator(`.manager-row[data-fileterm-sort-id="${item}"]`).click({ button: 'right' })
        await page.locator('.context-menu').getByText(deleteLabel, { exact: true }).click()
        const itemText = await dialog.innerText()
        assert.doesNotMatch(itemText, /文件夹|folder/i, 'ordinary items do not claim folder deletion')
        await page.close()
      }
    }
    console.log('manager deletion confirmations passed in Chinese and English')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
