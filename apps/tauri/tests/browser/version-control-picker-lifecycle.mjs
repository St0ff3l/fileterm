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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-vc-picker-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {VersionControlWorkspace} from './apps/tauri/src/renderer/features/version-control/version-control-workspace'
import {setLocale} from './apps/tauri/src/renderer/i18n'
setLocale('enUS')
window.calls=[];window.fileterm={platform:'darwin',isDesktop:true,
 selectLocalDirectory:()=>new Promise((resolve,reject)=>{window.resolvePicker=resolve;window.rejectPicker=reject}),
 versionControl:async(target,kind,request)=>{window.calls.push({target,kind,request});if(request.action==='locate'){if(window.holdLocate)return new Promise((resolve,reject)=>{window.resolveLocate=resolve;window.rejectLocate=reject});return {workingCopy:target.workingCopy,kind:'git'}};if(request.action==='status')return {changes:[]};if(request.action==='log'){const entry={hash:'abc',revision:'abc',parents:[],refs:[],author:'fixture',date:'2027-01-01T00:00:00Z',message:'fixture commit'};const second={...entry,hash:'def',revision:'def',message:'second fixture commit'};return {logs:request.skip===1?[entry,second,second]:request.skip?[entry,second]:[entry],hasMore:true}};return {logs:[],hasMore:false}}}
