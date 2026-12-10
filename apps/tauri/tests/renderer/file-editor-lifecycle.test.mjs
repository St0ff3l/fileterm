import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

async function fixture(api) {
  let cursor = 0
  const slots = []
  const effects = []
  const react = {
    useCallback: (fn) => fn,
    useEffect: (fn) => effects.push(fn),
    useRef(value) {
      const index = cursor++
      return (slots[index] ??= { current: value })
    },
    useState(value) {
      const index = cursor++
      if (!(index in slots)) slots[index] = value
      return [
        slots[index],
        (next) => {
          slots[index] = typeof next === 'function' ? next(slots[index]) : next
        }
      ]
    }
  }
  const exports = {}
  const source = readFileSync(new URL('../../src/renderer/hooks/use-file-editor.ts', import.meta.url), 'utf8')
  vm.runInNewContext(
    ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } })
      .outputText,
    { exports, require: () => react, console: { error() {} } }
  )
  function render() {
    cursor = 0
    return exports.useFileEditor({
      desktopApi: api,
      formatError: () => 'read failed',
      isFileEditorWindow: true,
      windowInput: { source: 'local', name: 'test', path: '/test' }
    })
  }
  render()
  effects[0]()
  await new Promise((resolve) => setImmediate(resolve))
  return render
}

test('shared editor serializes simultaneous saves', async () => {
  const writes = []
  const render = await fixture({
    readLocalFile: async () => 'old',
    writeLocalFile: async (...args) => writes.push(args)
  })
  const editor = render()
  await Promise.all([editor.save('new', 'utf-8'), editor.save('duplicate', 'utf-8')])
  assert.deepEqual(writes, [['/test', 'new', 'utf-8']])
  assert.equal(render().file.content, 'new')
})

test('decode failures block saving but allow reopening the original path as GBK', async () => {
  const writes = []
  const render = await fixture({
    readLocalFile: async (path, encoding) => {
      assert.equal(path, '/test')
      if (encoding !== 'gbk') throw new Error('invalid UTF-8')
      return '中文'
    },
    writeLocalFile: async (...args) => writes.push(args)
  })
  assert.equal(render().file, null)
  await render().save('', 'utf-8')
  assert.equal(writes.length, 0)
  await render().reloadWithEncoding('gbk')
  assert.equal(render().file.content, '中文')
  assert.equal(render().file.encoding, 'gbk')
  assert.equal(render().errorMessage, null)
})

test('default open detects BOM and keeps it out of editable text', async () => {
  const writes = []
  const render = await fixture({
    readLocalFile: async (_, encoding) => {
      assert.equal(encoding, 'utf-8-preserve-bom')
      return '\uFEFFhello'
    },
    writeLocalFile: async (...args) => writes.push(args)
  })
  assert.equal(render().file.content, 'hello')
  await render().save('changed', render().file.encoding)
  assert.deepEqual(writes, [['/test', 'changed', 'utf-8-bom']])
})
