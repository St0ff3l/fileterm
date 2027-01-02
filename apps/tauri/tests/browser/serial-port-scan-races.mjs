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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-serial-scan-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {DEFAULT_SSH_CONNECTION_DEFAULTS} from '@fileterm/core'
import {defaultForm} from './apps/tauri/src/renderer/app/app-data'
import {ConnectionModal} from './apps/tauri/src/renderer/features/connections/connection-modal'
import {setLocale} from './apps/tauri/src/renderer/i18n'
setLocale('enUS')
window.scans=[];window.listeners=new Set()
window.fileterm={platform:'darwin',isDesktop:true,
 listSerialPorts:()=>new Promise((resolve,reject)=>window.scans.push({resolve,reject})),
 onSerialPortsChanged:callback=>{window.listeners.add(callback);return()=>window.listeners.delete(callback)},
 listSshKeys:async()=>[],onSshKeysChanged:()=>()=>{},listSshConfigHosts:async()=>[],
 listProxyProfiles:async()=>[],listTunnelProfiles:async()=>[]}
window.emitPorts=ports=>{for(const listener of window.listeners)listener(ports)}
function App(){
 const [form,setForm]=React.useState({...defaultForm,type:'serial',devicePath:'/dev/manual'})
 window.form=form;window.switchProtocol=type=>setForm(current=>({...current,type}))
 return <ConnectionModal standalone mode="create" errorMessage={null} groupOptions={[]} form={form} setForm={setForm}
 connectionDefaults={DEFAULT_SSH_CONNECTION_DEFAULTS} defaultTransferSidebarCollapsedByDefault={false}
 onClose={()=>{}} onSubmit={async()=>true} onTestConnection={async()=>true}/>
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
    page.on('pageerror', (error) => errors.push(error.message))
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.scans.length === 1 && window.listeners.size === 1)
    await page.evaluate(() => {
      window.emitPorts([{ portName: 'COM2', serialNumber: 'new-device' }])
      window.scans[0].resolve([{ portName: 'COM1', serialNumber: 'old-device' }])
    })
    await page.locator('.serial-port-picker__refresh:enabled').waitFor()
    const options = await page.locator('.serial-port-picker select option').allTextContents()
    assert.ok(
      options.some((option) => option.includes('COM2')),
      'newer device event must win over an old scan'
    )
    assert.ok(
      options.every((option) => !option.includes('COM1')),
      'stale scan must not restore removed device'
    )
    assert.equal(await page.evaluate(() => window.form.devicePath), '/dev/manual', 'scan must preserve typed path')
    await page.locator('.serial-port-picker select').selectOption('COM2')
    await page.waitForFunction(() => window.form.devicePath === 'COM2')
    assert.equal(
      await page.evaluate(() => window.form.deviceSerialNumber),
      'new-device',
      'selection binds the current identity'
    )
    await page.locator('input[placeholder*="/dev/cu.usbserial"]').fill('/dev/manual')
    await page.waitForFunction(() => window.form.devicePath === '/dev/manual')
    assert.equal(await page.evaluate(() => window.form.deviceSerialNumber), '', 'manual path clears the prior identity')
    await page.locator('.serial-port-picker__refresh').click()
    await page.waitForFunction(() => window.scans.length === 2)
    await page.evaluate(() => {
      window.emitPorts([])
      window.scans[1].reject(new Error('old failure'))
    })
    await page.locator('.serial-port-picker__refresh:enabled').waitFor()
    assert.equal(await page.locator('.serial-port-picker__error').count(), 0, 'newer event suppresses stale scan error')
    assert.equal(await page.locator('.serial-port-picker select').isDisabled(), true, 'unplug event clears choices')
    await page.locator('.serial-port-picker__refresh').click()
    await page.waitForFunction(() => window.scans.length === 3)
    await page.evaluate(() => window.switchProtocol('ssh'))
    await page.waitForFunction(() => window.form.type === 'ssh' && window.listeners.size === 0)
    await page.evaluate(() => window.switchProtocol('serial'))
    await page.waitForFunction(
      () => window.form.type === 'serial' && window.scans.length === 4 && window.listeners.size === 1
    )
    await page.evaluate(() => window.scans[2].resolve([{ portName: 'STALE' }]))
    await page.waitForTimeout(450)
    assert.equal(
      await page.locator('.serial-port-picker__refresh').isDisabled(),
      true,
      'old completion cannot unlock new scan'
    )
    await page.evaluate(() => window.scans[3].resolve([{ portName: 'COM4', serialNumber: 'fresh' }]))
    await page.locator('.serial-port-picker__refresh:enabled').waitFor()
    assert.ok(
      (await page.locator('.serial-port-picker select option').allTextContents()).some((option) =>
        option.includes('COM4')
      )
    )
    await page.locator('.serial-port-picker__refresh').click()
    await page.waitForFunction(() => window.scans.length === 5)
    await page.evaluate(() => window.scans[4].reject(new Error('scan unavailable')))
    await page.locator('.serial-port-picker__refresh:enabled').waitFor()
    assert.match(await page.locator('.serial-port-picker__error').innerText(), /scan unavailable/)
    await page.locator('.serial-port-picker__refresh').click()
    await page.waitForFunction(() => window.scans.length === 6)
    await page.evaluate(() => window.scans[5].resolve([{ portName: 'COM5' }]))
    await page.locator('.serial-port-picker__refresh:enabled').waitFor()
    assert.equal(await page.locator('.serial-port-picker__error').count(), 0, 'successful retry clears error')
    assert.equal(
      await page.evaluate(() => window.form.devicePath),
      '/dev/manual',
      'scan and retries do not rebind the draft'
    )
    assert.deepEqual(errors, [])
    console.log('Passed: serial events, stale scans, protocol changes, errors and retry.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
