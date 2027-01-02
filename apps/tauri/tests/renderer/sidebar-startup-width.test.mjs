import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import { isDesktopOnlySession } from '@fileterm/core'

function load(path, context = {}) {
  const exports = {}
  vm.runInNewContext(
    ts.transpileModule(readFileSync(new URL(path, import.meta.url), 'utf8'), {
      fileName: path,
      compilerOptions: { module: ts.ModuleKind.CommonJS, jsx: ts.JsxEmit.ReactJSX }
    }).outputText,
    { exports, ...context }
  )
  return exports
}

const utils = load('../../src/renderer/app/app-shell-utils.ts')
const tabUtils = load('../../src/renderer/hooks/workspace-tabs-utils.ts', { require: () => ({}) })

function sidebarFixture() {
  let widths = {}
  const { useWorkspaceSidebarWidth } = load('../../src/renderer/hooks/use-workspace-sidebar-width.ts', {
    require(name) {
      if (name.endsWith('/app-shell-utils')) return utils
      assert.equal(name, 'react')
      return {
        useCallback: (callback) => callback,
        useEffect: (effect) => effect(),
        useState: () => [
          widths,
          (update) => {
            widths = update(widths)
          }
        ]
      }
    }
  })
  return (id, sessions = [{ id: 'a' }, { id: 'b' }], locals = [{ id: 'home' }]) =>
    useWorkspaceSidebarWidth(id, sessions, locals)
}

test('tabs and windows start at the same default and retain independent custom widths', () => {
  const render = sidebarFixture()
  const otherWindow = sidebarFixture()
  for (const id of ['a', 'b', 'home']) assert.equal(render(id).activeSidebarWidth, 220)
  render('a').setActiveSidebarWidth(320)
  render('b').setActiveSidebarWidth(280)
  render('home').setActiveSidebarWidth(250)
  assert.equal(render('a').activeSidebarWidth, 320)
  assert.equal(render('b').activeSidebarWidth, 280)
  assert.equal(render('home').activeSidebarWidth, 250)
  assert.equal(otherWindow('a').activeSidebarWidth, 220)
  render(null).setActiveSidebarWidth(360)
  assert.equal(render('a').activeSidebarWidth, 320)
  render(null, [{ id: 'b' }], [{ id: 'home' }])
  assert.equal(render('a').activeSidebarWidth, 220, 'closed tabs must release their width')
  render(null, [], [])
  assert.equal(render('home').activeSidebarWidth, 220, 'closed home tabs must release their width')
})

function fixture(initialViewportWidth, initialSidebarWidth = utils.DEFAULT_SIDEBAR_WIDTH) {
  const listeners = new Map()
  const frames = new Map()
  let nextFrame = 0
  const states = []
  const effects = []
  let stateIndex = 0
  let effectIndex = 0
  let preferredWidth = initialSidebarWidth
  const window = {
    innerWidth: initialViewportWidth,
    getSelection: () => null,
    requestAnimationFrame(callback) {
      frames.set(nextFrame, callback)
      return nextFrame++
    },
    cancelAnimationFrame: (id) => frames.delete(id),
    addEventListener(name, callback) {
      if (!listeners.has(name)) listeners.set(name, new Set())
      listeners.get(name).add(callback)
    },
    removeEventListener: (name, callback) => listeners.get(name)?.delete(callback)
  }
  const hook = load('../../src/renderer/hooks/use-app-resize.ts', {
    window,
    document: {
      body: { style: {}, classList: { add() {}, remove() {} } },
      querySelector: () => ({
        getBoundingClientRect: () => ({ left: 100, right: 1600, width: 1500 }),
        querySelector: () => null
      })
    },
    require(name) {
      if (name === '../app/app-shell-utils') return utils
      assert.equal(name, 'react')
      return {
        useCallback: (callback) => callback,
        useState(initialValue) {
          const index = stateIndex++
          if (!(index in states)) states[index] = typeof initialValue === 'function' ? initialValue() : initialValue
          return [
            states[index],
            (update) => {
              states[index] = typeof update === 'function' ? update(states[index]) : update
            }
          ]
        },
        useEffect(effect, dependencies) {
          const index = effectIndex++
          const previous = effects[index]
          if (previous && dependencies.every((value, i) => Object.is(value, previous.dependencies[i]))) return
          previous?.cleanup?.()
          effects[index] = { dependencies, cleanup: effect() }
        }
      }
    }
  })
  const render = (home = true, isMainWorkspaceWindow = true, drag = {}) => {
    stateIndex = effectIndex = 0
    return hook.useAppResize({
      isMainWorkspaceWindow,
      isHomeWorkspaceVisible: home,
      activeSidebarWidth: preferredWidth,
      workspace: { tabs: [] },
      ...drag
    })
  }
  return {
    render,
    frames,
    emit: (name, clientX) => listeners.get(name)?.forEach((callback) => callback({ clientX })),
    resize(width) {
      window.innerWidth = width
      listeners.get('resize')?.forEach((callback) => callback())
      return render()
    },
    dispose: () => effects.forEach((effect) => effect.cleanup?.()),
    get preferredWidth() {
      return preferredWidth
    },
    get resizeListenerCount() {
      return listeners.get('resize')?.size ?? 0
    }
  }
}

