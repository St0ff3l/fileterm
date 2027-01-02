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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-font-delete-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
try {
  await build({
    stdin: {
      resolveDir: root,
      loader: 'tsx',
      contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {createDefaultThemeConfig} from '@fileterm/core'
import {useSettingsModalState} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/state'
import {useThemeSettingsController} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/theme'
const makeFont=(id,family)=>({id,family,fontWeight:400,format:'ttf',fileName:id+'.ttf',contentHash:id,importedAt:1})
window.fontA=makeFont('a','Fixture');window.fontB=makeFont('b','Fixture');window.fonts=[window.fontA,window.fontB]
window.fileterm={deleteImportedFont:id=>new Promise(resolve=>window.finishDelete=()=>{if(window.failDelete){window.failDelete=false;resolve(false);return}window.fonts=window.fonts.filter(font=>font.id!==id);resolve(true)}),listImportedFonts:async()=>{if(window.failList)throw new Error('list failed');return window.fonts}}
function App(){
 const [config,setConfig]=React.useState(()=>{const next=createDefaultThemeConfig('dark');next.theme.fonts.ui='Fixture';return next})
 const [saved,setSaved]=React.useState([]),[theme,setTheme]=React.useState('fileterm-dark')
 const state=useSettingsModalState('interface');window.state=state;window.config=config;window.setConfig=setConfig;window.saved=saved;window.setSaved=setSaved
 const ctrl=useThemeSettingsController({state,options:{theme,themeConfig:config,customThemes:saved,onSetTheme:setTheme,onSetThemeConfig:setConfig,onSetCustomThemes:setSaved}})
 window.removeFont=font=>ctrl.handleDeleteFont(font)
 return <output>{JSON.stringify(config.theme.fonts)}</output>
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
    await page.waitForFunction(() => window.state && window.removeFont)
    await page.evaluate(() => window.state.setImportedFonts([window.fontA, window.fontB]))
    await page.waitForFunction(() => window.state.importedFonts.length === 2)
    await page.evaluate(() => {
      void window.removeFont(window.fontA)
    })
    await page.waitForFunction(() => typeof window.finishDelete === 'function')
    await page.evaluate(() => window.finishDelete())
    await page.waitForFunction(() => window.state.importedFonts.length === 1)
    assert.equal(
      await page.evaluate(() => window.config.theme.fonts.ui),
      'Fixture',
      'deleting one face must preserve family when another face remains'
    )
    await page.evaluate(() => {
      const base = structuredClone(window.config)
      base.theme.fonts.code = 'Fixture'
      window.setConfig(base)
      const light = structuredClone(base)
      light.theme.fonts.ui = 'Other'
      window.setSaved([
        { id: 'saved', name: 'Saved', config: structuredClone(base), variants: { dark: structuredClone(base), light } }
      ])
      window.finishDelete = null
    })
    await page.waitForFunction(() => window.config.theme.fonts.code === 'Fixture' && window.saved.length === 1)
    await page.evaluate(() => {
      void window.removeFont(window.fontB)
    })
    await page.waitForFunction(() => typeof window.finishDelete === 'function')
    await page.evaluate(() =>
      window.setConfig((current) => ({
        ...current,
        theme: { ...current.theme, fonts: { ...current.theme.fonts, ui: 'Other' }, surface: '#123456' }
      }))
    )
    await page.waitForFunction(
      () => window.config.theme.fonts.ui === 'Other' && window.config.theme.surface === '#123456'
    )
    await page.evaluate(() => window.finishDelete())
    await page.waitForFunction(() => window.state.importedFonts.length === 0 && window.config.theme.fonts.code === null)
    assert.equal(await page.evaluate(() => window.config.theme.fonts.ui), 'Other', 'later font selection is preserved')
    assert.equal(await page.evaluate(() => window.config.theme.surface), '#123456', 'later theme edits are preserved')
    const saved = await page.evaluate(() => window.saved[0])
    assert.equal(saved.config.theme.fonts.ui, null)
    assert.equal(saved.config.theme.fonts.code, null)
    assert.equal(saved.variants.dark.theme.fonts.ui, null)
    assert.equal(saved.variants.light.theme.fonts.ui, 'Other')
    assert.equal(saved.variants.light.theme.fonts.code, null)
    await page.evaluate(() => {
      window.fonts = [window.fontA]
      window.state.setImportedFonts([window.fontA])
      window.failList = true
      window.finishDelete = null
      window.setConfig((current) => ({
        ...current,
        theme: { ...current.theme, fonts: { ...current.theme.fonts, ui: 'Fixture' } }
      }))
    })
    await page.waitForFunction(
      () => window.state.importedFonts.length === 1 && window.config.theme.fonts.ui === 'Fixture'
    )
    await page.evaluate(() => {
      void window.removeFont(window.fontA)
    })
    await page.waitForFunction(() => typeof window.finishDelete === 'function')
    await page.evaluate(() => window.finishDelete())
    await page.waitForFunction(() => window.state.fontImportError !== null)
    assert.equal(
      await page.evaluate(() => window.config.theme.fonts.ui),
      'Fixture',
      'failed refresh must not guess whether the family remains'
    )
    assert.match(await page.evaluate(() => window.state.fontImportError), /deleted|已删除/i)
    assert.deepEqual(errors, [])
    console.log('Passed: font deletion preserves family, later edits, saved variants and failure state.')
  } finally {
    await browser.close()
  }
} finally {
  rmSync(directory, { recursive: true, force: true })
}
