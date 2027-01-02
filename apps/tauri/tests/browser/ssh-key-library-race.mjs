/* global window, document */
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import react from '@vitejs/plugin-react'
import { build, preview } from 'vite'

const require = createRequire(import.meta.url)
const { chromium, webkit } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(fileURLToPath(new URL('../../../../.ssh-library-race-', import.meta.url)))
let browser
let server
try {
  writeFileSync(
    join(directory, 'index.html'),
    '<div id="root"></div><script type="module" src="/fixture.tsx"></script>'
  )
  writeFileSync(
    join(directory, 'fixture.tsx'),
    `
import React, { StrictMode, useState } from 'react'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { useSshKeyLibrary } from '../apps/tauri/src/renderer/hooks/use-ssh-key-library'
import { SshPrivateKeyField } from '../apps/tauri/src/renderer/features/connections/ssh-private-key-field'
window.pending = []
window.listeners = new Set()
window.fileterm = {
  listSshKeys: () => new Promise((resolve, reject) => window.pending.push({resolve, reject})),
  onSshKeysChanged: (listener) => { window.listeners.add(listener); return () => window.listeners.delete(listener) },
  selectSshKeyFile: async () => ({sourcePath:'/synthetic/id',fileName:'id'}),
  importSshKey: () => new Promise((resolve, reject) => {window.resolveImport=resolve;window.rejectImport=reject})
}
function Fixture() {
  const {keys, loading, error, refresh} = useSshKeyLibrary()
  window.refreshKeys = refresh
  return <output>{JSON.stringify({keys: keys.map((k) => k.id), loading, error})}</output>
}
const root = createRoot(document.getElementById('root'))
flushSync(() => root.render(<StrictMode><Fixture /></StrictMode>))
window.emitKeys = (keys) => flushSync(() => window.listeners.forEach((listener) => listener(keys.map((id) => ({id, name: id, fingerprint: 'SHA256:fixture'})))) )
window.unmountFixture = () => flushSync(() => root.unmount())
window.mountKeyField = () => {
  const fieldRoot = createRoot(document.getElementById('root'))
  function Field() {
    const [value, setValue] = useState('')
    const [visible, setVisible] = useState(true)
    window.setFieldVisible = setVisible
    return <>{visible && <SshPrivateKeyField privateKeyId={value} onChange={setValue} />}<output id="selected">{value}</output></>
  }
  flushSync(() => fieldRoot.render(<Field />))
}

`
  )
  const config = { root: directory, configFile: false, logLevel: 'error' }
  await build({ ...config, plugins: [react()] })
  server = await preview({ ...config, preview: { host: '127.0.0.1', port: 0 } })
  const engine = process.env.PLAYWRIGHT_ENGINE === 'webkit' ? webkit : chromium
  browser = await engine.launch({ headless: true })
  const page = await browser.newPage()
  page.setDefaultTimeout(5000)
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto(server.resolvedUrls.local[0])
  await page.waitForFunction(() => window.pending.length >= 1 && window.listeners.size === 1)
  await page.evaluate(() => window.emitKeys(['fresh']))
  await page.evaluate(() => {
    while (window.pending.length) window.pending.shift().resolve([{ id: 'older' }])
  })
  await page.waitForTimeout(100)
  assert.deepEqual(JSON.parse(await page.locator('output').innerText()), {
    keys: ['fresh'],
    loading: false,
    error: null
  })
  await page.evaluate(() => {
    window.refreshKeys()
    window.refreshKeys()
  })
  await page.evaluate(() => window.pending.pop().resolve([{ id: 'newest' }]))
  await page.waitForFunction(() => document.querySelector('output').textContent.includes('newest'))
  await page.evaluate(() => window.pending.shift().reject(new Error('stale failure')))
  await page.waitForTimeout(100)
  assert.deepEqual(JSON.parse(await page.locator('output').innerText()), {
    keys: ['newest'],
    loading: false,
    error: null
  })
  await page.evaluate(() => {
    window.refreshKeys()
    window.unmountFixture()
  })
  await page.evaluate(() => window.pending.shift().resolve([{ id: 'after-unmount' }]))
  await page.waitForTimeout(100)
  await page.evaluate(() => window.mountKeyField())
  await page.waitForFunction(() => window.pending.length === 1 && window.listeners.size === 1)
  await page.evaluate(() => window.emitKeys(['new-key']))
  await page.evaluate(() =>
    window.pending.shift().resolve([{ id: 'old-key', name: 'old-key', fingerprint: 'SHA256:fixture' }])
  )
  await page.waitForTimeout(100)
  await page.locator('#connection-private-key').click()
  await page.getByRole('menuitem', { name: /new-key/ }).click()
  assert.equal(await page.locator('#selected').innerText(), 'new-key')
  await page.getByRole('button', { name: /导入新密钥|Import New Key/ }).click()
  await page.getByPlaceholder(/例如：生产服务器部署密钥|Production deployment key/).fill('fixture')
  await page.getByRole('button', { name: /选择文件|Choose File/ }).click()
  await page.getByRole('button', { name: /^(保存|Save)$/ }).click()
  await page.waitForFunction(() => typeof window.resolveImport === 'function')
  await page.evaluate(() => window.setFieldVisible(false))
  await page.waitForFunction(() => !document.querySelector('.ssh-private-key-field'))
  await page.evaluate(() =>
    window.resolveImport({ key: { id: 'late-key', name: 'late-key', fingerprint: 'SHA256:late' }, duplicate: false })
  )
  await page.waitForTimeout(100)
  assert.equal(
    await page.locator('#selected').innerText(),
    'new-key',
    'unmounted key field cannot select a late import'
  )
  await page.evaluate(() => {
    window.setFieldVisible(true)
    window.resolveImport = null
  })
  await page.waitForFunction(() => document.querySelector('.ssh-private-key-field') && window.listeners.size === 1)
  await page.evaluate(() => window.emitKeys(['new-key']))
  await page.getByRole('button', { name: /导入新密钥|Import New Key/ }).click()
  await page.getByPlaceholder(/例如：生产服务器部署密钥|Production deployment key/).fill('fixture')
  await page.getByRole('button', { name: /选择文件|Choose File/ }).click()
  await page.getByRole('button', { name: /^(保存|Save)$/ }).click()
  await page.waitForFunction(() => typeof window.resolveImport === 'function')
  await page.evaluate(() =>
    window.resolveImport({
      key: { id: 'current-key', name: 'current-key', fingerprint: 'SHA256:current' },
      duplicate: false
    })
  )
  await page.waitForFunction(() => document.querySelector('#selected').textContent === 'current-key')
  assert.deepEqual(errors, [])
  console.log('SSH key event, concurrent refresh and unmount preserve the latest result.')
} finally {
  await browser?.close()
  await server?.close()
  rmSync(directory, { recursive: true, force: true })
}