test('panel drags use the latest position per frame and flush pending moves on release or blur', () => {
  for (const copilot of [false, true]) {
    const app = fixture(1600)
    const widths = []
    app.render(false, true, {
      isResizingSidebar: !copilot,
      isResizingAiCopilot: copilot,
      setActiveSidebarWidth: (width) => widths.push(width),
      setAiCopilotWidth: (width) => widths.push(width),
      setIsResizingSidebar() {},
      setIsResizingAiCopilot() {}
    })
    const x = copilot ? 1170 : 400
    for (let i = 20; i >= 0; i--) app.emit('mousemove', x - i)
    assert.deepEqual(widths, [])
    assert.equal(app.frames.size, 1)
    app.frames.get(0)()
    app.frames.clear()
    app.emit('mousemove', x + 10)
    app.emit(copilot ? 'blur' : 'mouseup')
    assert.deepEqual(widths, copilot ? [430, 420] : [300, 310])
    assert.equal(app.frames.size, 0)
    app.dispose()
    app.emit('mousemove', x)
    assert.equal(app.frames.size, 0)
  }
})

test('standalone forms do not subscribe to workspace viewport changes', () => {
  const app = fixture(860)
  app.render(false, false)
  assert.equal(app.resizeListenerCount, 0)
  app.render()
  assert.equal(app.resizeListenerCount, 1)
  app.dispose()
})

test('a temporary startup viewport does not permanently shrink the default sidebar', () => {
  for (const width of [1, 800, 1120]) {
    const app = fixture(width)
    const initial = app.render()
    assert.equal(app.preferredWidth, 220)
    assert.equal(initial.expandedSidebarWidth, 190)
    assert.equal(app.resize(1280).expandedSidebarWidth, 220)
    assert.equal(app.preferredWidth, 220)
    app.dispose()
    assert.equal(app.resizeListenerCount, 0)
  }
})

test('the default width fits the supported minimum and default window sizes', () => {
  for (const width of [1150, 1280]) {
    const app = fixture(width)
    assert.equal(app.render().expandedSidebarWidth, 220)
    app.dispose()
  }
})

test('narrow windows temporarily constrain a manually widened sidebar', () => {
  const app = fixture(1280, 320)
  assert.equal(app.render().expandedSidebarWidth, 320)
  assert.equal(app.resize(1150).expandedSidebarWidth, 220)
  assert.equal(app.preferredWidth, 320)
  assert.equal(app.resize(1280).expandedSidebarWidth, 320)
  app.dispose()
})

