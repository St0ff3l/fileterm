import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import { isDesktopOnlySession } from '@fileterm/core'

// Exercise the workspace's public state/actions while isolating unrelated IPC hooks.
function fixture(options = {}) {
  const {
    monitoring,
    profile = {},
    focus = false,
    sessionType = 'ssh',
    collapsed = false
  } = {
    monitoring: true,
    ...options
  }
  const tab = { id: 'ssh-tab', profileId: 'profile', sessionType }
  let key = 'session:ssh-tab'
  const slots = []
  let index = 0
  const createdHomes = new Set()
  let userCollapsed = collapsed
  let focusModes = { [tab.id]: focus, other: true }
  const dependencies = {
    '@fileterm/core': { isDesktopOnlySession },
    react: {
      useCallback: (fn) => fn,
      useMemo: (fn) => fn(),
      useRef: (value) => (slots[index++] ??= { current: value }),
      useState(value) {
        const state = (slots[index++] ??= { value: typeof value === 'function' ? value() : value })
        return [state.value, (next) => (state.value = next)]
      },
      useEffect: () => {},
      useLayoutEffect: (effect) => effect()
    },
    '../lib/diagnostic-log': {},
    '../app/app-shell-utils': { DEFAULT_FILE_PANEL_RATIO: 30, DEFAULT_COMMAND_LIST_WIDTH: 250 },
    '../features/workspace/file-panel-snap': {},
    './connection-host-trust': {},
    './use-workspace-sidebar-width': {
      useWorkspaceSidebarWidth: () => ({ activeSidebarWidth: 220, setActiveSidebarWidth() {} })
    },
    './use-workspace-tabs': {
      useWorkspaceTabs: () => ({
        activeTab: tab,
        activeWorkspaceOrderKey: key,
        activeProfile: { type: sessionType, ...profile },
        activeSession: { connected: true, capabilities: { resourceMonitoring: monitoring } },
        isSystemSidebarCollapsed: userCollapsed,
        showSidebar: true,
        setIsSystemSidebarCollapsed: (value) => {
          userCollapsed = value
        }
      })
    }
  }
  for (const [path, symbol] of [
    ['./use-workspace-modals', 'useWorkspaceModals'],
    ['./use-file-editor', 'useFileEditor'],
    ['./use-file-operations', 'useFileOperations'],
    ['./use-ssh-interactions', 'useSshInteractions'],
    ['./use-backup-password-interactions', 'useBackupPasswordInteractions'],
    ['./use-sudo-password-prompt', 'useSudoPasswordPrompt'],
    ['../features/server-management/use-server-insights-observer', 'useServerInsightsObserver']
  ])
    dependencies[path] = { [symbol]: () => ({}) }
  dependencies['../features/workspace/home-transition'] = {
    consumeHomeTabTransition: (id) => createdHomes.delete(id)
  }
  const exports = {}
  vm.runInNewContext(
    ts.transpileModule(
      readFileSync(new URL('../../src/renderer/hooks/use-app-workspace.ts', import.meta.url), 'utf8'),
      {
        compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
      }
    ).outputText,
    {
      exports,
      require: (name) => {
        assert.ok(name in dependencies, `Unexpected import ${name}`)
        return dependencies[name]
      }
    }
  )
  return {
    activate(nextKey, created = false) {
      key = nextKey
      if (created) createdHomes.add(key)
      if (key.startsWith('session:')) tab.id = key.slice('session:'.length)
      this.render()
      return this.render().isWorkspaceTransitionActive
    },
    render() {
      index = 0
      return exports.useAppWorkspace({
        workspace: {},
        connectionDefaults: { enableResourceMonitoring: true },
        workspaceFocusModes: focusModes,
        workspaceViews: {},
        commandPaneWidths: {},
        filePanelHeights: {},
        filePanelRatios: {},
        filePanelSnapTargets: {},
        setWorkspaceFocusModes: (update) => {
          focusModes = update(focusModes)
        }
      })
    },
    focusModes: () => focusModes
  }
}

test('first visits animate but returning to a kept-alive session never fades the whole workspace', () => {
  const view = fixture()
  assert.equal(view.activate('home:first'), true)
  assert.equal(view.activate('session:ssh-tab'), true)
  assert.equal(view.activate('home:second', true), true)
  assert.equal(view.activate('session:ssh-tab'), false)
  assert.equal(view.activate('home:second'), false)
  assert.equal(view.activate('session:other'), true)
  assert.equal(view.activate('session:ssh-tab'), false)
  assert.equal(view.activate('session:other'), false)
})

test('monitoring disabled, unsupported or pending never prevents sidebar expansion', () => {
  for (const options of [
    { monitoring: false },
    { monitoring: undefined },
    { profile: { enableResourceMonitoring: false } },
    { profile: { connectionOverrides: { enableResourceMonitoring: false } } },
    { profile: { deviceMode: 'network-device' } }
  ]) {
    const view = fixture(options)
    assert.equal(view.render().isSystemSidebarCollapsed, false)
    for (let cycle = 0; cycle < 10; cycle++) {
      view.render().setIsSystemSidebarCollapsed(true)
      assert.equal(view.render().isSystemSidebarCollapsed, true)
      view.render().setIsSystemSidebarCollapsed(false)
      assert.equal(view.render().isSystemSidebarCollapsed, false)
    }
  }
})

test('expanding the sidebar exits focus mode only for the active workspace', () => {
  const view = fixture({ focus: true })
  assert.equal(view.render().isSystemSidebarCollapsed, true)
  view.render().setIsSystemSidebarCollapsed(false)
  assert.equal(view.render().isSystemSidebarCollapsed, false)
  assert.equal(view.focusModes()['ssh-tab'], false)
  assert.equal(view.focusModes().other, true)
})

test('desktop-only sessions completely disable the system sidebar and its toggle', () => {
  for (const sessionType of ['rdp', 'vnc', 'svn']) {
    const view = fixture({ sessionType, collapsed: false })
    assert.equal(view.render().hasDesktopSystemSidebar, false)
    assert.equal(view.render().shouldShowSystemSidebar, false)
    view.render().setIsSystemSidebarCollapsed(false)
    assert.equal(view.render().shouldShowSystemSidebar, false)
  }
  assert.equal(fixture({ collapsed: true }).render().shouldShowSystemSidebar, true)
})
