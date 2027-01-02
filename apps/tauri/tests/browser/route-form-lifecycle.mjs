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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-route-form-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {ProxyFormHost} from './apps/tauri/src/renderer/features/proxies/proxy-form-host'
import {TunnelFormHost} from './apps/tauri/src/renderer/features/tunnels/tunnel-form-host'
import {WebWindowOverlayHost} from './apps/tauri/src/renderer/features/layout/web-window-overlay-host'
import {setLocale} from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
setLocale('enUS')
const sample={proxy:{id:'p',name:'Proxy',updatedAt:42,type:'socks5',host:'proxy.test',port:1080,hasPassword:false},tunnel:{id:'t',name:'Tunnel',updatedAt:42,type:'http',scriptUrl:'https://relay.test',timeoutSeconds:30,hasToken:true,forwards:[]}}
window.rows={proxy:[sample.proxy],tunnel:[sample.tunnel]};window.fail={};window.calls=[];window.closeCount=0;window.reads={proxy:0,tunnel:0}
const listeners={}
const read=async kind=>{window.reads[kind]++;if(window.fail[kind]){window.fail[kind]=false;throw new Error('fixture load failed')}return window.rows[kind]}
const save=async(kind,input)=>{window.calls.push({kind,input});if(window.hold){await new Promise(resolve=>{window.release=resolve})}if(input.id&&!window.rows[kind].some(row=>row.id===input.id))throw new Error('target removed');if(input.id&&window.rows[kind][0].updatedAt!==input.expectedUpdatedAt)throw new Error('configuration changed');return {...sample[kind],...input}}
window.fileterm={platform:'web',isDesktop:false,
 listProxyProfiles:()=>read('proxy'),listTunnelProfiles:()=>read('tunnel'),getConnectionLibrary:async()=>({profiles:[],folders:[]}),
 onProxiesChanged:cb=>{listeners.proxy=cb;return()=>{}},onTunnelsChanged:cb=>{listeners.tunnel=cb;return()=>{}},
 saveProxyProfile:input=>save('proxy',input),saveTunnelProfile:input=>save('tunnel',input),
 testProxyProfile:async input=>{window.probes=(window.probes||0)+1;if(window.holdProbe)await new Promise(resolve=>{window.releaseProbe=resolve});return {success:true,latencyMs:1}}
}
const root=createRoot(document.getElementById('root'))
let generation=0
window.showHost=kind=>{const key=kind+(++generation);root.render(kind==='proxy'?<ProxyFormHost key={key} mode="edit" proxyId="p" onClose={()=>window.closeCount++}/>:<TunnelFormHost key={key} mode="edit" tunnelId="t" onClose={()=>window.closeCount++}/>)}
window.notifyChange=kind=>listeners[kind]?.()
window.remove=kind=>{window.rows[kind]=[];listeners[kind]?.()}
window.restore=kind=>{window.rows[kind]=[sample[kind]];listeners[kind]?.()}
function Web(){React.useEffect(()=>{window.webReady=true},[]);return <WebWindowOverlayHost model={{shell:{workspace:{profiles:[],folders:[],commandFolders:[],commandTemplates:[]},isBusy:false},workspace:{},data:{},route:{},isWindowsDesktop:false}}/>}
window.showWeb=()=>{window.webReady=false;root.render(<Web/>)}
window.openWeb=kind=>window.dispatchEvent(new CustomEvent('fileterm:web-open-window',{detail:{kind:kind+'-form',mode:'edit',profileId:kind==='proxy'?'p':'t'}}))
`
    },
    plugins: [
      {
        name: 'unused-workers',
        setup(api) {
          api.onResolve({ filter: /\?worker$/ }, (args) => ({ path: args.path, namespace: 'unused-worker' }))
          api.onLoad({ filter: /.*/, namespace: 'unused-worker' }, () => ({
            contents: 'export default class Worker {}',
            loader: 'js'
          }))
        }
      }
    ],
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
    page.setDefaultTimeout(5000)
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    for (const kind of ['proxy', 'tunnel']) {
      await page.evaluate((kind) => {
        window.fail[kind] = true
        window.showHost(kind)
      }, kind)
      await page.getByText('fixture load failed', { exact: true }).waitFor()
      assert.match(await page.getByRole('alert').innerText(), /fixture load failed/)
      await page.getByRole('button', { name: 'Retry' }).click()
      const form = page.locator('.ssh-form-shell')
      await form.waitFor()
      const name = form.locator('input').first()
      await name.fill(kind + ' draft')
      const before = await page.evaluate((kind) => window.reads[kind], kind)
      await page.evaluate((kind) => window.remove(kind), kind)
      await page.waitForFunction(({ kind, before }) => window.reads[kind] > before, { kind, before })
      assert.equal(await name.inputValue(), kind + ' draft', 'removing the source preserves the draft')
      await form.locator('button[type=submit]').click()
      await page.getByText('target removed', { exact: true }).first().waitFor()
      assert.equal((await page.evaluate(() => window.calls.at(-1).input)).id, kind === 'proxy' ? 'p' : 't')
      assert.equal(await page.evaluate(() => window.closeCount), 0)
      await page.evaluate((kind) => window.restore(kind), kind)
      await form.locator('button[type=submit]').click()
      await page.waitForFunction(() => window.closeCount > 0)
      assert.equal(await page.evaluate(() => window.closeCount), 1, 'success closes the host once')
      await page.evaluate((kind) => {
        window.closeCount = 0
        window.rows[kind] = []
        window.showHost(kind)
      }, kind)
      await page.getByRole('alert').waitFor()
      assert.match(await page.getByRole('alert').innerText(), /removed or could not be loaded/)
      assert.equal(await page.locator('.ssh-form-shell').count(), 0, 'a missing edit target cannot become a new route')
      await page.evaluate((kind) => {
        window.restore(kind)
        window.showHost(kind)
      }, kind)
      await form.waitFor()
      await name.fill(kind + ' stale draft')
      await page.evaluate((kind) => {
        window.rows[kind] = [{ ...window.rows[kind][0], name: 'remote edit', updatedAt: 43 }]
        window.notifyChange(kind)
      }, kind)
      await form.locator('button[type=submit]').click()
      await page.getByText('configuration changed', { exact: true }).first().waitFor()
      assert.equal(await name.inputValue(), kind + ' stale draft', 'a conflict preserves the draft')
      assert.equal((await page.evaluate(() => window.calls.at(-1).input)).expectedUpdatedAt, 42)
      await page.evaluate((kind) => window.restore(kind), kind)
    }
    for (const kind of ['proxy', 'tunnel']) {
      const previous = await page.locator('.ssh-form-shell').elementHandle()
      await page.evaluate((kind) => {
        window.rows[kind] = [{ ...window.rows[kind][0], updatedAt: undefined }]
        window.showHost(kind)
      }, kind)
      if (previous) await page.waitForFunction((element) => !element.isConnected, previous)
      const form = page.locator('.ssh-form-shell')
      await form.waitFor()
      const count = await page.evaluate(() => window.calls.length)
      await form.locator('button[type=submit]').click()
      await page.getByText('Configuration version is missing. Reopen it before saving.', { exact: true }).waitFor()
      assert.equal(await page.evaluate(() => window.calls.length), count, 'missing version cannot save unchecked')
      await page.evaluate((kind) => window.restore(kind), kind)
    }
    for (const action of ['keep', 'clear', 'replace']) {
      const previous = await page.locator('.ssh-form-shell').elementHandle()
      await page.evaluate(() => {
        window.closeCount = 0
        window.showHost('tunnel')
      })
      if (previous) await page.waitForFunction((element) => !element.isConnected, previous)
      const form = page.locator('.ssh-form-shell')
      await form.waitFor()
      if (action === 'clear') await form.locator('.tunnel-profile-clear-token input').check()
      if (action === 'replace') await form.locator('input[type=password]').fill('new-token')
      await form.locator('button[type=submit]').click()
      await page.waitForFunction(() => window.closeCount === 1)
      const input = await page.evaluate(() => window.calls.at(-1).input)
      if (action === 'keep') assert.equal(Object.hasOwn(input, 'token'), false)
      if (action === 'clear') assert.equal(input.token, null)
      if (action === 'replace') assert.equal(input.token, 'new-token')
    }
    await page.evaluate(() => window.showWeb())
    await page.waitForFunction(() => window.webReady)
    for (const kind of ['proxy', 'tunnel']) {
      await page.evaluate((kind) => {
        window.hold = true
        window.openWeb(kind)
      }, kind)
      const form = page.locator('.web-overlay-frame .ssh-form-shell')
      await form.waitFor()
      const count = await page.evaluate(() => window.calls.length)
      await form.locator('button[type=submit]').click()
      await page.waitForFunction(() => typeof window.release === 'function')
      await form.evaluate((element) => {
        element.requestSubmit()
        element.requestSubmit()
      })
      assert.equal(await page.evaluate(() => window.calls.length), count + 1, 'duplicate submits are blocked')
      await page.keyboard.press('Escape')
      assert.equal(await form.isVisible(), true, 'Escape cannot close a pending save')
      await page.evaluate(() => {
        window.release()
        window.release = undefined
        window.hold = false
      })
      await form.waitFor({ state: 'detached' })
    }
    await page.evaluate(() => {
      window.holdProbe = true
      window.openWeb('proxy')
    })
    const proxy = page.locator('.web-overlay-frame .ssh-form-shell')
    await proxy.waitFor()
    const port = proxy.locator('input[type=number]').first()
    await port.fill('1080.5')
    await proxy.getByRole('button', { name: 'Test', exact: true }).click()
    assert.equal(await page.evaluate(() => window.probes || 0), 0, 'fractional ports are rejected before testing')
    await port.fill('1080')
    await proxy.getByRole('button', { name: 'Test', exact: true }).click()
    await page.waitForFunction(() => typeof window.releaseProbe === 'function')
    await page.keyboard.press('Escape')
    assert.equal(await proxy.isVisible(), true, 'Escape cannot close a pending proxy test')
    await page.evaluate(() => {
      window.releaseProbe()
      window.holdProbe = false
    })
    await proxy.getByRole('button', { name: 'Test', exact: true }).waitFor({ state: 'visible' })
    await page.keyboard.press('Escape')
    await proxy.waitFor({ state: 'detached' })
    console.log('proxy and tunnel form lifecycle passed')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