test('a session keeps its manually widened sidebar even when the home content needs more space', () => {
  const app = fixture(1150, 320)
  assert.equal(app.render(false).expandedSidebarWidth, 320)
  assert.equal(app.render(true).expandedSidebarWidth, 220)
  assert.equal(app.preferredWidth, 320)
  app.dispose()
})

test('a manually narrowed sidebar stays narrow when the window grows', () => {
  const app = fixture(1120, 190)
  assert.equal(app.render().expandedSidebarWidth, 190)
  assert.equal(app.resize(1280).expandedSidebarWidth, 190)
  assert.equal(app.preferredWidth, 190)
  app.dispose()
})

function renderWorkspace({
  home = false,
  management = false,
  local = false,
  copilot = false,
  transfers = false,
  width = 220,
  viewportWidth = 1280,
  hostTools = {},
  sessionType,
  activeTab,
  detachSessionToBackground,
  addHomeTab,
  activePaneSession,
  onHostToolsTarget,
  onToggleCopilot,
  onHostToolsVisibility = () => {},
  closeActiveWorkspaceItem,
  closeActiveRequestVersion = 0
} = {}) {
  const { AppMainWorkspace } = load('../../src/renderer/features/layout/app-main-workspace.tsx', {
    window: {
      matchMedia: () => ({
        matches: viewportWidth <= 760,
        addEventListener() {},
        removeEventListener() {}
      })
    },
    require(name) {
      if (name.endsWith('.css')) return {}
      if (name === 'react/jsx-runtime') {
        const jsx = (type, props) => ({ type, props, children: [props.children].flat() })
        return { jsx, jsxs: jsx }
      }
      if (name === 'react') {
        return {
          useState: (value) => [typeof value === 'function' ? value() : value, () => {}],
          useEffect: (effect) => effect(),
          useEffectEvent: (callback) => callback,
          useRef: (current) => ({ current }),
          useCallback: (callback) => callback,
          useMemo: (factory) => factory()
        }
      }
      if (name.endsWith('/use-host-navigation')) return { useHostNavigation: () => ({ groups: [] }) }
      if (name === '@fileterm/core') return { isDesktopOnlySession }
      if (name.endsWith('/use-workspace-tab-shortcuts')) return { useWorkspaceTabShortcuts() {} }
      if (name.endsWith('/lib/app-events'))
        return { APP_EVENT: { commandHistoryError: 'history-error' }, onAppEvent: () => () => {} }
      if (name.endsWith('/tauri-api')) return { setHostToolsMinimumWidth: async () => 0 }
      if (name === './host-tools-wing') {
        return {
          HostToolsWing: 'HostToolsWing',
          useHostToolsWing: (shouldClose) => {
            onHostToolsVisibility(shouldClose)
            return hostTools
          }
        }
      }
      if (name === './tab-bar') return { TabBar: 'TabBar' }
      if (name.endsWith('/workspace-tabs-utils')) return tabUtils
      if (name.endsWith('/transfer-center-host')) return { TransferCenterHost: 'TransferCenterHost' }
      if (name === './host-groups') return { sessionHostGroupKey: () => null }
      if (name.endsWith('/shared-monitoring')) return { resolveMonitoringSource: () => ({ peers: [] }) }
      if (name.endsWith('/app-shell-utils')) return utils
      if (name.endsWith('/i18n')) return { t: {} }
      return {}
    }
  })
  const workspace = AppMainWorkspace({
    model: {
      shell: {
        workspace: { profiles: [], sessions: {} },
        sessionSecurity: {},
        closeActiveRequestVersion,
        sidebarWidth: 320,
        aiCopilotWidth: 368,
        isAiCopilotOpen: copilot,
        setIsAiCopilotOpen: onToggleCopilot,
        workspaceMode: management ? 'server-management' : 'standard'
      },
      workspace: {
        isHomeWorkspaceVisible: home,
        closeActiveWorkspaceItem,
        isLocalTerminalWorkspace: local,
        shouldShowAiCopilot: copilot,
        activeLocalTab: transfers ? { kind: 'transfers' } : home ? { kind: 'home' } : null,
        activeTab: activeTab ?? (sessionType ? { id: 'remote-session', sessionType } : null),
        detachSessionToBackground,
        addHomeTab,
        activePaneTab: activePaneSession ? { id: 'split-pane', sessionType: 'ssh', title: 'Split pane' } : null,
        activePaneSession,
        orderedTabs: [],
        visibleWorkspaceTabs: [],
        localTabs: [],
        activeSidebarMetricOrder: [],
        activeSidebarMetrics: [],
        activeTerminalDockSendState: {},
        activeSidebarWidth: width
      },
      data: {},
      resize: { viewportWidth, expandedSidebarWidth: home ? Math.min(width, 220) : width }
    }
  })
  onHostToolsTarget?.(workspace.children[1]?.props.target)
  return workspace.children[0]
}

