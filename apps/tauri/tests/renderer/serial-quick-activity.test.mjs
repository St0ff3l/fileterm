import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

test('only visible and unlocked session workspaces permit serial loops', () => {
  const exports = {}
  const jsx = (type, props) => ({ type, props })
  const provider = Symbol('serial provider')
  const source = readFileSync(
    new URL('../../src/renderer/features/workspace/workspace-stage.tsx', import.meta.url),
    'utf8'
  )
  vm.runInNewContext(
    ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, jsx: ts.JsxEmit.ReactJSX }
    }).outputText,
    {
      exports,
      require(name) {
        if (name === 'react/jsx-runtime') return { jsx, jsxs: jsx }
        if (name === 'react') return { useState: (initial) => [initial, () => {}], useEffect: () => {} }
        if (name === '../serial/serial-quick-activity') return { SerialQuickActivityContext: provider }
        return new Proxy({}, { get: (_target, key) => key })
      }
    }
  )
  const first = { id: 'first', profileId: 'one' }
  const second = { id: 'second', profileId: 'two' }
  const props = {
    workspaceTabs: [first, second],
    sessions: { first: {}, second: {} },
    activeTab: first,
    activeSession: {},
    activeLocalTab: null,
    activeHomeTabId: null,
    tabBarProps: { orderedTabs: [] },
    filePanelHeights: {},
    filePanelRatios: {},
    filePanelSnapTargets: {},
    commandPaneWidths: {},
    workspaceFocusModes: {},
    workspaceViews: {}
  }
  const values = (allowed) => {
    const tree = exports.KeepAliveWorkspaceStage({ ...props, serialInteractionsAllowed: allowed })
    const rows = tree.props.children.flat().filter((item) => item?.props?.['data-workspace-tab-id'])
    assert.equal(rows.length, 2)
    assert.ok(rows.every((row) => row.props.children.type === provider))
    return Array.from(rows, (row) => row.props.children.props.value)
  }
  assert.deepEqual(values(true), [true, false])
  assert.deepEqual(values(false), [false, false])
})
