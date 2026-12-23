import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import { Children, isValidElement } from 'react'
import * as jsxRuntime from 'react/jsx-runtime'
import ts from 'typescript'

const t = {
  download: 'Download',
  downloadChooseLocalDirectory: 'Choose a folder',
  downloadMore: 'Download...',
  downloadToLocalFolder: 'Download to Current Local Folder',
  open: 'Open',
  previewEditRemoteFile: 'Preview / Edit Remote File'
}

function load(path, modules = {}) {
  const exports = {}
  const source = readFileSync(new URL(`../../src/renderer/${path}`, import.meta.url), 'utf8')
  vm.runInNewContext(
    ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, jsx: ts.JsxEmit.ReactJSX }
    }).outputText,
    {
      exports,
      window: { fileterm: { isDesktop: true } },
      require: (name) => {
        if (name in modules) return modules[name]
        if (name === 'react')
          return { useEffect() {}, useEffectEvent: (callback) => callback, useRef: (current) => ({ current }) }
        if (name === 'react/jsx-runtime') return jsxRuntime
        if (name.endsWith('/app-utils')) return { WINDOWS_DRIVES_PATH: 'fileterm://windows-drives' }
        if (name.endsWith('/i18n')) return { t }
        return new Proxy({}, { get: (_target, key) => key })
      }
    }
  )
  return exports
}

const { useFileOperationsTransfers } = load('hooks/file-operations-transfers.ts')
const { FileManagerToolbar } = load('features/files/file-manager-toolbar.tsx')
const { FileContextMenu } = load('features/files/file-context-menu.tsx')
const { FileManagerContextMenuHost } = load('features/files/file-manager-context-menu-host.tsx', {
  './path-bookmark-provider': { useAddPathBookmark: () => () => {} },
  './file-context-menu': { FileContextMenu }
})

test('only the main workspace subscribes to native drops and completed downloads', () => {
  const subscriptions = []
  const transfers = load('hooks/file-operations-transfers.ts', {
    react: { useEffect: (effect) => effect(), useEffectEvent: (callback) => callback },
    '../lib/app-events': {
      APP_EVENT: { tauriNativeDrop: 'drop' },
      onAppEvent: (name) => subscriptions.push(name)
    }
  })
  const desktopApi = { isDesktop: true, onTransferUpdate: () => subscriptions.push('transfer') }
  transfers.useFileOperationsTransfers({ desktopApi, isMainWorkspaceWindow: false }, {})
  assert.deepEqual(subscriptions, [])
  transfers.useFileOperationsTransfers({ desktopApi, isMainWorkspaceWindow: true }, {})
  assert.deepEqual(subscriptions, ['drop', 'transfer'])
})

function fixture({ isDesktop = true, chosen = '/chosen', localPath = '/shown' } = {}) {
  const calls = []
  const { handleDownloadFiles } = useFileOperationsTransfers(
    {
      desktopApi: {
        isDesktop,
        selectLocalDirectory: async (path) => {
          calls.push(['pick', path])
          return chosen
        },
        downloadRemotePath: async (_tab, path, type, destination, options) => {
          calls.push(['download', path, type, destination, options?.conflictPolicy])
        }
      },
      localPath,
      activeTab: { id: 'tab' },
      ensureActiveRemoteSessionConnected: () => true,
      onBusyChange() {},
      onApplySnapshot() {},
      onStatusMessage: (message) => calls.push(['status', message]),
      reportStatusError: (_scope, error) => calls.push(['error', error])
    },
    { openLocalDirectory: async (directory) => calls.push(['open', directory]) }
  )

  return {
    calls,
    handleDownloadFiles,
    async download(destination) {
      handleDownloadFiles(
        [
          { name: '..', path: '/', type: 'folder' },
          { name: 'test', path: '/test', type: 'file' }
        ],
        destination
      )
      await new Promise(setImmediate)
    }
  }
}

test('direct download uses the displayed folder and skips existing local names', async () => {
  const f = fixture()
  await f.download()
  assert.deepEqual(f.calls, [['download', '/test', 'file', '/shown', 'skip']])
  const drives = fixture({ localPath: 'fileterm://windows-drives' })
  await drives.download()
  assert.deepEqual(drives.calls, [['status', 'Choose a folder']])
})

test('Download... only queues a transfer after choosing a folder and skips existing names', async () => {
  const f = fixture()
  await f.download(null)
  assert.deepEqual(f.calls, [
    ['pick', '/shown'],
    ['download', '/test', 'file', '/chosen', 'skip'],
    ['open', '/chosen']
  ])

  const canceled = fixture({ chosen: null })
  await canceled.download(null)
  assert.deepEqual(canceled.calls, [['pick', '/shown']])
})

const dotfile = { name: '.zshrc', type: 'file', path: '/home/remote/.zshrc' }

function findButton(node, label) {
  if (!isValidElement(node)) return undefined
  if (node.type === 'button' && node.props['aria-label'] === label) return node.props
  for (const child of Children.toArray(node.props.children)) {
    const match = findButton(child, label)
    if (match) return match
  }
}

test('the file toolbar opens a remote dotfile in the editor and prompts separately for download', async () => {
  const home = '/Users/macbook'
  const { calls, handleDownloadFiles } = fixture({ chosen: null, localPath: home })
  const toolbar = FileManagerToolbar({
    activeSession: { remotePath: '/home/remote' },
    activeView: 'file',
    canUseRemoteFiles: true,
    selectedRemoteItems: [dotfile],
    onOpenRemoteItem: (item) => calls.push(['open-remote', item.path]),
    onDownloadFiles: handleDownloadFiles
  })
  findButton(toolbar, t.previewEditRemoteFile).onClick()
  assert.deepEqual(calls, [['open-remote', dotfile.path]])
  findButton(toolbar, t.downloadMore).onClick()
  await new Promise(setImmediate)
  assert.deepEqual(calls, [
    ['open-remote', dotfile.path],
    ['pick', home]
  ])
})

test('the remote file menu retains quick download when the local folder is visible', () => {
  const calls = []
  const props = {
    canDownloadContextItems: true,
    canOpenContextItem: true,
    contextMenu: { pane: 'remote', x: 0, y: 0 },
    contextRemoteItem: dotfile,
    contextRemoteSelection: [dotfile],
    localPath: '/Users/macbook',
    onClose() {},
    onDownloadFiles: (_items, directory) => calls.push(['download', directory]),
    onOpenContextTarget: () => calls.push(['preview'])
  }
  const visible = FileContextMenu(FileManagerContextMenuHost({ ...props, localPaneVisible: true }).props).props.items
  visible.find(({ label }) => label === t.previewEditRemoteFile).action()
  visible.find(({ label }) => label === t.downloadMore).action()
  visible.find(({ label }) => label === t.downloadToLocalFolder).action()
  assert.deepEqual(calls, [['preview'], ['download', null], ['download', undefined]])

  const hidden = FileContextMenu(FileManagerContextMenuHost({ ...props, localPaneVisible: false }).props).props.items
  assert.ok(hidden.some(({ label }) => label === t.downloadMore))
  assert.ok(!hidden.some(({ label }) => label === t.downloadToLocalFolder))
})

test('drop targets use their explicit directory and the browser does not use a native picker', async () => {
  const drop = fixture()
  await drop.download('/drop')
  assert.deepEqual(drop.calls, [
    ['download', '/test', 'file', '/drop', undefined],
    ['open', '/drop']
  ])

  const browser = fixture({ isDesktop: false })
  await browser.download()
  assert.deepEqual(browser.calls, [['download', '/test', 'file', '', undefined]])
})
