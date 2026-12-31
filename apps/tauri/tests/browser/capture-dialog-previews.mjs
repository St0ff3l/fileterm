import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { execFileSync, spawn } from 'node:child_process'
import { mkdtempSync, readFileSync, realpathSync, rmSync, writeFileSync } from 'node:fs'
import { createServer } from 'node:http'
import { tmpdir } from 'node:os'
import { extname, join, relative, resolve, sep } from 'node:path'
import { fileURLToPath } from 'node:url'
import { build } from 'vite'
import react from '@vitejs/plugin-react'

const require = createRequire(import.meta.url)
const root = realpathSync(fileURLToPath(new URL('../../../../', import.meta.url)))
const previewDir = join(root, 'docs/quality/region-previews')
const fixturePath = join(root, 'apps/tauri/tests/browser/fixtures/dialog-preview-gallery.tsx')
const tempDir = realpathSync(mkdtempSync(join(tmpdir(), 'fileterm-dialog-previews-')))
const distDir = join(tempDir, 'dist')
const sourceHtml = `<!doctype html><html><head><meta charset="utf-8"><link rel="icon" href="data:,"><style>html,body,#root{width:100%;height:100%;margin:0}body{overflow:auto}</style></head><body><div id="root"></div><script type="module" src="${fixturePath}"></script></body></html>`
writeFileSync(join(tempDir, 'index.html'), sourceHtml)

const workspaceTargets = Object.fromEntries(
  Array.from(
    readFileSync(join(previewDir, 'index.html'), 'utf8').matchAll(
      /data-preview-id="((?:workspace|tools|copilot|server)-[^"]+)"/g
    ),
    ([, id]) => [id, id === 'copilot-delete' ? '.confirm-action-dialog' : '.workspace-preview-region']
  )
)
const inventory = [
  ...new Set(
    execFileSync('rg', ['--files', join(previewDir, 'dark')], { cwd: root, encoding: 'utf8' })
      .trim()
      .split('\n')
      .filter((path) => path.endsWith('.png'))
      .map((path) => path.slice(path.lastIndexOf(sep) + 1).replace(/\.png$/, ''))
      .concat([
        ...Object.keys(workspaceTargets),
        'session-files',
        'session-commands',
        'session-command-list',
        'session-tunnel-list',
        'session-temporary',
        'session-tunnels',
        'container-sudo',
        'batch-command',
        'batch-history',
        'settings-updates',
        'settings-agent',
        'settings-agent-scope',
        'settings-agent-mcp',
        'settings-agent-config',
        'settings-agent-cli',
        'connection-saved',
        'connection-test-error'
      ])
  )
].sort()
assert.equal(inventory.length, 100, `Expected 100 preview images, found ${inventory.length}`)
const onlyIndex = process.argv.indexOf('--only')
const selectedCases = onlyIndex >= 0 ? process.argv.slice(onlyIndex + 1).filter((value) => !value.startsWith('--')) : []
const captureInventory = selectedCases.length ? inventory.filter((name) => selectedCases.includes(name)) : inventory
assert.equal(
  captureInventory.length,
  new Set(selectedCases).size || inventory.length,
  `Unknown preview case in: ${selectedCases.join(', ')}`
)
const indexHtml = readFileSync(join(previewDir, 'index.html'), 'utf8')
const titles = new Map()
for (const article of indexHtml.matchAll(/<article\b[^>]*>([\s\S]*?)<\/article>/g)) {
  const title = article[1]
    .match(/<h2>([\s\S]*?)<\/h2>/)?.[1]
    ?.replace(/<[^>]*>/g, '')
    .trim()
  for (const match of article[1].matchAll(/dark\/([a-z0-9-]+)\.png/g)) titles.set(match[1], title)
}

const captureTargets = {
  ...workspaceTargets,
  'form-control-radius': 'main (full page)',
  'smb-credentials': '.ssh-credentials-modal, .form-dialog',
  'smb-shares': '.form-dialog',
  'container-sudo': '.root-access-entry-modal',
  'root-access': '.root-access-entry-modal',
  'sudo-password': '.sudo-password-prompt-modal',
  'sensitive-input-single': '.sensitive-input-dialog',
  'sensitive-input': '.sensitive-input-dialog',
  'ssh-login': '.ssh-credentials-modal',
  'ssh-keyboard': '.form-dialog',
  'host-verification': '.ssh-host-verification-modal, .form-dialog',
  'host-changed': '.ssh-host-verification-modal, .form-dialog',
  'key-passphrase': '.form-dialog',
  'backup-password': '.backup-password-modal',
  'new-file': '.file-action-modal',
  'rename-file': '.file-action-modal',
  'file-permissions': '.file-permission-dialog',
  'file-conflict': '.conflict-resolution-modal',
  bookmarks: '.path-bookmarks-dialog',
  'bookmarks-saved': '.path-bookmarks-dialog',
  'runtime-tunnel': '.ssh-tunnel-dialog',
  'proxy-profile': '.proxy-edit-modal',
  'tunnel-profile': '.tunnel-edit-modal',
  'command-editor': '.command-dialog',
  'batch-command': '.server-command-batch-dialog',
  'batch-history': '.server-command-batch-dialog',
  'connection-editor': '.ssh-modal',
  'connection-saved': '.ssh-modal',
  'connection-test-error': '.ssh-modal',
  'connection-network': '.ssh-modal',
  'connection-import': '.connection-import-preview',
  'key-import': '.ssh-key-import-dialog',
  'key-note': '.ssh-key-import-dialog',
  'call-detail': '.mcp-call-log-dialog',
  'mcp-approval': '.external-operation-confirmation',
  'delete-confirm': '.confirm-action-dialog',
  'close-confirm': '.confirm-action-dialog',
  'close-confirm-hover': '.confirm-action-dialog',
  'close-confirm-danger-hover': '.confirm-action-dialog',
  'portable-update': '.confirm-action-dialog',
  'file-editor': '.file-editor-modal',
  'connection-manager': '.connection-manager-modal:not(.settings-modal)',
  'command-manager': '.command-manager-modal',
  settings: '.settings-modal',
  'settings-local-terminal': '.settings-modal',
  'settings-security': '.settings-modal',
  'settings-sync': '.settings-modal',
  'settings-agent': '.settings-modal',
  'settings-agent-scope': '.settings-modal',
  'settings-agent-mcp': '.settings-modal',
  'settings-agent-config': '.settings-modal',
  'settings-agent-cli': '.settings-modal',
  'settings-updates': '.settings-modal',
  'settings-ai': '.settings-modal',
  'settings-ai-actions': '.settings-modal',
  'settings-security-actions': '.settings-modal',
  'error-dialog': '.error-boundary-dialog',
  'network-toolbar': '.network-connections-toolbar',
  'network-toolbar-hover': '.network-connections-toolbar',
  'ai-composer': '.ai-preview-shell',
  'session-files': '.session-preview-region',
  'session-commands': '.session-preview-region',
  'session-command-list': '.session-preview-region',
  'session-tunnel-list': '.session-preview-region',
  'session-temporary': '.session-preview-region',
  'session-tunnels': '.session-preview-region'
}