function App(){
 const [active,setActive]=React.useState(true);const [mounted,setMounted]=React.useState(true);const [remote,setRemote]=React.useState(false)
 window.active=active;window.remote=remote;window.setActive=setActive;window.setMounted=setMounted;window.setRemote=setRemote
 return mounted?<VersionControlWorkspace isActive={active} isConnected initialPath="" maskConnectionAddresses={false}
 remoteTabId={remote?'ssh-tab':undefined} expectedSessionRevision={remote?'rev':undefined}
 svnProfiles={[]} onOpenSvn={()=>{}} onCreateSvn={()=>{}}/>:null
}
createRoot(document.getElementById('root')).render(<App/>)
`
    },
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'import.meta.env.DEV': 'false', 'process.env.NODE_ENV': JSON.stringify('production') },
    loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
    plugins: [
      {
        name: 'unused-diff',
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
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(5000)
    const errors = []
    page.on('pageerror', (error) => errors.push(error.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    const button = page.getByRole('button', { name: 'Choose folder' }).last()
    await button.click()
    await page.waitForFunction(() => typeof window.resolvePicker === 'function')
    await page.evaluate(() => window.setActive(false))
    await page.waitForFunction(() => !window.active)
    await page.evaluate(() => window.resolvePicker('/hidden-project'))
    await page.waitForTimeout(100)
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'inactive tab must ignore picker result')
    const startPicker = async () => {
      await page.evaluate(() => {
        window.resolvePicker = null
        window.rejectPicker = null
      })
      await button.click()
      await page.waitForFunction(() => typeof window.resolvePicker === 'function')
    }
    await page.evaluate(() => window.setActive(true))
    await page.waitForFunction(() => window.active)
    await startPicker()
    await page.evaluate(() => window.resolvePicker(null))
    await page.waitForTimeout(50)
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'cancel does not locate')
    await startPicker()
    await page.evaluate(() => window.rejectPicker(new Error('picker unavailable')))
    await page.getByText('picker unavailable').waitFor()
    await startPicker()
    await page.evaluate(() => window.setActive(false))
    await page.waitForFunction(() => !window.active)
    await page.evaluate(() => window.rejectPicker(new Error('stale picker failure')))
    await page.waitForTimeout(50)
    await page.evaluate(() => window.setActive(true))
    await page.waitForFunction(() => window.active)
    assert.equal(await page.getByText('stale picker failure').count(), 0, 'inactive picker error is ignored')
    await startPicker()
    await page.evaluate(() => window.setRemote(true))
    await page.waitForFunction(() => window.remote)
    await page.evaluate(() => window.setRemote(false))
    await page.waitForFunction(() => !window.remote)
    await page.evaluate(() => window.resolvePicker('/wrong-source'))
    await page.waitForTimeout(50)
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'changed source cannot reuse an old picker')
    await startPicker()
    await page.evaluate(() => window.setMounted(false))
    await page.locator('.vc-workspace').waitFor({ state: 'detached' })
    await page.evaluate(() => window.resolvePicker('/closed-tab'))
    await page.waitForTimeout(50)
    assert.deepEqual(await page.evaluate(() => window.calls), [], 'closed tab cannot start a lookup')
    await page.evaluate(() => window.setMounted(true))
    await page.locator('.vc-workspace').waitFor()
    await startPicker()
    await page.evaluate(() => window.resolvePicker('/project'))
    await page.waitForFunction(() => window.calls.some((call) => call.request.action === 'status'))
    assert.deepEqual(
      await page.evaluate(() => window.calls.map((call) => [call.request.action, call.target.workingCopy])),
      [
        ['locate', '/project'],
        ['status', '/project']
      ],
      'active tab opens chosen repository'
    )
    await page.getByRole('button', { name: 'History', exact: true }).click()
    const more = page.getByRole('button', { name: 'Load more commits' })
    await more.waitFor()
    await more.focus()
    await more.press('Enter')
    await page.waitForFunction(() => window.calls.filter((call) => call.request.action === 'log').length === 2)
    await page.getByText('second fixture commit', { exact: true }).waitFor()
    assert.equal(
      await page.getByText('second fixture commit', { exact: true }).count(),
      1,
      'duplicates inside one page are removed'
    )
    await more.focus()
    await more.press('Enter')
    await page.waitForFunction(() => window.calls.filter((call) => call.request.action === 'log').length === 3)
    await page.waitForTimeout(100)
    assert.equal(await more.count(), 0, 'duplicate-only history page must stop pagination')
    const path = page.locator('.vc-source .pane-path-bar input')
    await page.evaluate(() => {
      window.holdLocate = true
    })
    await path.fill('/older')
    await path.press('Enter')
    await page.waitForFunction(() => typeof window.resolveLocate === 'function')
    await path.fill('/new-draft')
    await page.evaluate(() => window.resolveLocate({ workingCopy: '/older', kind: 'git' }))
    await page.waitForFunction(() => document.querySelector('.vc-workspace').getAttribute('aria-busy') === 'false')
    assert.equal(await path.inputValue(), '/new-draft', 'a late lookup must preserve a newer path draft')
    assert.equal(
      await page.evaluate(() =>
        window.calls.some((call) => call.request.action === 'status' && call.target.workingCopy === '/older')
      ),
      false
    )
    await page.evaluate(() => {
      window.resolveLocate = null
      window.rejectLocate = null
    })
    await path.fill('/old-error')
    await path.press('Enter')
    await page.waitForFunction(() => typeof window.rejectLocate === 'function')
    await path.fill('/newer-draft')
    await page.evaluate(() => window.rejectLocate(new Error('stale lookup failed')))
    await page.waitForFunction(() => document.querySelector('.vc-workspace').getAttribute('aria-busy') === 'false')
    assert.equal(await path.inputValue(), '/newer-draft')
    assert.equal(await page.getByText('stale lookup failed').count(), 0)
    const beforePicker = await page.evaluate(() => window.calls.length)
    await startPicker()
    await path.fill('/after-picker')
    await page.evaluate(() => window.resolvePicker('/stale-choice'))
    await page.waitForFunction(() => document.querySelector('.vc-workspace').getAttribute('aria-busy') === 'false')
    assert.equal(await path.inputValue(), '/after-picker', 'a late folder selection must preserve the edited path')
    assert.equal(await page.evaluate(() => window.calls.length), beforePicker)
    await page.evaluate(() => {
      window.holdLocate = false
    })
    await path.press('Enter')
    await page.waitForFunction(() =>
      window.calls.some((call) => call.request.action === 'status' && call.target.workingCopy === '/after-picker')
    )
    assert.deepEqual(errors, [])
    console.log('Passed: version-control picker lifecycle and duplicate history page.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
