/* global window */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { basename, join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { createServer } from 'vite'

const require = createRequire(import.meta.url)
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const root = fileURLToPath(new URL('../../', import.meta.url))
const directory = mkdtempSync(join(root, '.standalone-small-screen-'))
writeFileSync(
  join(directory, 'index.html'),
  `<style>html,body,#root{width:100%;height:100%;margin:0;overflow:hidden}</style><div id="root"></div><script type="module" src="/tests/browser/fixtures/dialog-preview-gallery.tsx"></script>`
)
const server = await createServer({ root, server: { host: '127.0.0.1', port: 0, hmr: false }, clearScreen: false })
let browser
try {
  await server.listen()
  browser = await chromium.launch({ headless: true, channel: process.env.PLAYWRIGHT_CHANNEL })
  const page = await browser.newPage({ viewport: { width: 800, height: 500 }, reducedMotion: 'reduce' })
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.goto(`http://127.0.0.1:${server.httpServer.address().port}/${basename(directory)}/index.html`)
  await page.waitForFunction(() => typeof window.renderPreview === 'function')
  for (const viewport of [
    { width: 1073, height: 546 },
    { width: 800, height: 500 }
  ]) {
    await page.setViewportSize(viewport)
    for (const name of ['connection-standalone', 'proxy-standalone', 'tunnel-standalone', 'command-standalone']) {
      await page.evaluate((name) => window.renderPreview(name, 'dark', 'pill'), name)
      await page.waitForTimeout(200)
      const checkLayout = async (section) => {
        const metrics = await page.locator('.connection-form-window').evaluate((element) => {
          const bounds = element.getBoundingClientRect()
          const actions = [...element.querySelectorAll('.form-actions button, .ssh-actions button')].filter(
            (button) => button.getBoundingClientRect().width
          )
          return {
            horizontalOverflow: element.scrollWidth > element.clientWidth + 1,
            footerButtons: actions.length,
            visible: actions.every((button) => {
              const rect = button.getBoundingClientRect()
              return (
                rect.left >= bounds.left - 1 &&
                rect.right <= bounds.right + 1 &&
                rect.top >= bounds.top - 1 &&
                rect.bottom <= bounds.bottom + 1
              )
            })
          }
        })
        assert.equal(
          metrics.horizontalOverflow,
          false,
          `${name} ${section} ${JSON.stringify(viewport)} horizontal overflow`
        )
        assert.ok(
          metrics.footerButtons > 0 && metrics.visible,
          `${name} ${section} ${JSON.stringify(viewport)} ${JSON.stringify(metrics)}`
        )
      }
      await checkLayout('initial')
      const tabs = page.locator('.ssh-modal-nav button')
      for (let index = 0; index < (await tabs.count()); index++) {
        await tabs.nth(index).click()
        await checkLayout(await tabs.nth(index).innerText())
      }
    }
  }
  assert.deepEqual(errors, [])
  console.log('Standalone connection, proxy, tunnel and command forms fit both small viewports.')
} finally {
  await browser?.close()
  await server.close()
  rmSync(directory, { recursive: true, force: true })
}