test('temporary CLI tabs keep their source label but cannot hide or reopen a saved profile', () => {
  const detach = () => {}
  let homes = 0
  for (const id of ['temporary-ssh-fixture', 'tab-saved']) {
    const shell = renderWorkspace({
      management: true,
      activeTab: { id, sessionType: 'ssh', source: 'cli' },
      detachSessionToBackground: detach,
      addHomeTab: () => homes++
    })
    const footer = shell.children.find((child) => child?.type === 'TransferCenterHost').props
    assert.equal(footer.activeTabSource, 'cli')
    assert.equal(footer.onHideToBackground, id === 'tab-saved' ? detach : undefined)
    if (id === 'temporary-ssh-fixture') shell.children.find((child) => child?.type === 'TabBar').props.onAddTab()
  }
  assert.equal(homes, 1)
})

test('the workspace close shortcut dismisses host tools before closing a tab', () => {
  const actions = []
  const shortcut = {
    closeActiveRequestVersion: 1,
    closeActiveWorkspaceItem: () => actions.push('tab')
  }
  renderWorkspace({
    ...shortcut,
    hostTools: { open: true, toggle: () => actions.push('host tools') }
  })
  renderWorkspace({ ...shortcut, hostTools: { pending: true } })
  renderWorkspace(shortcut)
  assert.deepEqual(actions, ['host tools', 'tab'])
})

test('desktop-only tabs hide the host tools entry and request closing the open wing', () => {
  for (const sessionType of ['ssh', 'rdp', 'vnc', 'svn']) {
    const hidden = sessionType !== 'ssh'
    const hostTools = { open: true, expanded: true, width: 320 }
    const shell = renderWorkspace({
      sessionType,
      hostTools,
      onHostToolsVisibility: (shouldClose) => assert.equal(shouldClose, hidden)
    })
    const tabBar = shell.children.find((child) => child?.type === 'TabBar')
    assert.equal(tabBar.props.hostTools, hidden ? undefined : hostTools)
    assert.equal(shell.props['data-host-tools-expanded'], hidden ? undefined : '')
  }
})

