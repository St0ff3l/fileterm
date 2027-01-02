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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-svn-picker-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react';import {createRoot} from 'react-dom/client'
import {SvnWorkspace} from './apps/tauri/src/renderer/features/svn/svn-workspace'
import {setLocale} from './apps/tauri/src/renderer/i18n'
setLocale('enUS');window.pick=[];window.reject=[];window.requests=[]
window.fileterm={platform:'darwin',isDesktop:true,svn:async(tab,req)=>{window.requests.push(req);return req.action==='list'?{entries:[]}:req.action==='status'?{changes:[]}:{logs:[]}},selectLocalDirectory:()=>new Promise((resolve,reject)=>{window.pick.push(resolve);window.reject.push(reject)})}
function App(){const [active,setActive]=React.useState(true);window.setActive=setActive;window.active=active;return <SvnWorkspace tabId="t" isActive={active} status="connected" profile={{id:'p',name:'Fixture',type:'svn',remotePath:'https://example.invalid/svn',localPath:'/original'}} summary="" maskConnectionAddresses={false} onReconnect={()=>{}}/>}
createRoot(document.getElementById('root')).render(<App/>);
`
    },
    plugins: [
      {
        name: 'fixture-diff',
        setup(builder) {
          builder.onResolve({ filter: /(?:^|\/)file-icon$/ }, () => ({ path: 'icon', namespace: 'fixture' }))
          builder.onResolve({ filter: /^\.\/change-diff$/ }, () => ({ path: 'diff', namespace: 'fixture' }))
          builder.onLoad({ filter: /.*/, namespace: 'fixture' }, () => ({
            contents: 'export function ChangeDiff(){return null};export function FileIcon(){return null}',
            loader: 'js'
          }))
        }
      }
    ],
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'process.env.NODE_ENV': JSON.stringify('production'), 'import.meta.env.DEV': 'false' },
    loader: { '.css': 'empty', '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(4000)
    page.on('pageerror', (error) => console.error(error.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.getByRole('button', { name: 'Check out', exact: true }).first().click()
    await page.getByRole('button', { name: 'Choose folder', exact: true }).click()
    await page.waitForFunction(() => window.pick.length === 1)
    await page.evaluate(() => window.setActive(false))
    await page.waitForFunction(() => !window.active)
    await page.evaluate(() => window.pick[0]('/wrong'))
    await page.waitForTimeout(50)
    await page.evaluate(() => window.setActive(true))
    const input = page.getByLabel('Local destination')
    await input.waitFor()
    assert.equal(await input.inputValue(), '/original', 'picker result from hidden session must not change destination')
    await page.getByRole('button', { name: 'Choose folder', exact: true }).click()
    await page.waitForFunction(() => window.pick.length === 2)
    await page.evaluate(() => window.setActive(false))
    await page.waitForFunction(() => !window.active)
    await page.evaluate(() => window.setActive(true))
    await page.waitForFunction(() => window.active)
    await page.evaluate(() => window.pick[1]('/old'))
    await page.waitForTimeout(50)
    assert.equal(await input.inputValue(), '/original', 'returning to the session cannot revive an old picker')
    await page.getByRole('button', { name: 'Choose folder', exact: true }).click()
    await page.waitForFunction(() => window.pick.length === 3)
    await page.evaluate(() => window.pick[2]('/valid'))
    await page.waitForFunction(() => document.querySelector('input[aria-label="Local destination"]').value === '/valid')
    await page.getByRole('button', { name: 'Choose folder', exact: true }).click()
    await page.waitForFunction(() => window.pick.length === 4)
    await page.evaluate(() => window.setActive(false))
    await page.waitForFunction(() => !window.active)
    await page.evaluate(() => window.reject[3](new Error('obsolete picker failure')))
    await page.waitForTimeout(50)
    await page.evaluate(() => window.setActive(true))
    await page.waitForFunction(() => window.active)
    assert.equal(
      await page.getByText('obsolete picker failure').count(),
      0,
      'hidden failure must not leak into the dialog'
    )
    await page.getByRole('button', { name: 'Choose folder', exact: true }).click()
    await page.waitForFunction(() => window.pick.length === 5)
    await page.evaluate(() => window.reject[4](new Error('current picker failure')))
    await page.getByText('current picker failure').first().waitFor()
    await page.getByRole('dialog').getByRole('button', { name: 'Cancel' }).click()
    await page.getByText('Working copy', { exact: true }).click()
    await page.getByRole('button', { name: 'Open working copy', exact: true }).click()
    await page.waitForFunction(() => window.pick.length === 6)
    await page.evaluate(() => window.setActive(false))
    await page.waitForFunction(() => !window.active)
    await page.evaluate(() => window.pick[5]('/wrong-copy'))
    await page.waitForTimeout(50)
    await page.evaluate(() => window.setActive(true))
    await page.waitForTimeout(50)
    assert.equal(
      await page.evaluate(() => window.requests.some((req) => req.workingCopy === '/wrong-copy')),
      false,
      'hidden working copy picker must not change source'
    )
    console.log('Passed: SVN destination picker stays with its active session.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
