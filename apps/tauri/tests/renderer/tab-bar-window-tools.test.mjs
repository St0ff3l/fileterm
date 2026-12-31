import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import * as filetermCore from '@fileterm/core'
import * as React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as jsxRuntime from 'react/jsx-runtime'
import ts from 'typescript'

const rendererRoot = fileURLToPath(new URL('../../src/renderer/', import.meta.url))
const cache = new Map()

function resolveRendererFile(fromDir, specifier) {
  const candidates = [
    resolve(fromDir, specifier),
    resolve(fromDir, `${specifier}.tsx`),
    resolve(fromDir, `${specifier}.ts`)
  ]
  const found = candidates.find((candidate) => existsSync(candidate))
  assert.ok(found, `Missing renderer file for ${specifier} from ${fromDir}`)
  return found
}

function loadRendererModule(fileOrRel, overrides = {}) {
  const file = fileOrRel.startsWith('/') ? fileOrRel : resolve(rendererRoot, fileOrRel)
  if (!Object.keys(overrides).length && cache.has(file)) return cache.get(file)
  const moduleExports = {}
  if (!Object.keys(overrides).length) cache.set(file, moduleExports)
  const compiled = ts.transpileModule(readFileSync(file, 'utf8'), {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
      jsx: ts.JsxEmit.ReactJSX
    }
  }).outputText

  vm.runInNewContext(compiled, {
    exports: moduleExports,
    window: globalThis,
    require(name) {
      if (name in overrides) return overrides[name]
      if (name === 'react') return React
      if (name === 'react/jsx-runtime') return jsxRuntime
      if (name === '@fileterm/core') return filetermCore
      if (name.endsWith('.css')) return {}
      if (name.endsWith('.svg?raw')) {
        return { __esModule: true, default: readFileSync(resolve(dirname(file), name.slice(0, -4)), 'utf8') }
      }
      if (name.startsWith('.')) {
        return loadRendererModule(resolveRendererFile(dirname(file), name), overrides)
      }
      throw new Error(`Unexpected module dependency: ${name} (from ${file})`)
    }
  })
  return moduleExports
}

const i18nStub = {
  t: {
    appTitle: 'FileTerm',
    newTab: '新建标签页',
    enterWorkspaceFocusMode: '聚焦模式',
    exitWorkspaceFocusMode: '退出聚焦模式',
    openAiCopilot: '打开 AI Copilot',
    closeAiCopilot: '关闭 AI Copilot',
    aiCopilotUnavailable: '打开一个终端后可用',
    securityLockNow: '立即锁定',
    settings: '设置',
    hostToolsTitle: '主机工具',
    closeTab: '关闭',
    localTerminal: '本地终端',
    untitledTab: '未命名标签页'
  }
}

const { TabBar } = loadRendererModule('features/layout/tab-bar.tsx', {
  '../../i18n': i18nStub,
  '../../app/app-utils': { tabStatusClass: (status) => status },
  '../common/horizontal-scroll': { handleHorizontalWheelScroll: () => {} },
  '../../hooks/use-pointer-sort-fallback': { usePointerSortFallback: () => () => {} }
})

function createTabBarProps(overrides = {}) {
  return {
    activeHomeTabId: null,
    activeSessionTabId: 'tab-1',
    isAiCopilotAvailable: true,
    isAiCopilotOpen: false,
    showAiCopilotToggle: true,
    isWorkspaceFocusMode: false,
    onAddTab: () => {},
    onActivateHome: () => {},
    onActivateSession: () => {},
    onCloseHomeTab: () => {},
    onCloseSessionTab: () => {},
    onDragEnd: () => {},
    onDragEnter: () => {},
    onDragStart: () => {},
    onOpenTabContext: () => {},
    onOpenSettings: () => {},
    onToggleAiCopilot: () => {},
    onToggleWindowMaximize: () => {},
    onToggleWorkspaceFocus: () => {},
    orderedTabs: [],
    ...overrides
  }
}

test('TabBar renders inline MaterialIcon SVG for AI Copilot and omits hidden host-tools button', () => {
  const html = renderToStaticMarkup(React.createElement(TabBar, createTabBarProps()))
  assert.match(
    html,
    /class="ai-copilot-toggle[^"]*"[^>]*><span aria-hidden="true" class="material-symbols-outlined"><svg[^>]*viewBox="0 -960 960 960"/
  )
  assert.doesNotMatch(html, /data-host-tools-toggle/)
})

test('TabBar window-tools CSS enforces visible background fill for sidebar toggle and viewBox on auto_awesome.svg', () => {
  const tabBarCss = readFileSync(resolve(rendererRoot, 'features/layout/tab-bar.css'), 'utf8')
  assert.match(
    tabBarCss,
    /:root \.fs-tabbar \.window-tools \.sidebar-toggle \.sidebar-toggle-icon\s*\{[^}]*background-color:\s*currentColor;/
  )
  assert.match(
    tabBarCss,
    /:root \.fs-tabbar \.window-tools \.sidebar-toggle\.ft-btn\s*\{[^}]*background:\s*transparent;/
  )
  const autoAwesomeSvg = readFileSync(
    resolve(rendererRoot, '../../../../assets/ui/icons/system/auto_awesome.svg'),
    'utf8'
  )
  assert.match(autoAwesomeSvg, /\bviewBox="0 0 24 24"/)
})
