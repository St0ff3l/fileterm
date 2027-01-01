/* global window, document */
import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'
import react from '@vitejs/plugin-react'

const require = createRequire(import.meta.url)
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const root = fileURLToPath(new URL('../../../../', import.meta.url))
const directory = mkdtempSync(join(tmpdir(), 'fileterm-log-settings-'))
let browser
try {
  writeFileSync(
    join(directory, 'fixture.tsx'),
    `
import { createRoot } from 'react-dom/client'
import { DiagnosticLogSettings } from ${JSON.stringify(join(root, 'apps/tauri/src/renderer/features/settings/settings-modal/panels/diagnostic-log-settings.tsx'))}
import { FeedbackBubbleViewport } from ${JSON.stringify(join(root, 'apps/tauri/src/renderer/components/common/feedback-bubble/feedback-bubble.tsx'))}
import { messages } from ${JSON.stringify(join(root, 'apps/tauri/src/renderer/i18n.ts'))}
import { DIAGNOSTIC_LOG_CATEGORIES } from ${JSON.stringify(join(root, 'packages/core/src/index.ts'))}
const listeners = new Set()
let preferences = { basicLoggingEnabled: true, diagnosticLogCategories: Object.fromEntries(DIAGNOSTIC_LOG_CATEGORIES.map(name => [name, false])) }
window.rejectNext = false
window.holdReply = false
window.silentSave = false
window.holdRead = false
window.failRead = false
window.readsDone = 0
window.saveReplies = 0
window.requests = []
const desktopApi = {
  getUiPreferences: async () => {
    const snapshot = preferences
    if (window.holdRead) await new Promise(resolve => { window.releaseRead = resolve })
    window.readsDone++
    if (window.failRead) throw new Error('read unavailable')
    return snapshot
  },
  onUiPreferencesChanged: listener => { listeners.add(listener); return () => listeners.delete(listener) },
  setUiPreferences: async input => {
    window.requests.push(input)
    await new Promise(resolve => setTimeout(resolve, 50))
    if (window.rejectNext) { window.rejectNext = false; throw new Error('storage unavailable') }
    preferences = { ...preferences, ...input, diagnosticLogCategories: { ...preferences.diagnosticLogCategories, ...input.diagnosticLogCategories } }
    const snapshot = preferences
    if (!window.silentSave) for (const listener of listeners) listener(snapshot)
    if (window.holdReply) await new Promise(resolve => { window.releaseSave = resolve })
    window.saveReplies++
    return snapshot
  }
}
window.externalUpdate = () => {
  preferences = { ...preferences, basicLoggingEnabled: true, diagnosticLogCategories: { ...preferences.diagnosticLogCategories, performance: true } }
  for (const listener of listeners) listener(preferences)
}
window.emitStale = () => { for (const listener of listeners) listener({ ...preferences, basicLoggingEnabled: !preferences.basicLoggingEnabled }) }
window.changeExternal = value => {
  preferences = { ...preferences, basicLoggingEnabled: value }
  for (const listener of listeners) listener(preferences)
}
const reactRoot = createRoot(document.getElementById('root'))
window.resetPreferences = () => { preferences = { basicLoggingEnabled: true, diagnosticLogCategories: Object.fromEntries(DIAGNOSTIC_LOG_CATEGORIES.map(name => [name, false])) } }
window.showLocale = locale => reactRoot.render(<><DiagnosticLogSettings key={locale} desktopApi={desktopApi} t={messages[locale]} /><FeedbackBubbleViewport /></>)
window.swapApi = () => reactRoot.render(<><DiagnosticLogSettings key="enUS" desktopApi={{...desktopApi}} t={messages.enUS} /><FeedbackBubbleViewport /></>)
window.showLocale('enUS')
`
  )
  await build({
    configFile: false,
    plugins: [react()],
    define: { 'process.env.NODE_ENV': '"production"' },
    resolve: { alias: { react: join(root, 'node_modules/react'), 'react-dom': join(root, 'node_modules/react-dom') } },
    build: {
      outDir: join(directory, 'dist'),
      lib: {
        entry: join(directory, 'fixture.tsx'),
        name: 'LogSettings',
        formats: ['iife'],
        fileName: () => 'bundle.js'
      }
    },
    logLevel: 'error'
  })
  browser = await chromium.launch({ headless: true, executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH })
  const page = await browser.newPage()
  const errors = []
  page.on('pageerror', (error) => errors.push(error.message))
  await page.setContent('<div id="root"></div>')
  for (const file of ['tokens/foundations.css', 'tokens/semantic.css', 'features/common-controls.css']) {
    await page.addStyleTag({ path: join(root, 'apps/tauri/src/renderer/styles', file) })
  }
  for (const theme of ['fileterm-dark.css', 'fileterm-light.css']) {
    await page.addStyleTag({ path: join(root, 'assets/styles/tokens', theme) })
  }
  await page.addStyleTag({
    content:
      '* { box-sizing: border-box; } body { margin: 16px; background: var(--surface-panel); color: var(--text-primary); font-family: var(--font-ui); }'
  })
  for (const file of readdirSync(join(directory, 'dist')).filter((file) => file.endsWith('.css'))) {
    await page.addStyleTag({ path: join(directory, 'dist', file) })
  }
  await page.addStyleTag({
    path: join(root, 'apps/tauri/src/renderer/features/settings/settings-modal/panels/diagnostic-log-settings.css')
  })
  await page.addScriptTag({ content: readFileSync(join(directory, 'dist/bundle.js'), 'utf8') })
  await page.waitForSelector('input:not(:disabled)')
  assert.equal(await page.getByRole('checkbox').count(), 16)
  const basic = page.getByRole('checkbox', { name: 'Basic logs', exact: true })
  const feedbackAlert = page.locator('[data-feedback-notice-id][role="alert"]')
  assert.equal(await basic.isChecked(), true)
  await basic.click()
  await page.waitForFunction(() => !document.querySelector('input').disabled)
  assert.equal(await basic.isChecked(), false)
  assert.deepEqual(await page.evaluate(() => window.requests), [{ basicLoggingEnabled: false }])
  await page.evaluate(() => window.showLocale('zhCN'))
  await page.waitForSelector('input:not(:disabled)')
  assert.equal(await page.getByRole('checkbox', { name: '基础日志', exact: true }).isChecked(), false)
  await page.evaluate(() => window.showLocale('enUS'))
  await page.waitForSelector('input:not(:disabled)')
  await page.evaluate(() => {
    window.rejectNext = true
  })
  await basic.click()
  await feedbackAlert.waitFor()
  assert.equal(await basic.isChecked(), false)
  await feedbackAlert.getByRole('button').click()
  await feedbackAlert.waitFor({ state: 'hidden' })
  await page.evaluate(() => {
    window.requests = []
  })
  assert.equal(await page.getByRole('checkbox', { name: 'Connections & protocols', exact: true }).isChecked(), false)
  assert.equal(await page.getByRole('checkbox', { name: 'Performance & stalls', exact: true }).isChecked(), false)
  await page.getByRole('checkbox', { name: 'Connections & protocols', exact: true }).click()
  await page.waitForFunction(() => !document.querySelector('input').disabled)
  assert.equal(await page.getByRole('checkbox', { name: 'Connections & protocols', exact: true }).isChecked(), true)
  assert.deepEqual(await page.evaluate(() => window.requests), [{ diagnosticLogCategories: { connection: true } }])
  const desktop = page.getByRole('checkbox', { name: 'Remote desktop (RDP / VNC)', exact: true })
  assert.equal(await desktop.isChecked(), false)
  await desktop.click()
  await page.waitForFunction(() => !document.querySelector('input').disabled)
  assert.equal(await desktop.isChecked(), true)
  assert.deepEqual((await page.evaluate(() => window.requests)).at(-1), { diagnosticLogCategories: { desktop: true } })
  await page.evaluate(() => {
    window.rejectNext = true
  })
  await page.getByRole('checkbox', { name: 'Performance & stalls', exact: true }).click()
  await feedbackAlert.waitFor()
  assert.equal(await page.getByRole('checkbox', { name: 'Performance & stalls', exact: true }).isChecked(), false)
  await page.evaluate(() => window.externalUpdate())
  await page.waitForFunction(() =>
    [...document.querySelectorAll('.diagnostic-log-grid label')].some(
      (label) => label.title === 'Performance & stalls' && label.querySelector('input').checked
    )
  )
  assert.equal(await basic.isChecked(), true)
  await page.evaluate(() => {
    window.holdReply = true
  })
  await basic.click()
  await page.waitForFunction(() => typeof window.releaseSave === 'function')
  await page.evaluate(() => window.externalUpdate())
  await page.waitForFunction(() => document.querySelector('input').checked)
  await page.evaluate(() => {
    window.holdReply = false
    window.releaseSave()
  })
  await page.waitForFunction(() => !document.querySelector('input').disabled)
  assert.equal(await basic.isChecked(), true, 'a late save reply must not replace a newer preference event')
  const staleRead = await page.evaluate(() => {
    const count = window.readsDone
    window.emitStale()
    return count
  })
  await page.waitForFunction((count) => window.readsDone > count, staleRead)
  assert.equal(await basic.isChecked(), true, 'an old event payload must not replace the latest persisted value')
  await page.evaluate(() => {
    window.holdRead = true
    window.emitStale()
  })
  await page.waitForFunction(() => typeof window.releaseRead === 'function')
  await page.evaluate(() => {
    window.holdRead = false
    window.changeExternal(false)
  })
  await page.waitForFunction(() => !document.querySelector('input').checked)
  const heldRead = await page.evaluate(() => {
    const count = window.readsDone
    window.releaseRead()
    return count
  })
  await page.waitForFunction((count) => window.readsDone > count, heldRead)
  assert.equal(await basic.isChecked(), false, 'an older read must not replace a later refresh')
  await page.evaluate(() => {
    window.failRead = true
    window.emitStale()
  })
  await page.locator('.diagnostic-log-settings .modal-error').waitFor()
  await page.evaluate(() => {
    window.failRead = false
    window.changeExternal(true)
  })
  await page.locator('.diagnostic-log-settings .modal-error').waitFor({ state: 'detached' })
  assert.equal(await basic.isChecked(), true, 'a later successful refresh recovers from a read error')
  await page.evaluate(() => {
    window.holdRead = true
    window.emitStale()
  })
  await page.waitForFunction(() => typeof window.releaseRead === 'function')
  await page.evaluate(() => {
    window.holdRead = false
    window.silentSave = true
  })
  await basic.click()
  await page.waitForFunction(() => !document.querySelector('input').disabled)
  assert.equal(await basic.isChecked(), false)
  const preSaveRead = await page.evaluate(() => {
    const count = window.readsDone
    window.releaseRead()
    return count
  })
  await page.waitForFunction((count) => window.readsDone > count, preSaveRead)
  assert.equal(await basic.isChecked(), false, 'a read started before a successful save must not restore old state')
  await page.evaluate(() => {
    window.silentSave = false
    window.changeExternal(true)
  })
  await page.waitForFunction(() => document.querySelector('input').checked)

  await page.evaluate(() => {
    window.holdReply = true
    window.releaseSave = undefined
  })
  await basic.click()
  await page.waitForFunction(() => typeof window.releaseSave === 'function')
  await page.evaluate(() => {
    window.holdReply = false
    window.swapApi()
  })
  await page.waitForFunction(
    () => !document.querySelector('input').disabled && !document.querySelector('input').checked
  )
  await basic.click()
  await page.waitForFunction(() => !document.querySelector('input').disabled && document.querySelector('input').checked)
  const replyCount = await page.evaluate(() => {
    const count = window.saveReplies
    window.releaseSave()
    return count
  })
  await page.waitForFunction((count) => window.saveReplies > count, replyCount)
  await page.evaluate(
    () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
  )
  assert.equal(await basic.isChecked(), true, 'a previous API instance must not overwrite the new instance')
  await page.evaluate(() => window.resetPreferences())
  for (const locale of ['zhCN', 'enUS']) {
    await page.evaluate((locale) => window.showLocale(locale), locale)
    for (const [width, columns] of [
      [960, 3],
      [600, 2],
      [360, 1]
    ]) {
      await page.setViewportSize({ width, height: 900 })
      const layout = await page.locator('.diagnostic-log-grid').evaluate((grid) => ({
        columns: window.getComputedStyle(grid).gridTemplateColumns.split(' ').length,
        height: grid.firstElementChild.getBoundingClientRect().height,
        overflow: grid.scrollWidth > grid.clientWidth
      }))
      assert.equal(layout.columns, columns)
      assert.ok(layout.height <= 42, 'single-line cards stay compact')
      assert.equal(layout.overflow, false)
      assert.equal(
        await page
          .locator('.diagnostic-log-card-label')
          .evaluateAll((labels) => labels.some((label) => label.scrollWidth > label.clientWidth)),
        false
      )
    }
    if (process.env.FILETERM_LOG_SETTINGS_SCREENSHOT_DIR) {
      await page.setViewportSize({ width: 960, height: 640 })
      for (const theme of ['fileterm-dark', 'fileterm-light']) {
        await page.evaluate((theme) => {
          document.documentElement.dataset.theme = theme
        }, theme)
        await page.evaluate(
          () => new Promise((resolve) => window.requestAnimationFrame(() => window.requestAnimationFrame(resolve)))
        )
        await page.screenshot({
          path: join(process.env.FILETERM_LOG_SETTINGS_SCREENSHOT_DIR, theme + '-' + locale + '.png')
        })
      }
    }
  }
  assert.deepEqual(errors, [])
  console.log(
    'Basic logs and 15 detail categories: defaults, saved toggle restore, independent partial saves, failure rollback, external update, and compact 3/2/1-column layout passed.'
  )
} finally {
  await browser?.close()
  rmSync(directory, { recursive: true, force: true })
}