assert.deepEqual(
  inventory.filter((name) => !captureTargets[name]),
  [],
  'Every PNG needs a source-renderer capture target'
)
assert.deepEqual(
  Object.keys(captureTargets).filter((name) => !inventory.includes(name)),
  [],
  'Capture target manifest must match the PNG inventory'
)

await build({
  configFile: false,
  root: tempDir,
  logLevel: 'error',
  plugins: [react()],
  resolve: {
    alias: [
      { find: /^react$/, replacement: require.resolve('react') },
      { find: /^react-dom$/, replacement: require.resolve('react-dom') },
      { find: /^react\/jsx-runtime$/, replacement: require.resolve('react/jsx-runtime') },
      { find: /^react-dom\/client$/, replacement: require.resolve('react-dom/client') }
    ]
  },
  build: { minify: true, outDir: distDir }
})

const contentTypes = {
  '.html': 'text/html; charset=utf-8',
  '.js': 'text/javascript; charset=utf-8',
  '.css': 'text/css; charset=utf-8',
  '.png': 'image/png',
  '.svg': 'image/svg+xml',
  '.woff2': 'font/woff2',
  '.woff': 'font/woff',
  '.ttf': 'font/ttf'
}
const server = createServer((request, response) => {
  const pathname = decodeURIComponent(new URL(request.url, 'http://localhost').pathname)
  const previewPath = pathname.startsWith('/preview/') ? resolve(previewDir, pathname.slice('/preview/'.length)) : null
  const sourcePath =
    pathname.startsWith('/apps/') || pathname.startsWith('/packages/') ? resolve(root, pathname.slice(1)) : null
  const builtPath =
    previewPath || sourcePath ? null : join(distDir, pathname === '/' ? 'index.html' : pathname.replace(/^\//, ''))
  const filePath = previewPath ?? sourcePath ?? builtPath
  const allowedRoot = previewPath ? previewDir : sourcePath ? root : distDir
  const relativePath = relative(allowedRoot, filePath)
  if (!relativePath.startsWith('..') && !relativePath.startsWith(sep)) {
    try {
      const contents = readFileSync(filePath)
      response.writeHead(200, { 'Content-Type': contentTypes[extname(filePath)] || 'application/octet-stream' })
      response.end(contents)
      if (process.env.PREVIEW_DEBUG_HTTP) console.log('200', pathname, contents.byteLength)
      return
    } catch {
      response.writeHead(404).end()
      if (process.env.PREVIEW_DEBUG_HTTP) console.log('404', pathname, filePath)
      return
    }
  }
  try {
    const contents = readFileSync(filePath)
    response.writeHead(200, { 'Content-Type': contentTypes[extname(filePath)] || 'application/octet-stream' })
    response.end(contents)
    if (process.env.PREVIEW_DEBUG_HTTP) console.log('200', pathname, contents.byteLength)
  } catch {
    response.writeHead(404).end()
    if (process.env.PREVIEW_DEBUG_HTTP) console.log('404', pathname, filePath)
  }
})
await new Promise((resolveListen) => server.listen(0, '127.0.0.1', resolveListen))
const base = `http://127.0.0.1:${server.address().port}`
const pythonCapturePath = join(root, 'apps/tauri/tests/browser/capture-dialog-previews.py')
const configPath = join(tempDir, 'capture-config.json')
writeFileSync(
  configPath,
  JSON.stringify({
    base,
    previewDir,
    inventory,
    captureInventory,
    lockOnly: process.argv.includes('--lock-only'),
    partial: captureInventory.length !== inventory.length,
    titles: Object.fromEntries(titles),
    captureTargets
  })
)

try {
  await new Promise((resolveCapture, rejectCapture) => {
    const capture = spawn(process.env.PYTHON || 'python', [pythonCapturePath, configPath], {
      cwd: root,
      stdio: 'inherit'
    })
    capture.once('error', rejectCapture)
    capture.once('close', (code) => {
      if (code === 0) resolveCapture()
      else rejectCapture(new Error(`Preview capture exited with status ${code}`))
    })
  })
} finally {
  await new Promise((resolveClose) => server.close(resolveClose))
  rmSync(tempDir, { recursive: true, force: true })
}
