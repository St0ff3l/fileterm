import assert from 'node:assert/strict'
import { createRequire } from 'node:module'
import { spawn } from 'node:child_process'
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

const indexHtml = readFileSync(join(previewDir, 'index.html'), 'utf8')
const inventory = Array.from(indexHtml.matchAll(/data-preview-id="([^"]+)"/g), ([, id]) => id).sort()
assert.equal(new Set(inventory).size, inventory.length, 'Duplicate preview ID in index.html')
const workspaceTargets = Object.fromEntries(
  inventory
    .filter((id) => /^(workspace|tools|copilot|server)-/.test(id))
    .map((id) => [
      id,
      id === 'copilot-delete' ||
      id === 'copilot-delete-message' ||
      id.startsWith('workspace-close-') ||
      id.startsWith('workspace-serial-')
        ? '.confirm-action-dialog'
        : '.workspace-preview-region'
    ])
)
const onlyIndex = process.argv.indexOf('--only')
const selectedCases = onlyIndex >= 0 ? process.argv.slice(onlyIndex + 1).filter((value) => !value.startsWith('--')) : []
const captureInventory = selectedCases.length ? inventory.filter((name) => selectedCases.includes(name)) : inventory
assert.equal(
  captureInventory.length,
  new Set(selectedCases).size || inventory.length,
  `Unknown preview case in: ${selectedCases.join(', ')}`
)
const titles = new Map()
for (const article of indexHtml.matchAll(/<article\b[^>]*>([\s\S]*?)<\/article>/g)) {
  const title = article[1]
    .match(/<h2>([\s\S]*?)<\/h2>/)?.[1]
    ?.replace(/<[^>]*>/g, '')
    .trim()
  for (const match of article[1].matchAll(/dark\/([a-z0-9-]+)\.png/g)) titles.set(match[1], title)
}

assert.deepEqual([...titles.keys()].sort(), inventory, 'Gallery image paths must match the preview IDs')

