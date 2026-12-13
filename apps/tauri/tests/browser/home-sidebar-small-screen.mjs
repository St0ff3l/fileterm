import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { fileURLToPath } from 'node:url'

const require = createRequire(import.meta.url)
const { chromium, webkit } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const engine = process.env.PLAYWRIGHT_ENGINE === 'webkit' ? webkit : chromium
const browser = await engine.launch({ headless: true, executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH })
try {
  const page = await browser.newPage({ viewport: { width: 800, height: 500 } })
  await page.setContent(`<style>html, body { height: 100%; margin: 0; --window-tabbar-height: 48px; }</style>
    <main class="home-workspace"><header></header><aside class="home-sidebar">
      <div class="sidebar-brand">FileTerm</div><div class="home-sidebar__nav-region"><nav class="sidebar-nav">
      ${Array.from({ length: 9 }, (_, i) => `<button class="sidebar-nav-link">item ${i}</button>`).join('')}
      </nav></div><div class="sidebar-footer"><button class="sidebar-nav-link">footer</button></div>
    </aside><section class="home-main-content"></section></main>`)
  await page.addStyleTag({
    path: fileURLToPath(new URL('../../src/renderer/styles/features/home.css', import.meta.url))
  })
  const nav = page.locator('.sidebar-nav')
  assert.equal(await nav.evaluate((element) => element.scrollHeight > element.clientHeight), true)
  const lastItem = nav.getByRole('button', { name: 'item 8' })
  await lastItem.click()
  assert.equal(
    await lastItem.evaluate((element) => {
      const button = element.getBoundingClientRect()
      const container = element.closest('.sidebar-nav').getBoundingClientRect()
      return button.top >= container.top && button.bottom <= container.bottom
    }),
    true
  )
  assert.equal(
    await page
      .locator('.sidebar-footer')
      .evaluate((element, height) => element.getBoundingClientRect().bottom <= height, 500),
    true
  )
  console.log('Small sidebar keeps navigation scrollable and the footer visible.')
} finally {
  await browser.close()
}
