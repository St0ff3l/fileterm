/* global document, window, createImageBitmap, requestAnimationFrame */
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import { fileURLToPath } from 'node:url'
import { createRequire } from 'node:module'
const require = createRequire(import.meta.url)
const { build } = require(process.env.ESBUILD_MODULE_PATH || 'esbuild')
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')

const root = fileURLToPath(new URL('../../../../', import.meta.url))
const font = (path) =>
  readFileSync(new URL(`../../src/renderer/assets/fonts/text/${path}`, import.meta.url)).toString('base64')
const icon = (path) => readFileSync(new URL(`../../src/renderer/assets/icons/${path}`, import.meta.url), 'utf8')
const dashboard = icon('navigation/material-dashboard.svg')
const shield = icon('security/app-shield.svg')
const heroIcons = [
  ['新建连接', icon('actions/material-add.svg')],
  ['连接管理器', icon('network/material-settings_ethernet.svg')],
  ['本地终端', icon('network/material-terminal.svg')]
]
const heroCss = readFileSync(
  new URL('../../src/renderer/features/workspace/overview-page.css', import.meta.url),
  'utf8'
)
const symbolCss = readFileSync(new URL('../../src/renderer/styles/material-symbols.css', import.meta.url), 'utf8')
const buttonCss = readFileSync(
  new URL('../../src/renderer/components/common/button/button.css', import.meta.url),
  'utf8'
)
const foundations = readFileSync(new URL('../../src/renderer/styles/tokens/foundations.css', import.meta.url), 'utf8')
const bundle = await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
      import React from 'react'
      import {createRoot} from 'react-dom/client'
      import {configuredFontStack, SYSTEM_UI_FONT} from './apps/tauri/src/renderer/app/font-stacks'
      import {Button} from './apps/tauri/src/renderer/components/common/button/button'
      import {DropdownSelect} from './apps/tauri/src/renderer/components/common/dropdown-select/dropdown-select'
      import {AlignedLabel, SidebarAlignedLabel} from './apps/tauri/src/renderer/components/common/icon-label/icon-label'
      import {SegmentedControl} from './apps/tauri/src/renderer/components/common/segmented-control/segmented-control'
      import {SubtabBar} from './apps/tauri/src/renderer/components/common/subtab-bar/subtab-bar'
      import {StableButtonLabel} from './apps/tauri/src/renderer/features/common/stable-button-content'
      window.systemUiStack = configuredFontStack(SYSTEM_UI_FONT, 'ui')
      createRoot(document.getElementById('root')).render(<>
        <div className="row home"><span className="icon" dangerouslySetInnerHTML={{__html:${JSON.stringify(shield)}}}/><SidebarAlignedLabel>代理与隧道</SidebarAlignedLabel></div>
        <div className="row settings"><span className="icon" dangerouslySetInnerHTML={{__html:${JSON.stringify(dashboard)}}}/><SidebarAlignedLabel className="label">界面与概览</SidebarAlignedLabel></div>
        <div className="row control"><span className="icon" dangerouslySetInnerHTML={{__html:${JSON.stringify(shield)}}}/><span>代理与隧道</span></div>
        <Button className="row action" icon={<span className="icon" dangerouslySetInnerHTML={{__html:${JSON.stringify(dashboard)}}}/>}>新建连接</Button>
        {${JSON.stringify(heroIcons)}.map(([title, svg]) =>
          <button key={title} className="row action hero-btn">
            <span className="material-symbols-outlined" dangerouslySetInnerHTML={{__html:svg}}/>
            <AlignedLabel alignTo="button">{title}</AlignedLabel>
          </button>
        )}
        <div className="compact">
          <button className="confirm-action-dialog__button"><StableButtonLabel label="最小化到系统托盘"/></button>
          <SubtabBar value="mcp" options={[{value:'mcp', label:'MCP'}]} />
          <SegmentedControl value="server" options={[{value:'server', label:'普通服务器'}]} />
        </div>
        <div className="compact english">
          <Button>Import Folder</Button>
          <Button>New Folder</Button>
        </div>
        <div className="compact exit">
          <Button className="confirm-action-dialog__button">取消</Button>
          <Button className="confirm-action-dialog__button" variant="danger" reserveLoadingSpace>
            <StableButtonLabel label="直接退出"/>
          </Button>
        </div>
        <div className="compact tools">
          <Button size="panel" disabled>终端</Button>
          <Button size="compact">Copy</Button>
          <DropdownSelect value="skip" options={[{value:'skip',label:'同名跳过'}]} forceCustomMenu hideArrow onChange={()=>{}}/>
        </div>
        <div className="compact fields">
          <DropdownSelect value="gl" options={[{value:'gl',label:'WebGL'}]} forceCustomMenu hideArrow onChange={()=>{}}/>
          <DropdownSelect value="weight" options={[{value:'weight',label:'Regular (400)'}]} forceCustomMenu hideArrow onChange={()=>{}}/>
        </div>
      </>)
    `
  },
  loader: { '.css': 'empty', '.svg': 'text' },
  bundle: true,
  write: false,
  jsx: 'automatic',
  define: { 'process.env.NODE_ENV': '"production"' },
  logLevel: 'silent'
})
const options = { channel: process.env.PLAYWRIGHT_CHANNEL || 'chrome', headless: true }
const browser = await chromium.launch(options)
// Emulating DPR alone leaves Chromium's layout and glyph hinting at the host scale.
const fractional = new Map()
try {
  for (const scale of [1.25, 1.5]) {
    const instance = await chromium.launch({
      ...options,
      args: [`--force-device-scale-factor=${scale}`, '--window-size=900,720']
    })
    fractional.set(scale, instance)
  }
  for (const platform of ['win32', 'linux', 'darwin'])
    for (const scale of platform === 'darwin' ? [2] : [1, 1.25, 1.5, 2]) {
      const clip = { x: 0, y: 0, width: 300, height: 490 }
      const instance = fractional.get(scale)
      const page = instance
        ? await instance.newPage({ viewport: null })
        : await browser.newPage({ viewport: { width: clip.width, height: clip.height }, deviceScaleFactor: scale })
      assert.equal(await page.evaluate(() => window.devicePixelRatio), scale)
      await page.setContent(`<style>
      @font-face { font-family: Inter; src: url(data:font/ttf;base64,${font('inter/Inter-normal-500.ttf')}); font-weight: 500 }
      @font-face { font-family: 'Noto Sans SC'; src: url(data:font/ttf;base64,${font('noto-sans-sc/NotoSansSC-Variable.ttf')}); font-weight: 100 900 }
      @font-face { font-family: ImportedTest; src: url(data:font/ttf;base64,${font('noto-sans-sc/NotoSansSC-Variable.ttf')}); font-weight: 500; ascent-override: 145%; descent-override: 15% }
      @font-face { font-family: 'HarmonyOS Sans'; src: url(data:font/ttf;base64,${font('harmonyos-sans/HarmonyOS_Sans.ttf')}); font-weight: 40 900 }
      @font-face { font-family: 'HarmonyOS Sans SC'; src: url(data:font/ttf;base64,${font('harmonyos-sans/HarmonyOS_Sans_SC.ttf')}); font-weight: 40 900 }
      ${foundations}
      ${buttonCss}
      ${symbolCss}
      ${heroCss}
      body { margin: 0; background: white }
      .row.action { font: 600 var(--button-font-size-lg)/1 var(--font-ui); height: 44px; border: 0; background: white; padding: 0 }
      .ft-btn__icon { display: flex }
      .compact, .compact :is(button, label, .ft-segmented-control__label) { display: flex; align-items: center }
      .compact :is(button, label) { border: none; color: blue; background: white; padding: 0 8px; opacity: 1 }
      .compact:where(:not(.tools)) :is(button, label) { font: 600 12px/1 var(--font-ui); height: 32px }
      .compact .confirm-action-dialog__button { font: 500 var(--dialog-action-font-size)/1 var(--font-ui); height: var(--dialog-action-height) }
      .compact .ft-subtab-bar__tab { font-size: 13px; height: 25px }
      .compact label { height: 28px }
      .compact.english button { font-size: 11px; height: 26px }
      .tools .dropdown-select-trigger { font: 400 var(--control-font-size-sm)/1 var(--font-ui); height: 28px }
      .fields .dropdown-select-trigger { font: 400 var(--control-font-size-md)/1 var(--font-ui); height: 36px }
      .compact input, .stable-button-label-reserve { display: none }
      .stable-button-label { display: grid }
      .row { display: flex; align-items: center; gap: 12px; height: 50px; font: 500 13.5px/1.4 var(--font-ui); }
      .icon { color: red; width: 18px; height: 18px; flex: none; display: flex; align-items: center }
      .icon svg { display: block; width: 18px; height: 18px }
      .row span:not(.icon) { color: blue; white-space: nowrap }
      .row.hero-btn > .material-symbols-outlined { color: red }
      .home span:not(.icon) { overflow: hidden }
      .label { padding: 2px 0; overflow: hidden }
    </style><div id="root"></div>`)
      await page.evaluate((platform) => {
        document.documentElement.lang = 'zh-CN'
        document.documentElement.dataset.platform = platform
        window.fileterm = { platform }
      }, platform)
      await page.addScriptTag({ content: bundle.outputFiles[0].text })
      const action = page.locator('.exit button').first()
      const expectedSize = scale === 1 ? '13px' : fractional.has(scale) ? '12.5px' : '12px'
      assert.equal(await action.evaluate((button) => window.getComputedStyle(button).fontSize), expectedSize)
      assert.deepEqual(
        await page
          .locator('.tools button')
          .evaluateAll((buttons) => buttons.map((b) => window.getComputedStyle(b).fontSize)),
        [expectedSize, scale === 1.25 ? '11.5px' : '11px', scale === 1.25 ? '11.5px' : '11px']
      )
      for (const family of [
        '"HarmonyOS Sans", "HarmonyOS Sans SC"',
        await page.evaluate(() => window.systemUiStack),
        '"Microsoft YaHei"',
        'Inter, "Noto Sans SC"',
        '"Noto Sans SC"',
        'ImportedTest'
      ]) {
        await page.evaluate(async (family) => {
          document.documentElement.style.setProperty('--font-ui', family)
          await document.fonts.load(`500 13.5px ${family}`, '代理与隧道界面概览 Import Folder')
          await document.fonts.ready
          await new Promise((resolve) => requestAnimationFrame(() => requestAnimationFrame(resolve)))
        }, family)
        const baselines = await page
          .locator('.english button i')
          .evaluateAll((markers) =>
            markers.map((marker) => Math.round(marker.getBoundingClientRect().top * window.devicePixelRatio))
          )
        assert.equal(baselines.length, 2)
        assert.equal(baselines[0], baselines[1], `${family} at ${scale}: Import Folder and New Folder differ`)
        if (scale === 2 && family.includes('HarmonyOS Sans')) {
          const exitBaselines = await page.locator('.exit button').evaluateAll((buttons) =>
            buttons.map((button) => {
              const rect = button.getBoundingClientRect()
              const baseline = button.querySelector('i').getBoundingClientRect().top
              return (baseline - rect.top - rect.height / 2) * window.devicePixelRatio
            })
          )
          assert.deepEqual(exitBaselines, [9, 9], `${platform}: 2× HarmonyOS Sans exit dialog baselines`)
        }
        const screenshot = await page.screenshot({ clip })
        const offsets = await page.evaluate(
          async ({ encoded, scale }) => {
            const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${encoded}`)).blob())
            const canvas = document.createElement('canvas')
            canvas.width = bitmap.width
            canvas.height = bitmap.height
            const context = canvas.getContext('2d')
            context.drawImage(bitmap, 0, 0)
            const pixels = context.getImageData(0, 0, bitmap.width, bitmap.height).data
            return [...document.querySelectorAll('.row, .compact button, .compact label')].map((row) => {
              const rect = row.getBoundingClientRect()
              let min = bitmap.height
              let max = -1
              let iconMin = bitmap.height
              let iconMax = -1
              for (let y = Math.floor(rect.top * scale); y < Math.ceil(rect.bottom * scale); y++) {
                for (
                  let x = Math.floor(rect.left * scale);
                  x < Math.min(bitmap.width, Math.ceil(rect.right * scale));
                  x++
                ) {
                  const i = (y * bitmap.width + x) * 4
                  if (pixels[i + 2] > pixels[i] + 40 && pixels[i + 2] > pixels[i + 1] + 40) {
                    min = Math.min(min, y)
                    max = Math.max(max, y)
                  }
                  if (pixels[i] > pixels[i + 1] + 40 && pixels[i] > pixels[i + 2] + 40) {
                    iconMin = Math.min(iconMin, y)
                    iconMax = Math.max(iconMax, y)
                  }
                }
              }
              if (max < 0) throw new Error('Text was not rendered')
              const center = (Math.round(rect.top * scale) + Math.round(rect.bottom * scale)) / 2
              if (row.closest('.compact')) {
                if (!row.querySelector('i[aria-hidden]')) throw new Error(`Missing alignment: ${row.textContent}`)
                return Math.abs((min + max + 1) / 2 - center) / scale
              }
              if (iconMax < 0) throw new Error('Icon was not rendered')
              if (row.classList.contains('hero-btn')) {
                const iconCenter = (iconMin + iconMax + 1) / 2
                if (Math.abs(center - iconCenter) > 0.5)
                  throw new Error(`Icon off center: ${row.textContent} at ${scale}`)
              }
              return Math.abs((min + max - iconMin - iconMax) / 2 / scale)
            })
          },
          { encoded: screenshot.toString('base64'), scale }
        )
        assert.ok(
          offsets.every((offset, index) => index === 2 || offset <= (family.includes('Noto Sans SC') ? 2 : 1.5)),
          `${family} at ${scale}: ${offsets}`
        )
        if (family.includes('HarmonyOS Sans')) {
          const webgl = offsets.at(-2) * scale
          assert.ok(webgl <= 1, `${platform} at ${scale}: WebGL is ${webgl} device pixels off center`)
        }
        if (family === 'ImportedTest') assert.ok(offsets[2] > 1.5, `Control did not expose the issue: ${offsets}`)
        for (const selector of ['.home', '.settings']) {
          const clipped = await page.locator(selector).screenshot()
          await page.addStyleTag({ content: `${selector} span:not(.icon) { overflow: visible !important }` })
          const unclipped = await page.locator(selector).screenshot()
          const bounds = await page.evaluate(
            async (images) => {
              return Promise.all(
                images.map(async (encoded) => {
                  const bitmap = await createImageBitmap(await (await fetch(`data:image/png;base64,${encoded}`)).blob())
                  const canvas = document.createElement('canvas')
                  canvas.width = bitmap.width
                  canvas.height = bitmap.height
                  const context = canvas.getContext('2d')
                  context.drawImage(bitmap, 0, 0)
                  const pixels = context.getImageData(0, 0, bitmap.width, bitmap.height).data
                  let top = bitmap.height,
                    bottom = -1
                  for (let y = 0; y < bitmap.height; y++)
                    for (let x = 0; x < bitmap.width; x++) {
                      const i = (y * bitmap.width + x) * 4
                      if (pixels[i + 2] > pixels[i] + 40 && pixels[i + 2] > pixels[i + 1] + 40) {
                        top = Math.min(top, y)
                        bottom = Math.max(bottom, y)
                      }
                    }
                  return [top, bottom]
                })
              )
            },
            [clipped.toString('base64'), unclipped.toString('base64')]
          )
          assert.ok(
            bounds[0][1] >= 0 && bounds[0].every((value, i) => Math.abs(value - bounds[1][i]) <= 1),
            `${family} at ${scale}: ${selector} label is clipped: ${bounds}`
          )
          await page
            .locator('style')
            .last()
            .evaluate((style) => style.remove())
        }
      }
      await page.close()
    }
  const page = await browser.newPage({ viewport: { width: 320, height: 600 }, deviceScaleFactor: 2 })
  const homeCss = readFileSync(new URL('../../src/renderer/styles/features/home.css', import.meta.url), 'utf8')
  const workspaceCss = readFileSync(
    new URL('../../src/renderer/features/workspace/home-workspace.css', import.meta.url),
    'utf8'
  )
  await page.setContent(`<style>
    @font-face { font-family: Inter; src: url(data:font/ttf;base64,${font('inter/Inter-normal-500.ttf')}); font-weight: 500 }
    @font-face { font-family: 'Noto Sans SC'; src: url(data:font/ttf;base64,${font('noto-sans-sc/NotoSansSC-Variable.ttf')}); font-weight: 100 900 }
    * { box-sizing: border-box }
    body { margin: 0; background: white; font-family: var(--font-ui) }
    button { font: inherit; line-height: 1 }
    ${homeCss}
    ${workspaceCss}
    .home-sidebar { width: 240px; height: 500px }
    .sidebar-nav-link { color: blue }
  </style><aside class="home-sidebar"><div class="sidebar-brand"><h2 class="brand-title">FileTerm</h2><span class="brand-version">v2.3.2-beta.3</span></div><nav class="sidebar-nav"><button class="sidebar-nav-link"><span class="material-symbols-outlined">●</span><span>后台会话</span></button><button class="sidebar-nav-link"><span class="material-symbols-outlined">●</span><span>设置</span></button></nav></aside>`)
  for (const platform of ['darwin', 'win32', 'linux']) {
    const positions = []
    for (const family of ['Inter, "Noto Sans SC"', '"Noto Sans SC"']) {
      await page.evaluate(
        async ({ platform, family }) => {
          document.documentElement.dataset.platform = platform
          document.documentElement.style.setProperty('--font-ui', family)
          await document.fonts.load(`500 13.5px ${family}`, '后台会话设置')
          await document.fonts.ready
        },
        { platform, family }
      )
      positions.push(
        await page
          .locator('.sidebar-nav-link')
          .evaluateAll((rows) => rows.map((row) => row.getBoundingClientRect().top))
      )
      assert.deepEqual(
        await page
          .locator('.sidebar-nav-link')
          .evaluateAll((rows) => rows.map((row) => row.getBoundingClientRect().height)),
        [40, 40],
        `${platform} ${family}: navigation row height changed`
      )
      const clipped = await page.locator('.sidebar-nav').screenshot()
      await page.addStyleTag({
        content: '.home-sidebar .sidebar-nav-link > span:not(.material-symbols-outlined) { overflow: visible }'
      })
      const unclipped = await page.locator('.sidebar-nav').screenshot()
      assert.deepEqual(clipped, unclipped, `${platform} ${family}: navigation label is clipped`)
      await page
        .locator('style')
        .last()
        .evaluate((style) => style.remove())
    }
    assert.deepEqual(positions[0], positions[1], `${platform}: navigation positions change with font`)
  }
  await page.close()
} finally {
  await Promise.all([browser, ...fractional.values()].map((instance) => instance.close()))
}