test('switching SVN tabs keeps both workspaces mounted with their own profile, session and stable key', () => {
  const { KeepAliveWorkspaceStage } = load('../../src/renderer/features/workspace/workspace-stage.tsx', {
    require(name) {
      if (name === 'react') return { useState: (value) => [value], useEffect() {} }
      if (name === 'react/jsx-runtime') {
        const jsx = (type, props, key) => (typeof type === 'function' ? type(props) : { type, props, key })
        return { jsx, jsxs: jsx }
      }
      if (name === '../common/table-column-layout/table-column-layout')
        return { TableColumnLayoutProvider: ({ children }) => children }
      if (name === '../svn/svn-workspace') return { SvnWorkspace: 'SVN' }
      if (name === '../serial/serial-quick-activity') return { SerialQuickActivityContext: ({ children }) => children }
      return {}
    }
  })
  const workspaceTabs = ['a', 'b'].map((id) => ({ id, sessionType: 'svn', profileId: 'p' + id, status: 'connected' }))
  const profiles = workspaceTabs.map((tab) => ({ id: tab.profileId, type: 'svn' }))
  const sessions = { a: { summary: 'svn://a' }, b: { summary: 'svn://b' } }
  for (const activeTab of workspaceTabs) {
    const stack = KeepAliveWorkspaceStage({
      workspaceTabs,
      profiles,
      sessions,
      activeTab,
      activeLocalTab: null,
      activeSession: sessions[activeTab.id],
      tabBarProps: { orderedTabs: [] },
      filePanelHeights: {},
      filePanelRatios: {},
      filePanelSnapTargets: {},
      commandPaneWidths: {},
      workspaceFocusModes: {},
      workspaceViews: {}
    })
    const items = stack.props.children.flat().filter(Boolean)
    assert.equal(items.length, 2)
    for (const { key, props } of items) {
      const workspace = props.children
      assert.equal(workspace.type, 'SVN')
      assert.equal(workspace.key, key)
      assert.equal(workspace.props.profile.id, 'p' + key)
      assert.equal(workspace.props.summary, sessions[key].summary)
      assert.equal(workspace.props.isActive, activeTab.id === key)
      assert.equal(props['aria-hidden'], activeTab.id !== key)
    }
  }
})

test('host tools target the SSH pane independently of its file access and SFTP status', () => {
  renderWorkspace({
    sessionType: 'ssh',
    hostTools: { open: true, width: 320 },
    activePaneSession: {
      connected: true,
      capabilities: { shellIntegration: true },
      aiSessionRevision: '12',
      fileAccessMode: 'root',
      loginUser: 'operator',
      sftpUnavailableReason: 'SFTP disabled'
    },
    onHostToolsTarget: (target) => {
      assert.equal(target.tabId, 'split-pane')
      assert.equal(target.revision, '12')
      assert.equal(target.sshUser, 'operator')
      assert.equal(target.asRoot, undefined)
    }
  })
})

test('the Copilot toggle does not close the host tools on a narrow viewport', () => {
  const actions = []
  const hostTools = { open: true, width: 320, toggle: () => actions.push('host tools') }
  const shell = renderWorkspace({
    sessionType: 'ssh',
    viewportWidth: 900,
    management: true,
    copilot: true,
    hostTools,
    onToggleCopilot: (update) => actions.push(update(true))
  })
  const tabBar = shell.children.find((child) => child?.type === 'TabBar')
  assert.equal(tabBar.props.isAiCopilotOpen, true)
  assert.equal(tabBar.props.hostTools, hostTools)
  tabBar.props.onToggleAiCopilot()
  assert.deepEqual(actions, [false])
})

test('the five- and four-column layouts keep all open panels at their independent minimums', () => {
  for (const [hostRailWidth, minimumWidth] of [
    [214, 1438],
    [0, 1248]
  ]) {
    for (const viewportWidth of [900, 1150, 1318, 1508, 1546, 2000]) {
      const panes = utils.getWorkspacePaneWidths({
        viewportWidth,
        hostRailWidth,
        systemSidebarWidth: 214,
        copilotWidth: 368,
        wingWidth: 390
      })
      assert.equal(panes.minimumWidth, minimumWidth)
      assert.ok(hostRailWidth ? panes.hostWidth >= 190 : panes.hostWidth === 0)
      assert.ok(panes.systemWidth >= 220)
      assert.ok(panes.aiWidth >= 340)
      assert.ok(panes.toolsWidth >= 280)
      const terminalWidth = panes.workspaceWidth - panes.hostWidth - panes.systemWidth - panes.aiWidth
      assert.ok(terminalWidth >= 400 - 0.01)
      assert.equal(panes.workspaceWidth + panes.toolsWidth + utils.WING_GAP, Math.max(viewportWidth, minimumWidth))
    }
  }
})

