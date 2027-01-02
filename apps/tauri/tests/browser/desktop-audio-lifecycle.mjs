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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-audio-lifecycle-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react';import {createRoot} from 'react-dom/client'
import {useDesktopAudio} from './apps/tauri/src/renderer/features/workspace/use-desktop-audio'
window.reads=[];window.plays=0
window.AudioContext=class {currentTime=0;state='running';destination={};createGain(){return window.gain={gain:{value:0,setValueAtTime(value){this.value=value}},connect(){}}}createBuffer(channels,frames,rate){return {duration:frames/rate,getChannelData(){return new Float32Array(frames)}}}createBufferSource(){return {connect(){},start(){window.plays++}}}close(){return Promise.resolve()}}
window.packet=()=>{const a=new ArrayBuffer(10);const v=new DataView(a);v.setUint32(0,48000,true);v.setUint16(4,1,true);v.setInt16(8,800,true);return a}
function App(){const [volume,setVolume]=React.useState(100);const [muted,setMuted]=React.useState(false);const generation=React.useRef(1);window.setVolume=setVolume;window.setMuted=setMuted;window.generation=generation;window.muted=muted;useDesktopAudio({enabled:true,connected:true,tabId:'t',generation,volume,muted});return null}
createRoot(document.getElementById('root')).render(<App/>);
`
    },
    plugins: [
      {
        name: 'bridge',
        setup(builder) {
          builder.onResolve({ filter: /bridge\/tauri-api$/ }, () => ({ path: 'bridge', namespace: 'fixture' }))
          builder.onLoad({ filter: /.*/, namespace: 'fixture' }, () => ({
            contents:
              'export const readDesktopAudio=(tab,gen)=>new Promise(resolve=>window.reads.push({gen,resolve}));export const waitDesktopAudio=()=>new Promise(()=>{})',
            loader: 'js'
          }))
        }
      }
    ],
    bundle: true,
    outfile: join(directory, 'bundle.js'),
    jsx: 'automatic',
    define: { 'process.env.NODE_ENV': JSON.stringify('production') },
    logLevel: 'silent'
  })
  const browser = await chromium.launch({ headless: true })
  try {
    const page = await browser.newPage()
    page.setDefaultTimeout(4000)
    await page.route('https://fixture.test/**', (route) =>
      route.fulfill({ contentType: 'text/html', body: '<div id="root"></div>' })
    )
    await page.goto('https://fixture.test/')
    await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
    await page.waitForFunction(() => window.reads.length === 1)
    await page.evaluate(() => {
      window.setVolume(20)
      window.setMuted(true)
    })
    await page.waitForFunction(() => window.muted)
    await page.evaluate(() => window.reads[0].resolve(window.packet()))
    await page.waitForFunction(() => window.plays === 1)
    assert.equal(
      await page.evaluate(() => window.gain.gain.value),
      0,
      'first packet must honor mute chosen before playback'
    )
    await page.evaluate(() => window.setMuted(false))
    await page.waitForFunction(() => window.gain.gain.value === 0.2)
    await page.waitForFunction(() => window.reads.length === 2)
    await page.evaluate(() => {
      window.generation.current = 2
      window.reads[1].resolve(window.packet())
    })
    await page.waitForFunction(() => window.reads.length === 3)
    assert.equal(
      await page.evaluate(() => window.plays),
      1,
      'an old-generation packet must not play after reconnection'
    )
    await page.evaluate(() => window.reads[2].resolve(window.packet()))
    await page.waitForFunction(() => window.plays === 2)
    assert.equal(await page.evaluate(() => window.reads[2].gen), 2)
    console.log('Passed: desktop audio uses current mute and session generation.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
