import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import * as managerSortModel from '../../src/renderer/features/common/manager-sort-model.ts'

const proxy = { id: 'proxy', name: 'Proxy', type: 'socks5', host: 'localhost', port: 1080 }
const event = { stopPropagation() {}, preventDefault() {} }

function loadComponent(path, api, library = {}) {
  const exports = {}
  const jsx = (type, props) => ({ type, props })
  const source = readFileSync(new URL(`../../src/renderer/features/${path}.tsx`, import.meta.url), 'utf8')
  vm.runInNewContext(
    ts.transpileModule(source, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, jsx: ts.JsxEmit.ReactJSX }
    }).outputText,
    {
      exports,
      console,
      window: { fileterm: api },
      localStorage: { getItem: (key) => library.storage?.[key] ?? null },
      require(name) {
        if (name === 'react/jsx-runtime') return { jsx, jsxs: jsx }
        if (name === 'react') {
          return {
            useState: (initial) => [
              library.states?.length ? library.states.shift() : typeof initial === 'function' ? initial() : initial,
              () => {}
            ],
            useRef: (initial) => ({ current: initial }),
            useMemo: (factory) => factory(),
            useEffect() {}
          }
        }
        if (name.endsWith('/use-proxy-library')) return { useProxyLibrary: () => ({ proxies: [proxy], ...library }) }
        if (name.endsWith('/use-proxy-test-states'))
          return { useProxyTestStates: () => ({ testStates: {}, handleTestProxy() {} }) }
        if (name.endsWith('/use-tunnel-library'))
          return { useTunnelLibrary: () => ({ tunnels: library.tunnels ?? [] }) }
        if (name.endsWith('/use-pointer-sort-fallback')) return { usePointerSortFallback: () => () => {} }
        if (name.endsWith('/use-manager-sort')) {
          return { useManagerSort: () => ({ sort: library.sort ?? 'manual', headerProps: {} }) }
        }
        if (name.endsWith('/use-proxy-manager-drag')) {
          return {
            useProxyManagerDrag: () => ({
              rowProps: () => undefined,
              rowClass: () => '',
              suppressOpen: { current: false }
            })
          }
        }
        if (name.endsWith('/manager-sort-model')) return managerSortModel
        if (name.endsWith('/manager-sort-header')) return { managerSortColumnLabel: (_sort, _column, label) => label }
        if (name.endsWith('/manager-interactions')) return { targetsNestedManagerControl: (value) => value.nested }
        if (name.endsWith('/manager-drag')) return { managerDropClass: () => '' }
        if (name.endsWith('/i18n')) return { t: {} }
        if (name.endsWith('/use-window-reveal')) return { useWindowReveal: library.onReveal }
        return {}
      }
    }
  )
  return exports
}

function find(element, predicate) {
  if (!element || typeof element !== 'object') return null
  if (Array.isArray(element)) return element.map((child) => find(child, predicate)).find(Boolean)
  return predicate(element) ? element : find(element.props?.children, predicate)
}

test('a proxy row double click opens once and ignores another request while opening', async () => {
  let calls = 0
  let finish
  const pending = new Promise((resolve) => (finish = resolve))
  const { ProxyManagerPage } = loadComponent('proxies/proxy-manager-page', {
    openProxyFormWindow: () => {
      calls++
      return pending
    }
  })
  const element = find(ProxyManagerPage(), (node) => node.type?.name === 'ManagerRow')
  const row = element.type(element.props)
  row.props.onClick?.(event)
  row.props.onClick?.(event)
  row.props.onDoubleClick(event)
  assert.equal(calls, 1)
  row.props.onDoubleClick(event)
  assert.equal(calls, 1)
  finish()
  await pending
  await new Promise(setImmediate)
  row.props.onDoubleClick(event)
  assert.equal(calls, 2)
  row.props.onDoubleClick({ ...event, nested: true })
  assert.equal(calls, 2)
})

test('proxy and tunnel type sorting distinguishes all four protocols', () => {
  const httpProxy = { ...proxy, id: 'connect', type: 'http' }
  const library = {
    proxies: [proxy, httpProxy],
    tunnels: [
      { id: 'http-tunnel', name: 'HTTP Tunnel', type: 'http' },
      { id: 'ssh-tunnel', name: 'SSH Tunnel', type: 'ssh' }
    ],
    sort: 'type-desc'
  }
  const { ProxyManagerPage } = loadComponent('proxies/proxy-manager-page', {}, library)
  const list = find(
    ProxyManagerPage(),
    (element) => element.props?.className === 'manager-body connection-manager-body'
  )
  assert.deepEqual(
    Array.from(list.props.children[0], (row) => row.props.entry.item.id),
    ['connect', 'proxy', 'http-tunnel', 'ssh-tunnel']
  )
})

test('proxy and tunnel manual mode restores one list even when raw IDs overlap', () => {
  const library = {
    proxies: [proxy],
    tunnels: [{ id: proxy.id, name: 'SSH Tunnel', type: 'ssh' }],
    storage: { 'fileterm.proxy-manager.manual-order': '["proxy:proxy","tunnel:proxy"]' },
    sort: 'custom'
  }
  const { ProxyManagerPage } = loadComponent('proxies/proxy-manager-page', {}, library)
  const list = find(
    ProxyManagerPage(),
    (element) => element.props?.className === 'manager-body connection-manager-body'
  )
  assert.deepEqual(
    Array.from(list.props.children[0], (row) => row.props.entry.kind),
    ['proxy', 'tunnel']
  )
})

test('command editor requests are guarded until the native open finishes', async () => {
  let calls = 0
  let finish
  const pending = new Promise((resolve) => (finish = resolve))
  const { CommandManagerModal } = loadComponent('commands/command-manager-modal', {
    openCommandFormWindow: () => {
      calls++
      return pending
    }
  })
  const tree = CommandManagerModal({
    commandFolders: [],
    commandTemplates: [{ id: 'command', type: 'command', name: 'Command', command: 'pwd' }],
    inline: true
  })
  const row = find(tree, (node) => node.props?.['data-fileterm-sort-id'] === 'command')
  row.props.onDoubleClick(event)
  row.props.onDoubleClick(event)
  assert.equal(calls, 1)
  finish()
  await pending
  await new Promise(setImmediate)
  row.props.onDoubleClick(event)
  assert.equal(calls, 2)
})

test('proxy edit host waits for its profile before revealing the native window', () => {
  const ready = []
  const library = { loading: true, proxies: [], onReveal: (value) => ready.push(value) }
  const { ProxyFormHost } = loadComponent('proxies/proxy-form-host', {}, library)
  ProxyFormHost({ mode: 'edit', proxyId: proxy.id, standalone: true })
  assert.equal(ready.at(-1), false)
  library.loading = false
  library.proxies = [proxy]
  ProxyFormHost({ mode: 'edit', proxyId: proxy.id, standalone: true })
  assert.equal(ready.at(-1), false, 'the snapshot is captured before revealing the window')
  library.states = [false, false, proxy]
  const form = ProxyFormHost({ mode: 'edit', proxyId: proxy.id, standalone: true })
  assert.equal(ready.at(-1), true)
  assert.equal(form.props.initialProxy.id, proxy.id)
})