test('a narrow desktop preserves five-column minimums when there is no space to expand', () => {
  const panes = utils.getWorkspacePaneWidths({
    viewportWidth: 1150,
    hostRailWidth: 214,
    systemSidebarWidth: 220,
    copilotWidth: 368,
    wingWidth: 320
  })
  assert.equal(panes.hostWidth, 190)
  assert.equal(panes.systemWidth, 220)
  assert.equal(panes.aiWidth, 340)
  assert.equal(panes.toolsWidth, 280)
  assert.equal(panes.workspaceWidth, 1150)
})

test('native host tools expansion keeps the previous pane widths in both workspace modes', () => {
  for (const hostRailWidth of [0, 214]) {
    for (const viewportWidth of [1150, 1280]) {
      const base = { viewportWidth, hostRailWidth, systemSidebarWidth: 220, copilotWidth: 368, wingWidth: 0 }
      const before = utils.getWorkspacePaneWidths(base)
      for (const toolsWidth of [280, 290, 320]) {
        const after = utils.getWorkspacePaneWidths({
          ...base,
          viewportWidth: viewportWidth + toolsWidth + utils.WING_GAP,
          wingWidth: 320,
          workspaceWidthBeforeExpansion: viewportWidth
        })
        assert.deepEqual({ ...after }, { ...before, minimumWidth: before.minimumWidth + 288, toolsWidth })
      }
      const partial = utils.getWorkspacePaneWidths({
        ...base,
        viewportWidth: viewportWidth + 232,
        wingWidth: 320,
        workspaceWidthBeforeExpansion: viewportWidth
      })
      assert.equal(partial.toolsWidth, 280)
      assert.equal(partial.workspaceWidth, Math.max(before.minimumWidth, viewportWidth - 56))
    }
  }
})

test('dragging the host tools divider only resizes the panel, never the window', async () => {
  const nativeWidths = []
  const listeners = new Map()
  const hooks = []
  let hookIndex = 0
  let frame
  let viewportWidth = 1224
  let reservedWidth = 0
  const flush = () => new Promise((resolve) => setImmediate(resolve))
  const runFrame = () => {
    const callback = frame
    frame = undefined
    callback?.()
  }
  const fakeWindow = {
    devicePixelRatio: 2,
    get innerWidth() {
      return viewportWidth
    },
    addEventListener: (type, listener) => listeners.set(type, listener),
    removeEventListener: (type) => listeners.delete(type)
  }
  const { useHostToolsWing } = load('../../src/renderer/features/layout/host-tools-wing.tsx', {
    window: fakeWindow,
    document: { body: { classList: { add() {}, remove() {} } } },
    requestAnimationFrame(callback) {
      frame = callback
      return 1
    },
    cancelAnimationFrame() {
      frame = undefined
    },
    require(name) {
      if (name.endsWith('/tauri-api')) {
        return {
          resizeHostTools: async (width, options) => {
            assert.equal(options?.opening === true, nativeWidths.length === 0)
            nativeWidths.push(width)
            viewportWidth += (width - reservedWidth) / fakeWindow.devicePixelRatio
            reservedWidth = width
            return width
          }
        }
      }
      if (name.endsWith('/app-shell-utils')) return utils
      if (name !== 'react') return {}
      return {
        useEffect() {},
        useEffectEvent: (callback) => callback,
        useRef: (current) => (hooks[hookIndex++] ??= { current }),
        useState(initial) {
          const slot = hookIndex++
          hooks[slot] ??= typeof initial === 'function' ? initial() : initial
          return [hooks[slot], (value) => (hooks[slot] = value)]
        }
      }
    }
  })
  const render = () => {
    hookIndex = 0
    return useHostToolsWing(false, assert.fail)
  }

  await render().toggle()
  assert.equal(render().expanded, true)
  assert.equal(viewportWidth, 1552)
  assert.equal(render().workspaceWidthBeforeExpansion, 1224)
  assert.deepEqual(nativeWidths, [656])
  render().startResize({ button: 0, screenX: 800, preventDefault() {} })
  listeners.get('mousemove')({ screenX: 690 })
  runFrame()
  await flush()
  assert.equal(render().width, 430)
  assert.equal(viewportWidth, 1552, 'the native window must not resize while dragging the divider')
  assert.deepEqual(nativeWidths, [656])
  listeners.get('mousemove')({ screenX: 760 })
  listeners.get('mouseup')()
  await flush()
  runFrame()
  assert.equal(render().width, 360)
  assert.equal(render().isResizing, false)
  assert.equal(viewportWidth, 1552)
  assert.deepEqual(nativeWidths, [656])
  await render().toggle()
  assert.deepEqual(nativeWidths, [656, 0])
  assert.equal(viewportWidth, 1224)
})

