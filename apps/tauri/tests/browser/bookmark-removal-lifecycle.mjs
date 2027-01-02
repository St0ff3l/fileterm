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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-bookmark-'))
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
      }
    }
  ],
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import { createRoot } from 'react-dom/client'
import { PathBookmarksButton } from './apps/tauri/src/renderer/features/files/path-bookmarks-button'
import { PathBookmarkProvider } from './apps/tauri/src/renderer/features/files/path-bookmark-provider'
import { setLocale } from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
setLocale('enUS')
window.requests = []
window.defaultRequests = []
window.fileterm = {
 getPathBookmarks: async () => [{id:'id',scope:'remote:profile',name:'draft',path:'/foo/draft',type:'file'}],
 updatePathBookmark: (...args) => new Promise((resolve,reject) => window.requests.push({args,resolve,reject})),
 setProfileDefaultDirectory: (...args) => new Promise((resolve,reject) => window.defaultRequests.push({args,resolve,reject}))
}
createRoot(document.getElementById('root')).render(<PathBookmarkProvider profileId="profile"><PathBookmarksButton scope="remote:profile" path="/foo" onOpen={() => {}} /></PathBookmarkProvider>)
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
  const page = await browser.newPage()
  page.on('pageerror', (error) => console.error(error))
  page.setDefaultTimeout(5000)
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  await page.locator('.path-bookmarks-trigger').click()
  await page.locator('.path-bookmarks-row').waitFor()
  await page.locator('.path-bookmarks-delete-btn').click()
  const confirm = page.locator('.confirm-action-dialog')
  await confirm.locator('.confirm-action-dialog__button--danger').click()
  await page.waitForFunction(() => window.requests.length === 1)
  assert.equal(await confirm.locator('.confirm-action-dialog__button--danger').isDisabled(), true)
  await page.keyboard.press('Escape')
  assert.equal(await confirm.count(), 1, 'pending removal cannot close the confirmation')
  await page.evaluate(() => window.requests[0].reject(new Error('synthetic failure')))
  await confirm.locator('[role="alert"]').waitFor()
  assert.equal(await confirm.locator('.confirm-action-dialog__button--danger').isDisabled(), false)
  await confirm.locator('.confirm-action-dialog__button--danger').click()
  await page.waitForFunction(() => window.requests.length === 2)
  await page.evaluate(() => window.requests[1].resolve([]))
  await confirm.waitFor({ state: 'detached' })
  assert.equal(await page.locator('.path-bookmarks-dialog').count(), 1, 'success retains the parent list')
  assert.equal(await page.locator('.path-bookmarks-row').count(), 0)
  const setDefault = page.getByRole('button', { name: 'Set as default directory' })
  await setDefault.click()
  await page.waitForFunction(() => window.defaultRequests.length === 1)
  assert.deepEqual(await page.evaluate(() => window.defaultRequests[0].args), ['profile', 'remote', '/foo'])
  assert.equal(await setDefault.isDisabled(), true)
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('.path-bookmarks-dialog').count(), 1)
  await page.evaluate(() => window.defaultRequests[0].reject(new Error('synthetic default failure')))
  await page.locator('.path-bookmarks-error').waitFor()
  await setDefault.click()
  await page.waitForFunction(() => window.defaultRequests.length === 2)
  await page.evaluate(() => window.defaultRequests[1].resolve({}))
  await page.locator('.path-bookmarks-dialog').waitFor({ state: 'detached' })
  console.log('bookmark removal lifecycle passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
