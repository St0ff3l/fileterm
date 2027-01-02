import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

function load(path, modules = {}, globals = {}) {
  const exports = {}
  vm.runInNewContext(
    ts.transpileModule(readFileSync(new URL(path, import.meta.url), 'utf8'), {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    { exports, URL, require: (name) => modules[name] ?? {}, ...globals }
  )
  return exports
}

test('Tauri command form carries an optional carriage return choice', async () => {
  const calls = []
  const sharedApi = load('../../src/bridge/shared-api.ts')
  const { createTauriApi } = load(
    '../../src/bridge/tauri-api.ts',
    {
      '@tauri-apps/api/core': { Channel: class {}, isTauri: () => true, invoke: async (...args) => calls.push(args) },
      '@tauri-apps/api/window': { getCurrentWindow: () => ({ onDragDropEvent: async () => () => {} }) },
      './runtime-metadata': { getRuntimeMetadata: async () => ({ platform: 'darwin' }) },
      './shared-api': sharedApi
    },
    { window: { addEventListener() {} } }
  )
  const api = await createTauriApi()
  await api.openCommandFormWindow('create', undefined, undefined, "printf 'a&b=中'", false)
  await api.openCommandFormWindow('create', undefined, undefined, 'pwd')
  assert.deepEqual(JSON.parse(JSON.stringify(calls)), [
    [
      'app_open_window',
      { input: { kind: 'command-form', mode: 'create', command: "printf 'a&b=中'", appendCarriageReturn: false } }
    ],
    ['app_open_window', { input: { kind: 'command-form', mode: 'create', command: 'pwd' } }]
  ])
})
