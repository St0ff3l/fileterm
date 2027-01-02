/* global window */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { mkdtempSync, readFileSync, rmSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(join(tmpdir(), 'fileterm-session-lock-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useSessionSecurity} from './apps/tauri/src/renderer/hooks/use-session-security'
window.loads=[]; window.locks=[]; window.verifications=[]
window.settings=window.initialSettings || {lockEnabled:false,idleLockMinutes:0,hasLockPassword:true,hasBackupPassword:false}
window.api={isDesktop:true,
 getSecuritySettings:()=>new Promise((resolve,reject)=>window.loads.push({resolve,reject})),
 onSecuritySettingsChanged:callback=>{window.securityEvent=callback;return()=>{}},
 lockSessionWindows:()=>new Promise((resolve,reject)=>window.locks.push({resolve,reject})),
 verifySecurityPassword:()=>new Promise(resolve=>window.verifications.push(resolve))}
function App(){window.security=useSessionSecurity(window.api,true);return null}
createRoot(document.getElementById('root')).render(<App/>);
`
    },
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'process.env.NODE_ENV': JSON.stringify('production') },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    await page.route('https://fixture.test/', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.loads.length === 1)
    assert.equal(await page.evaluate(() => window.security.isLocked), true)
    await page.evaluate(() => window.loads.shift().reject(new Error('load failed')))
    await page.waitForFunction(() => window.security.status === 'error')
    assert.equal(await page.evaluate(() => window.security.isLocked), true)
    await page.evaluate(() => window.security.retry())
    await page.waitForFunction(() => window.loads.length === 1)
    await page.evaluate(() => window.loads.shift().resolve(window.settings))
    await page.waitForFunction(() => window.security.status === 'ready' && !window.security.isLocked)

    await page.evaluate(() => window.security.lockNow())
    await page.waitForFunction(() => window.locks.length === 1 && window.security.isLocked)
    await page.evaluate(() => {
      window.unlockResult = window.security.unlock('fixture')
    })
    await page.waitForTimeout(25)
    assert.equal(await page.evaluate(() => window.verifications.length), 0)
    await page.evaluate(() => window.locks.shift().resolve())
    await page.waitForFunction(() => window.verifications.length === 1)
    await page.evaluate(() => window.verifications.shift()(true))
    assert.equal(await page.evaluate(() => window.unlockResult), true)
    await page.waitForFunction(() => !window.security.isLocked)

    await page.evaluate(() => window.security.lockNow())
    await page.waitForFunction(() => window.locks.length === 1)
    await page.evaluate(() => window.locks.shift().resolve())
    await page.evaluate(() => {
      window.unlockResult = window.security.unlock('fixture')
    })
    await page.waitForFunction(() => window.verifications.length === 1)
    await page.evaluate(() => window.security.lockNow())
    await page.waitForFunction(() => window.locks.length === 1)
    await page.evaluate(() => window.verifications.shift()(true))
    assert.equal(await page.evaluate(() => window.unlockResult), false)
    assert.equal(await page.evaluate(() => window.security.isLocked), true)
    await page.evaluate(() => window.locks.shift().reject(new Error('hide failed')))
    await page.waitForFunction(() => window.security.status === 'error')
    await page.evaluate(() => window.security.retry())
    await page.waitForFunction(() => window.loads.length === 1)
    await page.evaluate(() => window.loads.shift().resolve(window.settings))
    await page.waitForFunction(() => window.locks.length === 1)
    assert.equal(await page.evaluate(() => window.security.status), 'error')
    await page.evaluate(() => window.locks.shift().resolve())
    await page.waitForFunction(() => window.security.status === 'ready')
    assert.equal(await page.evaluate(() => window.security.isLocked), true)

    await page.evaluate(() => window.securityEvent({ ...window.settings, hasLockPassword: false }))
    await page.waitForFunction(() => window.loads.length === 1)
    await page.evaluate(() => window.loads.shift().resolve(window.settings))
    await page.waitForTimeout(25)
    assert.equal(await page.evaluate(() => window.security.isLocked), true)

    await page.evaluate(() => {
      window.securityEvent(window.settings)
      window.securityEvent(window.settings)
    })
    await page.waitForFunction(() => window.loads.length === 2)
    await page.evaluate(() => {
      window.loads.pop().resolve(window.settings)
      window.loads.shift().resolve({ ...window.settings, hasLockPassword: false })
    })
    await page.waitForTimeout(25)
    assert.equal(await page.evaluate(() => window.security.isLocked), true)

    await page.evaluate(() => {
      window.security.lockNow()
      window.settings = { ...window.settings, hasLockPassword: false }
      window.securityEvent(window.settings)
    })
    await page.waitForFunction(() => window.locks.length === 1 && window.loads.length === 1)
    await page.evaluate(() => window.loads.shift().resolve(window.settings))
    await page.waitForFunction(() => !window.security.isLocked)
    await page.evaluate(() => window.locks.shift().reject(new Error('old lock')))
    await page.waitForTimeout(25)
    assert.equal(await page.evaluate(() => window.security.status), 'ready')

    const startup = await browser.newPage()
    await startup.addInitScript(() => {
      window.initialSettings = {
        lockEnabled: true,
        idleLockMinutes: 0,
        hasLockPassword: true,
        hasBackupPassword: false
      }
    })
    await startup.route('https://fixture.test/', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await startup.goto('https://fixture.test/')
    await startup.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await startup.waitForFunction(() => window.loads.length === 1 && window.security.isLocked)
    await startup.evaluate(() => window.loads.shift().resolve(window.settings))
    await startup.waitForFunction(() => window.security.status === 'ready' && window.security.isLocked)
    await startup.evaluate(() => {
      window.unlockResult = window.security.unlock('fixture')
    })
    await startup.waitForFunction(() => window.verifications.length === 1)
    await startup.evaluate(() => window.verifications.shift()(false))
    assert.equal(await startup.evaluate(() => window.unlockResult), false)
    assert.equal(await startup.evaluate(() => window.security.isLocked), true)
    await startup.evaluate(() => {
      window.unlockResult = window.security.unlock('fixture')
    })
    await startup.waitForFunction(() => window.verifications.length === 1)
    await startup.evaluate(() => window.verifications.shift()(true))
    assert.equal(await startup.evaluate(() => window.unlockResult), true)
    await startup.waitForFunction(() => !window.security.isLocked)
    await startup.close()
    console.log('session lock window coordination passed')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