const captureTargets = {
  ...workspaceTargets,
  'serial-quick-loop': '.serial-quick-panel',
  'serial-transfer-picker': '.serial-transfer-panel',
  'workspace-background-pending': '.transfer-strip',
  'home-overview': '.home-workspace',
  'home-card-hover': '.home-workspace',
  'home-quick-hover': '.home-workspace',
  'home-quick-focus': '.home-workspace',
  'home-call-records': '.home-workspace',
  'home-keys-list': '.home-workspace',
  'home-keys-menu': '.home-workspace',
  'home-keys-used': '.home-workspace',
  'home-keys-delete': '.home-workspace',
  'home-keys-failure': '.home-workspace',
  'home-keys-retained': '.home-workspace',
  'home-keys-note': '.home-workspace',
  'home-keys-import': '.home-workspace',
  'home-keys-duplicate': '.home-workspace',
  'home-keys-text': '.home-workspace',
  'home-proxy-stopping': '.home-workspace',
  'home-proxy-rejected': '.home-workspace',
  'home-proxy-pending': '.home-workspace',
  'home-proxy-failed': '.home-workspace',
  'home-proxy-list': '.home-workspace',
  'home-proxy-menu': '.home-workspace',
  'home-proxy-active': '.home-workspace',
  'home-proxy-assign': '.home-workspace',
  'home-proxy-search': '.home-workspace',
  'home-proxy-empty': '.home-workspace',
  'home-proxy-review': '.home-workspace',
  'home-proxy-custom': '.home-workspace',
  'home-proxy-back': '.home-workspace',
  'home-proxy-delete': '.home-workspace',
  'home-proxy-tunnel': '.home-workspace',
  'home-proxy-failure': '.home-workspace',
  'home-proxy-saved': '.home-workspace',
  'home-proxy-stale': '.home-workspace',
  'home-keys-folder': '.home-workspace',
  'home-keys-rename': '.home-workspace',
  'home-keys-expanded': '.home-workspace',
  'home-keys-empty': '.home-workspace',
  'home-keys-create': '.home-workspace',
  'home-keys-collision': '.home-workspace',
  'home-keys-remove': '.home-workspace',
  'home-keys-conflict': '.home-workspace',
  'home-call-masked': '.home-workspace',
  'home-call-detail': '.home-workspace',
  'home-call-copy-failed': '.home-workspace',
  'home-call-params': '.home-workspace',
  'home-call-error': '.home-workspace',
  'home-background': '.home-workspace',
  'home-background-search': '.home-workspace',
  'home-background-empty': '.home-workspace',
  'home-background-sort': '.home-workspace',
  'home-background-close': '.home-workspace',
  'home-approval-pending': '.home-workspace',
  'home-approval-checked': '.home-workspace',
  'home-approval-busy': '.home-workspace',
  'home-approval-cli': '.home-workspace',
  'tool-transfer-home': '.tool-preview',
  'tool-transfer-hover': '.tool-preview',
  'tool-transfer-policy': '.tool-preview',
  'tool-transfer-copy-skip': '.tool-preview',
  'tool-transfer-copy-replace': '.tool-preview',
  'tool-transfer-copy-busy': '.tool-preview',
  'tool-transfer-copy-failed': '.tool-preview',
  'tool-transfer-copy-queued': '.tool-preview',
  'tool-transfer-session': '.tool-preview',
  'tool-transfer-keyboard-session': '.tool-preview',
  'tool-version-home': '.tool-preview',
  'tool-version-hover': '.tool-preview',
  'tool-version-multiple': '.tool-preview',
  'tool-version-offline': '.tool-preview',
  'tool-version-tasks': '.tool-preview',
  'tool-version-filter': '.tool-preview',
  'tasks-active': '.tool-preview',
  'tasks-busy': '.tool-preview',
  'tasks-recovery': '.tool-preview',
  'tasks-resuming': '.tool-preview',
  'tasks-history': '.tool-preview',
  'tasks-clearing': '.tool-preview',
  'tasks-warning': '.tool-preview',
  'tasks-force': '.tool-preview',
  'tasks-discarding': '.tool-preview',
  'tasks-finalizing': '.tool-preview',
  'tasks-mcp': '.transfer-strip',
  'tasks-cli': '.transfer-strip',
  'version-empty': '.svn-workspace',
  'version-git-diff': '.svn-workspace',
  'version-ssh-diff': '.svn-workspace',
  'version-git-inline': '.svn-workspace',
  'version-git-conflict': '.svn-workspace',
  'version-svn-conflict': '.svn-workspace',
  'version-git-partial': '.svn-workspace',
  'version-git-expanded': '.svn-workspace',
  'version-git-history': '.svn-workspace',
  'version-svn-diff': '.svn-workspace',
  'version-svn-repository': '.svn-workspace',
  'version-svn-cli-offer': '.svn-workspace',
  'version-svn-cli-busy': '.svn-workspace',
  'version-svn-cli-failed': '.svn-workspace',
  'version-svn-cli-ready': '.svn-workspace',
  'version-svn-cli-manual': '.svn-workspace',
  'version-svn-preview': '.svn-workspace',
  'version-svn-checkout': '.svn-workspace',
  'version-svn-export': '.svn-workspace',
  'connection-svn': '.ssh-modal',
  'connection-svn-edit': '.ssh-modal',
  'settings-file-icons': '.settings-modal',
  'settings-file-icons-open': '.settings-modal',
  'settings-file-icons-vcs-open': '.settings-modal',
  'settings-file-icons-swapped': '.settings-modal',
  'form-control-radius': 'main (full page)',
  'smb-credentials': '.ssh-credentials-modal, .form-dialog',
  'smb-shares': '.form-dialog',
  'container-sudo': '.root-access-entry-modal',
  'root-access': '.root-access-entry-modal',
  'sudo-password': '.sudo-password-prompt-modal',
  'sensitive-input-single': '.sensitive-input-dialog',
  'sensitive-input': '.sensitive-input-dialog',
  ...Object.fromEntries(
    inventory.filter((id) => id.startsWith('ssh-login')).map((id) => [id, '.ssh-credentials-modal'])
  ),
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
  'bookmarks-remove-busy': '.confirm-action-dialog',
  'bookmarks-remove-failed': '.confirm-action-dialog',
  'runtime-tunnel': '.ssh-tunnel-dialog',
  'proxy-profile': '.proxy-edit-modal',
  'proxy-test-target': '.proxy-edit-modal',
  'tunnel-profile': '.tunnel-edit-modal',
  'command-editor': '.command-dialog',
  'command-draft-no-cr': '.command-form-standalone',
  'batch-command': '.server-command-batch-dialog',
  'batch-preview-resolved': '.server-command-batch-dialog',
  'batch-history': '.server-command-batch-dialog',
  'connection-editor': '.ssh-modal',
  'connection-saved': '.ssh-modal',
  ...Object.fromEntries(
    inventory.filter((id) => id.startsWith('profile-') || id.startsWith('auth-')).map((id) => [id, '.ssh-modal'])
  ),
  'connection-test-error': '.ssh-modal',
  'connection-confirmation-timeout': '.ssh-modal',
  'connection-network': '.ssh-modal',
  'connection-import': '.connection-manager-modal',
  'connection-import-overwrite': '.connection-manager-modal',
  'connection-import-create': '.connection-manager-modal',
  'connection-import-none': '.connection-manager-modal',
  'connection-import-invalid': '.connection-manager-modal',
  'connection-import-busy': '.connection-manager-modal',
  'connection-import-narrow': '.connection-manager-modal',
  'connection-import-scroll': '.connection-manager-modal',
  'key-import': '.ssh-key-import-dialog',
  'key-note': '.ssh-key-import-dialog',
  'call-detail': '.mcp-call-log-dialog',
  'mcp-approval': '.external-operation-confirmation',
  'delete-confirm': '.confirm-action-dialog',
  'close-confirm': '.confirm-action-dialog',
  'close-confirm-hover': '.confirm-action-dialog',
  'close-confirm-danger-hover': '.confirm-action-dialog',
  'portable-update': '.confirm-action-dialog',
  'file-editor-menu-encoding': '.file-editor-window',
  'file-editor-menu-ending': '.file-editor-window',
  'file-editor-menu-language': '.file-editor-window',
  'file-editor-menu-file': '.file-editor-window',
  'file-editor-menu-edit': '.file-editor-window',
  'file-editor-menu-search': '.file-editor-window',
  'file-editor-menu-preferences': '.file-editor-window',
  'file-editor-goto': '.file-editor-window',
  'file-editor-goto-line': '.file-editor-window',
  'file-editor-goto-offset': '.file-editor-window',
  'file-editor-find': '.file-editor-window',
  'file-editor-find-missing': '.file-editor-window',
  'file-editor-find-invalid': '.file-editor-window',
  'file-editor-find-replace': '.file-editor-window',
  'file-editor-find-scope': '.file-editor-window',
  'file-editor-find-partial': '.file-editor-window',
  'file-editor-find-assertion': '.file-editor-window',
  'file-editor-find-applied': '.file-editor-window',
  'file-editor-find-class': '.file-editor-window',
  'file-editor-find-escape': '.file-editor-window',
  'file-editor-find-range': '.file-editor-window',
  'file-editor-find-optional': '.file-editor-window',
  'file-editor-find-flags': '.file-editor-window',
  'file-editor-find-zero': '.file-editor-window',
  'file-editor-dirty': '.file-editor-window',
  'file-editor-saving': '.file-editor-window',
  'file-editor-failure': '.file-editor-window',
  'file-editor-discard': '.file-editor-window',
  'file-editor-read-error': '.file-editor-window',
  'file-editor-read-options': '.file-editor-window',
  'file-editor-read-busy': '.file-editor-window',
  'file-editor': '.file-editor-modal',
  'connection-manager': '.connection-manager-modal:not(.settings-modal)',
  'manage-connection-expanded': '.connection-manager-modal',
  'manage-connection-hover': '.connection-manager-modal',
  'manage-connection-menu': '.connection-manager-modal',
  'manage-connection-delete': '.connection-manager-modal',
  'manage-connection-deleting': '.connection-manager-modal',
  'manage-connection-failure': '.connection-manager-modal',
  'manage-connection-folder': '.connection-manager-modal',
  'manage-connection-rename': '.connection-manager-modal',
  'manage-connection-drawer': '.connection-manager-modal',
  'manage-connection-new': '.connection-manager-modal',
  'manage-connection-search': '.connection-manager-modal',
  'manage-connection-empty': '.connection-manager-modal',
  'manage-connection-sort': '.connection-manager-modal',
  'manage-connection-sorted': '.connection-manager-modal',
  'command-manager': '.command-manager-modal',
  'manage-command-expanded': '.connection-manager-modal',
  'manage-command-hover': '.connection-manager-modal',
  'manage-command-menu': '.connection-manager-modal',
  'manage-command-delete': '.connection-manager-modal',
  'manage-command-deleting': '.connection-manager-modal',
  'manage-command-failure': '.connection-manager-modal',
  'manage-command-folder': '.connection-manager-modal',
  'manage-command-rename': '.connection-manager-modal',
  'manage-command-drawer': '.connection-manager-modal',
  'manage-command-new': '.connection-manager-modal',
  'manage-command-search': '.connection-manager-modal',
  'manage-command-empty': '.connection-manager-modal',
  'manage-command-sort': '.connection-manager-modal',
  'manage-command-sorted': '.connection-manager-modal',
  settings: '.settings-modal',
  'settings-local-terminal': '.settings-modal',
  'settings-security': '.settings-modal',
  'settings-sync': '.settings-modal',
  'settings-sync-conflict': '#root',
  'settings-sync-s3-busy': '.settings-modal',
  'settings-sync-s3-custom': '.settings-modal',
  'settings-sync-s3-r2': '.settings-modal',
  'settings-sync-s3-bitiful': '.settings-modal',
  'settings-sync-password': '.settings-modal',
  'settings-agent': '.settings-modal',
  'settings-agent-full': '.settings-modal',
  'settings-agent-scope': '.settings-modal',
  'settings-agent-profiles': '.settings-modal',
  'settings-agent-mcp': '.settings-modal',
  'settings-agent-config': '.settings-modal',
  'settings-agent-cli': '.settings-modal',
  'settings-agent-copied': '.settings-modal',
  'settings-updates': '.settings-modal',
  'settings-update-route-remove': '.settings-modal',
  'settings-ai': '.settings-modal',
  'settings-ai-clear': '.settings-modal',
  'settings-ai-actions': '.settings-modal',
  'settings-ai-testing': '.settings-modal',
  'settings-ai-delete': '.settings-modal',
  'settings-ai-deleting': '.settings-modal',
  'desktop-rdp-folders-empty': '.remote-desktop',
  'desktop-rdp-folders': '.remote-desktop',
  'desktop-rdp-folders-busy': '.remote-desktop',
  'desktop-rdp-screenshot': '.remote-desktop',
  'desktop-rdp-screenshot-busy': '.remote-desktop',
  'desktop-rdp-clipboard': '.remote-desktop',
  'desktop-rdp-clipboard-files': '.remote-desktop',
  'desktop-rdp-clipboard-push': '.remote-desktop',
  'desktop-rdp-clipboard-download': '.remote-desktop',
  'desktop-vnc-readonly': '.remote-desktop',
  'desktop-rdp-reconnecting': '.remote-desktop',
  'desktop-rdp-status-connecting': '.remote-desktop',
  'desktop-rdp-status-waiting': '.remote-desktop',
  'desktop-rdp-status-stats': '.remote-desktop',
  'desktop-rdp-settings': '.remote-desktop',
  'desktop-rdp-settings-standard': '.remote-desktop',
  'desktop-rdp-settings-readonly': '.remote-desktop',
  'desktop-rdp-settings-graphics': '.remote-desktop',
  'desktop-vnc-settings': '.remote-desktop',
  'desktop-rdp-audio': '.remote-desktop',
  'desktop-rdp-audio-muted': '.remote-desktop',
  'desktop-rdp-audio-zero': '.remote-desktop',
  'desktop-rdp-stats-standard': '.remote-desktop',
  'desktop-rdp-status-retry': '.remote-desktop',
  'desktop-rdp-status-disconnected': '.remote-desktop',
  'desktop-rdp-status-display': '.remote-desktop',
  'desktop-rdp-status-refused': '.remote-desktop',
  'desktop-rdp-status-certificate': '.remote-desktop',
  'dropdown-last-visible': '.dropdown-preview',
  'security-lock-focused': '.session-lock-screen',
  'security-lock-invalid': '.session-lock-screen',
  'settings-ai-auto': '.settings-modal',
  'settings-ai-budget': '.settings-modal',
  'settings-security-remove': '.security-lock-reset-dialog',
  'settings-security-remove-busy': '.security-lock-reset-dialog',
  'settings-security-remove-failed': '.security-lock-reset-dialog',
  'settings-security-reset': '.security-backup-reset-dialog',
  'settings-security-reset-busy': '.security-backup-reset-dialog',
  'settings-security-reset-failed': '.security-backup-reset-dialog',
  'settings-security-actions': '.settings-modal',
  'error-dialog': '.error-boundary-dialog',
  'sockets-listeners': '.network-connections-workspace',
  'sockets-masked': '.network-connections-workspace',
  'sockets-netstat': '.network-connections-workspace',
  'sockets-denied': '.network-connections-workspace',
  'sockets-unsupported': '.network-connections-workspace',
  'sockets-failure': '.network-connections-workspace',
  'sockets-loading': '.network-connections-workspace',
  'sockets-disconnected': '.network-connections-workspace',
  'sockets-narrow': '.network-connections-workspace',
  'process-list': '.process-workspace',
  'process-selected': '.process-workspace',
  'process-filter': '.process-workspace',
  'process-empty': '.process-workspace',
  'process-delayed': '.process-workspace',
  'process-starting': '.process-workspace',
  'process-stopped': '.process-workspace',
  'process-disconnected': '.process-workspace',
  'process-unsupported': '.process-workspace',
  'process-narrow': '.process-workspace',
  'network-toolbar': '.network-connections-toolbar',
  'network-toolbar-hover': '.network-connections-toolbar',
  'ai-composer': '.ai-preview-shell',
  'session-files': '.session-preview-region',
  'session-commands': '.session-preview-region',
  'session-command-param-empty': '.session-preview-region',
  'session-command-param-focus': '.session-preview-region',
  'session-command-param-clear': '.session-preview-region',
  'session-command-param-many': '.session-preview-region',
  'session-command-param-blocked': '.session-preview-region',
  'session-command-list': '.session-preview-region',
  'session-tunnel-delete-confirm': '.confirm-action-dialog',
  'session-tunnel-delete-busy': '.confirm-action-dialog',
  'session-tunnel-delete-failure': '.confirm-action-dialog',
  'session-tunnel-list': '.session-preview-region',
  'session-temporary': '.session-preview-region',
  'session-tunnels': '.session-preview-region'
}

assert.deepEqual(
  inventory.filter((name) => !captureTargets[name]),
  [],
  'Every preview needs a source-renderer capture target'
)
assert.deepEqual(
  Object.keys(captureTargets).filter((name) => !inventory.includes(name)),
  [],
  'Capture target manifest must match the gallery inventory'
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