test('a macOS titlebar ignores click jitter, follows the pointer and stops on release', async () => {
  const listeners = new Map()
  const positions = []
  let frame
  const { dragMacWindow } = load('../../src/renderer/features/layout/macos-window-drag.ts', {
    window: {
      devicePixelRatio: 2,
      addEventListener: (name, callback) => listeners.set(name, callback),
      removeEventListener: (name) => listeners.delete(name)
    },
    requestAnimationFrame(callback) {
      frame = callback
      return 1
    },
    cancelAnimationFrame() {},
    require() {
      return {
        PhysicalPosition: class {
          constructor(x, y) {
            this.x = x
            this.y = y
          }
        }
      }
    }
  })
  dragMacWindow(
    {
      outerPosition: async () => ({ x: 40, y: 80 }),
      setPosition: async ({ x, y }) => positions.push([x, y])
    },
    { screenX: 500, screenY: 40 }
  )
  await Promise.resolve()
  listeners.get('mousemove')({ screenX: 501, screenY: 41 })
  assert.equal(frame, undefined)
  listeners.get('mousemove')({ screenX: 520, screenY: 65 })
  frame()
  listeners.get('mousemove')({ screenX: 500, screenY: 40 })
  listeners.get('mouseup')()
  assert.deepEqual(positions, [
    [80, 130],
    [40, 80]
  ])
  assert.equal(listeners.size, 0)
})

test('home and session titlebars and sidebars start at the same default width', () => {
  for (const home of [false, true]) {
    const shell = renderWorkspace({ home })
    assert.equal(shell.props.style['--sidebar-width'], '220px')
    assert.equal(shell.props.style['--brand-width'], '220px')
  }
  const managed = renderWorkspace({ management: true, width: 300 })
  assert.equal(managed.props.style['--sidebar-width'], '300px')
  assert.equal(managed.props.style['--host-rail-width'], '320px')
})

test('server management rail stays expanded when page zoom leaves a narrow viewport', () => {
  const managed = renderWorkspace({ management: true, viewportWidth: 600 })
  assert.ok(Number.parseFloat(managed.props.style['--host-rail-width']) >= 190)
  assert.equal(managed.props.style['--workspace-shell-width'], '600px')
})

test('remote, transfer and local tabs reuse the same visible terminal edge frame', () => {
  for (const options of [
    {},
    { home: true },
    { management: true },
    { local: true },
    { copilot: true },
    { transfers: true }
  ]) {
    const frame = renderWorkspace(options).children.find((child) =>
      child?.props?.className?.startsWith('terminal-right-frame')
    )
    assert.ok(frame)
    assert.equal(frame.props.className.includes('is-visible'), !options.home && !options.management && !options.copilot)
    assert.equal(frame.props['aria-hidden'], 'true')
    const shell = renderWorkspace(options)
    assert.equal(
      shell.props.className.includes('has-workspace-left-frame'),
      !options.management && Boolean(options.local || options.transfers)
    )
    assert.ok(shell.children.some((child) => child?.props?.className === 'workspace-left-frame'))
  }
})
