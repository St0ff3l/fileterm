import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import { Children, isValidElement } from 'react'
import * as jsxRuntime from 'react/jsx-runtime'
import ts from 'typescript'

const t = {
  normalDownload: 'Standard Download',
  upload: 'Upload',
  downloadChooseFolder: 'Choose Destination',
  downloadToSystem: 'Downloads',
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
  if (path === 'hooks/file-operations-transfers.ts') {
    const actual = exports.useFileOperationsTransfers
    exports.useFileOperationsTransfers = (context, navigation) =>
      actual(
        { nativeDropScopeRef: { current: { scopeRevision: 0, startedRevision: null, remoteTargetAt: 0 } }, ...context },
        navigation
      )
  }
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
    react: {
      useEffect: (effect) => effect(),
      useEffectEvent: (callback) => callback,
      useRef: (current) => ({ current })
    },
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
  const normal = visible.find(({ label }) => label === t.download).submenu
  assert.deepEqual(
    Array.from(normal, (row) => row.label),
    [t.downloadChooseFolder, t.downloadToLocalFolder, t.downloadToSystem]
  )
  normal[0].action()
  normal[1].action()
  assert.deepEqual(calls, [['preview'], ['download', null], ['download', undefined]])

  const hidden = FileContextMenu(FileManagerContextMenuHost({ ...props, localPaneVisible: false }).props).props.items
  assert.equal(hidden.find(({ label }) => label === t.download).submenu[1].disabled, true)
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

test('TAR and GZIP menu actions queue the entire selection once and respect the picker', async () => {
  const calls = []
  const items = [dotfile, { name: 'dir', path: '/dir', type: 'folder' }]
  const { handleDownloadFiles, handleUploadFiles, handleChooseUploadFiles } = useFileOperationsTransfers(
    {
      desktopApi: {
        isDesktop: true,
        selectLocalDirectory: async () => '/chosen',
        selectLocalFiles: async () => items.map((item) => item.path),
        uploadFile: async (...args) => calls.push(args),
        downloadRemotePath: async (...args) => calls.push(args)
      },
      activeTab: { id: 'tab' },
      activeSession: { remotePath: '/target' },
      localPath: '/local',
      ensureActiveRemoteSessionConnected: () => true,
      onBusyChange() {},
      onApplySnapshot() {},
      reportStatusError: (_scope, err) => {
        throw err
      }
    },
    { openLocalDirectory: async () => {} }
  )
  for (const pane of ['local', 'remote']) {
    const menu = (archiveAvailable) =>
      FileContextMenu(
        FileManagerContextMenuHost({
          archiveAvailable,
          canDownloadContextItems: true,
          canUploadContextItems: true,
          onChooseUploadFiles: handleChooseUploadFiles,
          contextMenu: { pane, x: 0, y: 0 },
          contextRemoteSelection: items,
          contextLocalSelection: items,
          onClose() {},
          onUploadFiles: handleUploadFiles,
          onDownloadFiles: handleDownloadFiles
        }).props
      )
        .props.items.find((row) => row.label === (pane === 'local' ? t.upload : t.download))
        ?.submenu?.filter((item) => item.shortcut?.startsWith('TAR')) ?? []
    assert.equal(menu(false).length, 0)
    const actions = menu(true)
    assert.equal(actions.length, 2)
    for (const action of actions) {
      if (pane === 'remote') action.submenu[0].action()
      else action.action()
      await new Promise(setImmediate)
    }
  }
  const blank = FileContextMenu(
    FileManagerContextMenuHost({
      archiveAvailable: true,
      canUploadContextItems: true,
      canDownloadContextItems: false,
      contextMenu: { pane: 'remote', x: 0, y: 0 },
      contextLocalSelection: [],
      contextRemoteSelection: [],
      onClose() {},
      onChooseUploadFiles: handleChooseUploadFiles
    }).props
  ).props.items
  assert.equal(blank.find((row) => row.label === t.download).disabled, true)
  const uploads = blank.find((row) => row.label === t.upload).submenu.filter((row) => !row.separator)
  assert.equal(uploads.length, 3)
  for (const row of uploads.slice(1)) {
    row.action()
    await new Promise(setImmediate)
  }
  handleDownloadFiles([dotfile], undefined, { systemDownloads: true })
  await new Promise(setImmediate)
  const options = (gzip) => ({ archive: { gzip, paths: items.map((item) => item.path) } })
  assert.deepEqual(JSON.parse(JSON.stringify(calls)), [
    ...[false, true].map((gzip) => ['tab', dotfile.path, '/target', options(gzip)]),
    ...[false, true].map((gzip) => ['tab', dotfile.path, dotfile.type, '/chosen', options(gzip)]),
    ...[false, true].map((gzip) => ['tab', dotfile.path, '/target', options(gzip)]),
    ['tab', dotfile.path, dotfile.type, '', { systemDownloads: true, conflictPolicy: 'skip' }]
  ])
})

test('first download action stays ordinary even when archive transfers are available', async () => {
  const calls = []
  const selection = [dotfile, { name: 'dir', path: '/dir', type: 'folder' }]
  const { handleDownloadFiles } = useFileOperationsTransfers(
    {
      desktopApi: {
        isDesktop: true,
        selectLocalDirectory: async () => '/chosen',
        downloadRemotePath: async (...args) => calls.push(args)
      },
      localPath: '/local',
      activeTab: { id: 'tab' },
      ensureActiveRemoteSessionConnected: () => true,
      onBusyChange() {},
      onApplySnapshot() {},
      reportStatusError: (_scope, error) => {
        throw error
      }
    },
    { openLocalDirectory: async () => {} }
  )
  const menu = FileContextMenu(
    FileManagerContextMenuHost({
      archiveAvailable: true,
      canDownloadContextItems: true,
      contextMenu: { pane: 'remote', x: 0, y: 0 },
      contextRemoteSelection: selection,
      contextLocalSelection: [],
      onClose() {},
      onDownloadFiles: handleDownloadFiles
    }).props
  ).props.items
  const first = menu.find((row) => row.label === t.download).submenu[0]
  assert.equal(first.shortcut, undefined)
  assert.equal(first.label, t.normalDownload)
  assert.deepEqual(
    Array.from(first.submenu, (item) => item.label),
    [t.downloadChooseFolder, t.downloadToLocalFolder, t.downloadToSystem]
  )
  first.submenu[0].action()
  await new Promise(setImmediate)
  assert.deepEqual(
    JSON.parse(JSON.stringify(calls)),
    selection.map((item) => ['tab', item.path, item.type, '/chosen', { conflictPolicy: 'skip' }])
  )
})

test('every download method offers the same independent destinations', () => {
  const calls = []
  const menu = FileContextMenu(
    FileManagerContextMenuHost({
      archiveAvailable: true,
      canDownloadContextItems: true,
      contextMenu: { pane: 'remote', x: 0, y: 0 },
      localPaneVisible: true,
      localPath: '/here',
      contextRemoteSelection: [dotfile],
      contextLocalSelection: [],
      onClose() {},
      onDownloadFiles: (_, dir, selection) => calls.push([dir, selection.format, selection.systemDownloads])
    }).props
  ).props.items
  const methods = menu.find((row) => row.label === t.download).submenu.filter((row) => !row.separator)
  assert.equal(methods.length, 3)
  for (const method of methods) {
    assert.equal(method.action, undefined)
    assert.equal(method.submenu.length, 3)
    for (const location of method.submenu) location.action()
  }
  assert.deepEqual(
    calls,
    [undefined, 'tar', 'gzip'].flatMap((format) => [
      [null, format, undefined],
      [undefined, format, undefined],
      [undefined, format, true]
    ])
  )
})
