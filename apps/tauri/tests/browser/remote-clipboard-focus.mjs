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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-clipboard-focus-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useDesktopClipboard} from './apps/tauri/src/renderer/features/workspace/use-desktop-clipboard'
window.focused=true;document.hasFocus=()=>window.focused;window.polls=[];window.writes=[];window.sent=[]
window.fileterm={writeClipboardText:async text=>window.writes.push(text),readClipboardText:async()=>''}
function App(){
 const [active,setActive]=React.useState(false);window.active=active;window.setActive=setActive
 const generation=React.useRef(1),canvas=React.useRef(null)
 useDesktopClipboard({tabId:'demo',isRdp:true,active,ready:true,connected:true,readOnly:false,syncClipboard:true,generation,canvas,
  send:input=>{window.sent.push(input);return true},action:async run=>run(),onToast:()=>{}})
 return <output>{String(active)}</output>
}
createRoot(document.getElementById('root')).render(<App/>)
`
    },
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    plugins: [
      {
        name: 'fake-desktop-transport',
        setup(builder) {
          builder.onResolve({ filter: /^\.\.\/\.\.\/\.\.\/bridge\/tauri-api$/ }, () => ({
            path: 'api',
            namespace: 'fixture'
          }))
          builder.onLoad({ filter: /.*/, namespace: 'fixture' }, () => ({
            loader: 'js',
            contents: `
export const getDesktopClipboardState=()=>new Promise(resolve=>window.polls.push(resolve));
export const downloadDesktopClipboardFile=async()=>{};export const pickAndSendDesktopClipboardFiles=async()=>{};
export const readDesktopClipboard=async()=>'';export const sendDesktopClipboardFiles=async()=>0;
`
          }))
        }
      }
    ],
    define: { 'import.meta.env.DEV': 'false', 'process.env.NODE_ENV': JSON.stringify('production') },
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
    await page.waitForFunction(() => window.polls.length === 1)
    await page.evaluate(() => window.polls[0]({ version: 1, text: 'remote' }))
    await page.waitForTimeout(50)
    assert.deepEqual(await page.evaluate(() => window.writes), [], 'inactive desktop must not write clipboard')
    await page.evaluate(() => {
      window.focused = false
      window.setActive(true)
    })
    await page.waitForFunction(() => window.active && window.polls.length >= 2)
    await page.evaluate(() => window.polls[1]({ version: 1, text: 'remote' }))
    await page.waitForTimeout(50)
    assert.deepEqual(await page.evaluate(() => window.writes), [], 'background window must not write clipboard')
    await page.evaluate(() => {
      window.focused = true
      window.dispatchEvent(new Event('focus'))
    })
    await page.waitForFunction(() => window.polls.length >= 3)
    await page.evaluate(() => window.polls.at(-1)({ version: 1, text: 'remote' }))
    await page.waitForFunction(() => window.writes.length === 1)
    assert.deepEqual(await page.evaluate(() => window.writes), ['remote'], 'focus restores clipboard sync')
    assert.deepEqual(errors, [])
    console.log('Passed: clipboard sync follows active desktop and window focus.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
