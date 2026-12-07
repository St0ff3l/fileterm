import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const source = readFileSync(new URL('../../src/renderer/hooks/file-operations-transfers.ts', import.meta.url), 'utf8')
const exports = {}
vm.runInNewContext(
  ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
  }).outputText,
  {
    exports,
    require: (name) => {
      if (name === 'react') return { useEffect() {}, useRef: (current) => ({ current }) }
      if (name === '../app/app-utils') return { WINDOWS_DRIVES_PATH: 'fileterm://windows-drives' }
      if (name === '../i18n') return { t: { downloadChooseLocalDirectory: 'Choose a folder' } }
      return {}
    }
  }
)

function fixture({ isDesktop = true, chosen = '/chosen', localPath = '/shown' } = {}) {
  const calls = []
  const { handleDownloadFiles } = exports.useFileOperationsTransfers(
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

test('Download... uses the picker and only queues a transfer when a folder was chosen', async () => {
  const f = fixture()
  await f.download(null)
  assert.deepEqual(f.calls, [
    ['pick', '/shown'],
    ['download', '/test', 'file', '/chosen', undefined],
    ['open', '/chosen']
  ])

  const canceled = fixture({ chosen: null })
  await canceled.download(null)
  assert.deepEqual(canceled.calls, [['pick', '/shown']])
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
