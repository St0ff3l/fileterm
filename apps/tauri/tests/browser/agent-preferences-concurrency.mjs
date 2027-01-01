// Run with ESBUILD_MODULE_PATH and PLAYWRIGHT_MODULE_PATH when tools are not installed locally.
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
const directory = mkdtempSync(join(tmpdir(), 'fileterm-agent-prefs-'))
const root = fileURLToPath(new URL('../../../../', import.meta.url))
await build({
  stdin: {
    resolveDir: root,
    loader: 'tsx',
    contents: `
import React from 'react'
import {createRoot} from 'react-dom/client'
import {useAgentSettingsController} from './apps/tauri/src/renderer/features/settings/settings-modal/controller/agent'
window.calls = []; window.listeners = new Set(); window.hold = false
window.broadcast = prefs => { for (const listener of window.listeners) listener({mcpAgent:prefs}) }
window.server = { connectionScope: 'selected-connections', operationPolicy: 'read-only', allowedProfileIds: ['profile'] }
const api = {
  getMcpAgentSetup: async () => ({}), getConnectionLibrary: async () => ({profiles: []}),
  onUiPreferencesChanged: callback => { window.listeners.add(callback); return () => window.listeners.delete(callback) },
  setUiPreferences: patch => {
    window.calls.push(patch); window.server = {...window.server, ...patch.mcpAgent};
    const snapshot = {mcpAgent: {...window.server}}
    return window.hold ? new Promise((resolve, reject) => { window.finish = () => resolve(snapshot); window.fail = reject }) : Promise.resolve(snapshot)
  }
}
function Harness() {
 const [mcpAgentPreferences, setMcpAgentPreferences] = React.useState({connectionScope:'all-saved-connections',operationPolicy:'read-only',allowedProfileIds:[]})
 const [mcpAgentOperation, setMcpAgentOperation] = React.useState(null)
 const [mcpAgentMessage, setMcpAgentMessage] = React.useState(null)
 const [mcpAgentSetup, setMcpAgentSetup] = React.useState(null)
 const [mcpAgentProfiles, setMcpAgentProfiles] = React.useState([])
 const [mcpAgentProfileSearch, setMcpAgentProfileSearch] = React.useState('')
 const [agentSubTab, setAgentSubTab] = React.useState('mcp')
 const state = { activeTab:'agent', desktopApi:api, mcpAgentPreferences, setMcpAgentPreferences, mcpAgentOperation, setMcpAgentOperation,
  mcpAgentMessage, setMcpAgentMessage, mcpAgentSetup, setMcpAgentSetup, mcpAgentProfiles, setMcpAgentProfiles,
  mcpAgentProfileSearch, setMcpAgentProfileSearch, agentSubTab, setAgentSubTab }
 window.controller = useAgentSettingsController({state})
 React.useEffect(() => api.onUiPreferencesChanged(preferences => setMcpAgentPreferences(preferences.mcpAgent)), [])
 return null
}
createRoot(document.getElementById('root')).render(<React.StrictMode><Harness /></React.StrictMode>)
`
  },
  bundle: true,
  outfile: join(directory, 'bundle.js'),
  jsx: 'automatic',
  logLevel: 'silent'
})
const browser = await chromium.launch({ headless: true, channel: process.env.PLAYWRIGHT_CHANNEL })
try {
  const page = await browser.newPage()
  await page.route('http://localhost:31367/', (route) =>
    route.fulfill({ contentType: 'text/html', body: '<html><body><div id="root"></div></body></html>' })
  )
  await page.goto('http://localhost:31367/')
  await page.addScriptTag({ content: readFileSync(join(directory, 'bundle.js'), 'utf8') })
  await page.waitForFunction(() => window.controller && window.controller.mcpAgentOperation === null)
  await page.evaluate(() => window.controller.saveMcpAgentPreferences({ operationPolicy: 'basic-safe-operations' }))
  await page.waitForFunction(() => window.calls.length === 1 && window.controller.mcpAgentOperation === null)
  assert.deepEqual(await page.evaluate(() => window.calls[0]), {
    mcpAgent: { operationPolicy: 'basic-safe-operations' }
  })
  assert.deepEqual(await page.evaluate(() => window.controller.mcpAgentPreferences), {
    connectionScope: 'selected-connections',
    operationPolicy: 'basic-safe-operations',
    allowedProfileIds: ['profile']
  })
  await page.evaluate(() => {
    window.hold = true
    window.controller.saveMcpAgentPreferences({ operationPolicy: 'read-only' })
  })
  await page.waitForFunction(() => window.calls.length === 2)
  await page.evaluate(() => {
    window.server.connectionScope = 'all-saved-connections'
    window.broadcast({ ...window.server })
    window.finish()
  })
  await page.waitForFunction(() => window.controller.mcpAgentOperation === null)
  assert.equal(
    await page.evaluate(() => window.controller.mcpAgentPreferences.connectionScope),
    'all-saved-connections',
    'late save response cannot restore an older scope'
  )
  await page.evaluate(() => {
    window.controller.saveMcpAgentPreferences({ operationPolicy: 'full-access' })
  })
  await page.waitForFunction(() => window.calls.length === 3)
  await page.evaluate(() => {
    window.server = { ...window.server, connectionScope: 'selected-connections', operationPolicy: 'read-only' }
    window.broadcast({ ...window.server })
    window.fail(new Error('save failed'))
  })
  await page.waitForFunction(() => window.controller.mcpAgentOperation === null)
  assert.equal(
    await page.evaluate(() => window.controller.mcpAgentPreferences.connectionScope),
    'selected-connections',
    'failed save cannot roll back a newer scope'
  )
  assert.equal(await page.evaluate(() => window.controller.mcpAgentPreferences.operationPolicy), 'read-only')
  await page.evaluate(() => {
    window.controller.saveMcpAgentPreferences({ operationPolicy: 'full-access' })
  })
  await page.waitForFunction(() => window.calls.length === 4)
  await page.evaluate(() => window.fail(new Error('save failed again')))
  await page.waitForFunction(() => window.controller.mcpAgentOperation === null)
  assert.equal(
    await page.evaluate(() => window.controller.mcpAgentPreferences.operationPolicy),
    'read-only',
    'failed save without a newer event restores the previous value'
  )
  console.log('agent preference partial save passed')
} finally {
  await browser.close()
  rmSync(directory, { recursive: true, force: true })
}
