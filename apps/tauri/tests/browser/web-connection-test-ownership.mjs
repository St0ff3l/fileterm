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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-web-test-owner-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {DEFAULT_SSH_CONNECTION_DEFAULTS} from '@fileterm/core'
import {WebWindowOverlayHost} from './apps/tauri/src/renderer/features/layout/web-window-overlay-host'
import {useSshInteractions} from './apps/tauri/src/renderer/hooks/use-ssh-interactions'
import {SshHostVerificationModal} from './apps/tauri/src/renderer/features/connections/ssh-host-verification-modal'
import {setLocale} from './apps/tauri/src/renderer/i18n'
import './apps/tauri/src/renderer/styles/index.css'
setLocale('zhCN')
window.requests = []
const actualTimeout = window.setTimeout.bind(window)
window.setTimeout = (callback, delay, ...args) => actualTimeout(callback, window.fastTimeout && delay === 30000 ? 1 : delay, ...args)
let listener, finish
const api = {
 platform:'web', isDesktop:false,
 onSshInteraction:async cb=>{listener=cb;return ()=>{}},
 onSshInteractionFlowEnded:()=>()=>{}, showCurrentWindow:async()=>{},
 testConnection:async (form, profileId, testId)=>{
  window.requests.push({form,profileId,testId})
  listener({kind:'host-verification',requestId:'request-'+window.requests.length,flowId:'flow-'+window.requests.length,
    tabId:testId,profileId:'',connectionName:form.name,authenticationTarget:'direct',hopIndex:0,stage:'host-key',
    sequence:1,host:form.host,port:form.port,fingerprint:'SHA256:synthetic'})
  await new Promise(resolve=>{finish=resolve})
 },
 resolveSshInteraction:async()=>{finish();if(window.holdAck)await new Promise(resolve=>{window.releaseAck=resolve})},
 createProfile:async form=>{window.saved=form;return {profiles:[],createdProfileId:'saved'}},
 listSshKeys:async()=>[],listSshProxies:async()=>[],listSshTunnels:async()=>[],listSerialPorts:async()=>[]
}
window.fileterm=api
function Fixture(){
 React.useEffect(()=>{window.fixtureReady=true},[])
 const ssh=useSshInteractions({desktopApi:api,isMainWorkspaceWindow:true,onError:()=>{}})
 const model={shell:{workspace:{profiles:[],folders:[],commandFolders:[],commandTemplates:[]},desktopApi:api,
  connectionDefaults:DEFAULT_SSH_CONNECTION_DEFAULTS,transferSidebarCollapsedByDefault:false,
  resourceMonitoringMetrics:[],resourceMonitoringMetricOrder:[],applySnapshot:()=>{},formatAppError:(_,e)=>String(e)},
  workspace:{...ssh,connectionGroupOptions:['Default']},data:{handleClearHostFingerprint:()=>{}}}
 return <><WebWindowOverlayHost model={model}/>{ssh.hostVerificationRequest && <SshHostVerificationModal
  request={ssh.hostVerificationRequest} isSubmitting={ssh.isResolving} onAcceptAndSave={ssh.acceptHostAndSave}
  onAcceptOnce={ssh.acceptHostOnce} onReject={ssh.rejectHost}/>}</>
}
createRoot(document.getElementById('root')).render(<Fixture/>)
window.openForm=()=>window.dispatchEvent(new CustomEvent('fileterm:web-open-window',{detail:{kind:'connection-form',mode:'create'}}))
window.oldPrompt=(id)=>listener({kind:'host-verification',requestId:'stale',flowId:'old',tabId:id,profileId:'',connectionName:'old',authenticationTarget:'direct',hopIndex:0,stage:'host-key',sequence:1,host:'old.example',port:22,fingerprint:'SHA256:stale'})
`
  },
  bundle: true,
  plugins: [
    {
      name: 'unused-workers',
      setup(build) {
        build.onResolve({ filter: /\?worker$/ }, (args) => ({ path: args.path, namespace: 'unused-worker' }))
        build.onLoad({ filter: /.*/, namespace: 'unused-worker' }, () => ({
          contents: 'export default class Worker {}',
          loader: 'js'
        }))
      }
    }
  ],
  outfile: join(directory, 'bundle.js'),
  jsx: 'automatic',
  loader: { '.svg': 'dataurl', '.ttf': 'dataurl', '.woff2': 'dataurl', '.png': 'dataurl' },
  logLevel: 'silent'
})
const browser = await chromium.launch({ headless: true, channel: process.env.PLAYWRIGHT_CHANNEL })
try {
  const page = await browser.newPage({ viewport: { width: 1280, height: 900 } })
  await page.setContent('<html data-theme="fileterm-light"><body><div id="root"></div></body></html>')
  await page.addStyleTag({ content: readFileSync(join(directory, 'bundle.css'), 'utf8') })
  page.on('pageerror', (error) => console.error('page error:', error.message))
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  await page.waitForFunction(() => window.fixtureReady)
  await page.evaluate(() => window.openForm())
  const form = page.locator('.connection-form-window')
  await form.waitFor()
  await form.getByLabel('名称:', { exact: true }).fill('Fixture')
  await form.getByPlaceholder('example.com / 192.168.1.10 / 2001:db8::10').fill('example.test')
  await form.getByRole('button', { name: '测试', exact: true }).click()
  const prompt = page.locator('.ssh-host-verification-modal')
  await prompt.waitFor()
  await page.keyboard.press('Escape')
  assert.equal(await form.isVisible(), true, 'Escape cannot close a form while its test is running')
  assert.equal(await prompt.isVisible(), true)
  await prompt.getByRole('button', { name: '接受并保存' }).click()
  await prompt.waitFor({ state: 'hidden' })
  await form.getByRole('button', { name: '保存', exact: true }).click()
  await page.waitForFunction(() => Boolean(window.saved))
  const saved = await page.evaluate(() => ({ saved: window.saved, requests: window.requests }))
  assert.equal(saved.saved.trustedHostFingerprint, 'SHA256:synthetic')
  assert.match(saved.requests[0].testId, /^connection-test-/)
  await page.evaluate((id) => window.oldPrompt(id), saved.requests[0].testId)
  assert.equal(await prompt.count(), 0, 'completed test cannot open another challenge')
  await page.keyboard.press('Escape')
  assert.equal(await form.count(), 0, 'Escape closes the form again after the test completes')
  await page.evaluate(() => window.openForm())
  await form.waitFor()
  await page.evaluate((id) => window.oldPrompt(id), saved.requests[0].testId)
  assert.equal(await prompt.count(), 0, 'an old test cannot claim a newly opened form')
  await form.getByLabel('名称:', { exact: true }).fill('Second')
  await form.getByPlaceholder('example.com / 192.168.1.10 / 2001:db8::10').fill('second.example')
  await form.getByRole('button', { name: '测试', exact: true }).click()
  await prompt.waitFor()
  await page.evaluate((id) => window.oldPrompt(id), saved.requests[0].testId)
  assert.match(await prompt.innerText(), /second\.example/)
  assert.doesNotMatch(await prompt.innerText(), /old\.example/)
  assert.notEqual((await page.evaluate(() => window.requests))[1].testId, saved.requests[0].testId)
  await prompt.getByRole('button', { name: '接受并保存' }).click()
  await prompt.waitFor({ state: 'hidden' })
  await page.keyboard.press('Escape')
  await page.evaluate(() => {
    window.openForm()
    window.holdAck = true
    window.fastTimeout = true
    window.saved = null
  })
  await form.waitFor()
  await form.getByLabel('名称:', { exact: true }).fill('Timed')
  await form.getByPlaceholder('example.com / 192.168.1.10 / 2001:db8::10').fill('timed.example')
  await form.getByRole('button', { name: '测试', exact: true }).click()
  await prompt.waitFor()
  await prompt.getByRole('button', { name: '接受并保存' }).click()
  await form.getByText('连接确认未能及时完成，请重试。', { exact: false }).waitFor()
  await page.evaluate(() => window.releaseAck())
  await form.getByRole('button', { name: '保存', exact: true }).click()
  await page.waitForFunction(() => Boolean(window.saved))
  assert.notEqual((await page.evaluate(() => window.saved)).trustedHostFingerprint, 'SHA256:synthetic')
  console.log('web connection test ownership passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
