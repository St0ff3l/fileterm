import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import { Children, isValidElement } from 'react'
import * as jsx from 'react/jsx-runtime'

const window = { fileterm: { isDesktop: true } }
const labels = {
  t: {
    versionControl: 'Version control',
    localComputer: 'Local',
    fileTransferWorkspace: 'File Transfer',
    untitledTab: 'New Tab'
  }
}
function load(file, dependencies = {}) {
  const exports = {}
  const source = readFileSync(new URL('../../src/renderer/' + file, import.meta.url), 'utf8')
  vm.runInNewContext(
    ts.transpileModule(source, {
      fileName: file,
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, jsx: ts.JsxEmit.ReactJSX }
    }).outputText,
    {
      exports,
      window,
      require: (name) => (name === 'react/jsx-runtime' ? jsx : (dependencies[name] ?? {}))
    }
  )
  return exports
}

const groups = load('features/layout/host-groups.ts')
const utils = load('hooks/workspace-tabs-utils.ts', { '../i18n': labels, '../features/layout/host-groups': groups })
const { createWorkspaceTabsContextActions } = load('hooks/workspace-tabs-context-actions.ts', {
  '../app/app-utils': load('app/app-utils.ts'),
  '../i18n': labels,
  '../features/workspace/home-transition': { markHomeTabTransition() {} },
  './workspace-tabs-utils': utils
})
const { VersionControlTabs } = load('features/workspace/version-control-tabs.tsx', {
  react: { useMemo: (factory) => factory() },
  '../version-control/version-control-workspace': { VersionControlWorkspace: 'panel' }
})

function fixture() {
  const source = { id: 'server', status: 'connected', profileId: 'one', sessionType: 'ssh' }
  const session = {
    connected: true,
    accessHost: 'host.test:2200',
    summary: 'dev@host.test',
    aiSessionRevision: '1',
    sshConnectionId: 'a',
    remotePath: '/work/original'
  }
  const requests = []
  const state = {
    activeTab: source,
    activeLocalTabId: null,
    nextHomeTabNumber: 1,
    localTabs: [],
    order: ['session:server', 'session:other'],
    visibleWorkspaceTabs: [source],
    openProfile: (id) => requests.push(id),
    openCreateSvnConnection: () => requests.push('create')
  }
  const shell = {
    desktopApi: { isDesktop: true },
    sessionSecurity: { isLocked: false },
    workspace: {
      sessions: { server: session },
      profiles: [
        { id: 'svn-repo', type: 'svn' },
        { id: 'one', type: 'ssh' }
      ]
    }
  }
  const actions = () =>
    createWorkspaceTabsContextActions({
      ...state,
      desktopApi: shell.desktopApi,
      workspace: shell.workspace,
      tabActivationRequestRef: { current: 0 },
      setPendingActiveTabId() {},
      onStatusMessage() {},
      setLocalTabs: (update) => {
        state.localTabs = update(state.localTabs)
      },
      setActiveLocalTabId: (id) => {
        state.activeLocalTabId = id
      },
      setNextHomeTabNumber: (update) => {
        state.nextHomeTabNumber = update(state.nextHomeTabNumber)
      },
      setTabOrder: (update) => {
        state.order = update(state.order)
      }
    })
  const open = (target) => actions().openVersionControl(target)
  const render = () => {
    state.activeLocalTab = state.localTabs.find((tab) => tab.id === state.activeLocalTabId)
    return VersionControlTabs({
      model: { workspace: { ...state, returnTabToHome: (id) => actions().returnTabToHome(id) }, shell }
    })
  }
  return { source, session, state, shell, requests, actions, open, render }
}

function versionControlButton(node) {
  if (!isValidElement(node)) return undefined
  if (node.type === 'button' && node.props['aria-label'] === labels.t.versionControl) return node.props
  for (const child of Children.toArray(node.props.children)) {
    const button = versionControlButton(child)
    if (button) return button
  }
}

test('home and the server management rail launch the same desktop panel', () => {
  const modules = {
    react: {
      useMemo: (factory) => factory(),
      useState: (initial) => [initial, () => {}],
      useRef: (current) => ({ current }),
      useLayoutEffect() {},
      useEffect() {}
    },
    '../../i18n': labels,
    '../../lib/renderer-platform': { resolveRendererPlatform: () => 'darwin' },
    '../../hooks/use-external-url': { useExternalUrl: () => ({}) },
    '../connections/connection-tree': { buildConnectionTree: () => ({ roots: [] }) }
  }
  const { HomeWorkspace } = load('features/workspace/home-workspace.tsx', modules)
  const { ServerManagementSidebar } = load('features/server-management/server-management-sidebar.tsx', modules)
  const props = { folders: [], profiles: [], workspaceTabs: [], backgroundTabs: [], tabBarProps: { orderedTabs: [] } }
  const open = () => {}
  for (const render of [HomeWorkspace, ServerManagementSidebar]) {
    assert.equal(versionControlButton(render(props)), undefined)
    const button = versionControlButton(render({ ...props, onOpenVersionControl: open, isVersionControlActive: true }))
    assert.equal(button.onClick, open)
    if (render === ServerManagementSidebar) assert.equal(button['aria-current'], 'page')
  }
})

test('the SSH toolbar waits for a connected session identity and the current directory', () => {
  const { FileManagerToolbar } = load('features/files/file-manager-toolbar.tsx', { '../../i18n': labels })
  const { source, session } = fixture()
  const open = () => {}
  const render = (props = {}) =>
    versionControlButton(
      FileManagerToolbar({
        activeTab: source,
        activeSession: session,
        isSshSession: true,
        selectedRemoteItems: [],
        activeView: 'file',
        onOpenVersionControl: open,
        ...props
      })
    )
  assert.equal(render().onClick, open)
  assert.equal(render().className, 'file-tab-icon-action')
  assert.equal(Children.count(render().children), 1)
  assert.equal(render({ isRemoteDirectoryLoading: true }).disabled, true)
  assert.equal(render({ activeSession: { ...session, sshConnectionId: undefined } }).disabled, true)
  assert.equal(render({ activeSession: { ...session, connected: false } }).disabled, true)
  assert.equal(render({ isSshSession: false }), undefined)
  assert.equal(render({ activeSession: { ...session, deviceMode: 'network-device' } }), undefined)
  window.fileterm.isDesktop = false
  try {
    assert.equal(render(), undefined)
  } finally {
    window.fileterm.isDesktop = true
  }
})

test('virtual drive lists and relative SSH defaults are never forwarded as repository paths', () => {
  const { session, open, render } = fixture()
  session.remotePath = '.'
  session.shellCwd = '/home/dev/source'
  open({ type: 'ssh' })
  open({ type: 'local', path: 'fileterm://windows-drives' })
  const [remote, local] = render()
  assert.equal(remote.props.children.props.initialPath, session.shellCwd)
  assert.equal(local.props.children.props.initialPath, '')
})

test('synology SFTP alias paths prefer the resolved shell CWD when opening SSH version control', () => {
  const { state, session, open, render } = fixture()
  session.remotePath = '/homes/Stoffel'
  session.shellCwd = '/var/services/homes/Stoffel'
  open({ type: 'ssh' })
  state.activeLocalTabId = null
  session.remotePath = '/srv/custom'
  session.shellCwd = '/home/dev/other'
  open({ type: 'ssh' })
  const [synology, distinct] = render()
  assert.equal(synology.props.children.props.initialPath, '/var/services/homes/Stoffel')
  assert.equal(distinct.props.children.props.initialPath, '/srv/custom')
})

test('local and SSH panels stay keyed to their own workspace, directory and live session', () => {
  const { state, session, shell, open, render, requests } = fixture()
  open({ type: 'ssh' })
  const remoteId = state.activeLocalTabId
  assert.equal(state.order[1], 'home:' + remoteId)
  assert.equal(render()[0].props.children.props.hostName, 'dev@host.test:2200')
  open({ type: 'local', path: 'D:/Local' })
  const localId = state.activeLocalTabId
  assert.notEqual(localId, remoteId)
  const entries = utils.buildOrderedTabs(state.order, state.localTabs, state.visibleWorkspaceTabs)
  assert.equal(groups.resolveActiveHostGroupKey(entries, remoteId, null), 'profile:one')
  assert.equal(groups.resolveActiveHostGroupKey(entries, localId, null), groups.HOME_HOST_GROUP_KEY)
  session.remotePath = '/work/different'
  session.aiSessionRevision = '2'
  session.accessHost = 'changed.test:22'
  for (const id of [localId, remoteId, null]) {
    state.activeLocalTabId = id
    const [remote, local] = render()
    assert.equal(remote.key, remoteId)
    assert.equal(local.key, localId)
    assert.equal(remote.props.inert, id !== remoteId)
    assert.equal(local.props.inert, id !== localId)
    assert.equal(remote.props.children.props.initialPath, '/work/original')
    assert.equal(remote.props.children.props.hostName, 'dev@host.test:2200')
    assert.equal(remote.props.children.props.isActive, id === remoteId)
    assert.equal(remote.props.children.props.isConnected, true)
    assert.equal(remote.props.children.props.expectedSessionRevision, 'a')
    const props = local.props.children.props
    assert.equal(props.initialPath, 'D:/Local')
    assert.equal(props.isActive, id === localId)
    assert.equal(props.remoteTabId, undefined)
    assert.equal(props.isConnected, true)
    assert.equal(props.svnProfiles.length, 1)
  }
  state.activeLocalTabId = remoteId
  shell.maskConnectionAddresses = true
  shell.sessionSecurity.isLocked = true
  assert.equal(render()[0].props.children.props.hostName, 'SSH')
  assert.equal(render()[0].props.children.props.isActive, false)
  shell.sessionSecurity.isLocked = false
  const props = render()[0].props.children.props
  props.onOpenSvn(props.svnProfiles[0])
  props.onCreateSvn()
  assert.deepEqual(requests, ['svn-repo', 'create'])
})

test('disconnect, reconnect, tab close and restoration never retarget an existing SSH panel', () => {
  const { state, session, open, render } = fixture()
  open({ type: 'ssh' })
  assert.equal(render()[0].props.children.props.isConnected, true)
  for (const reason of ['disconnected', 'reconnected', 'closed']) {
    session.connected = reason !== 'disconnected'
    session.sshConnectionId = reason === 'reconnected' ? 'b' : 'a'
    if (reason === 'closed') state.visibleWorkspaceTabs = []
    const props = render()[0].props.children.props
    assert.equal(props.isConnected, false, reason)
    assert.equal(props.remoteTabId, 'server')
    assert.equal(props.expectedSessionRevision, 'a')
  }
  assert.equal(utils.parseStoredMainTabUiState(JSON.stringify(state)).localTabs.length, 0)
})

test('opening a second SSH directory keeps the first target after cd and split-pane focus changes', () => {
  const { state, session, open, render } = fixture()
  open({ type: 'ssh' })
  state.activeLocalTabId = null
  state.activePaneTab = { id: 'different-pane', sessionType: 'ssh' }
  session.aiSessionRevision = '2'
  session.remotePath = '/work/another'
  open({ type: 'ssh' })
  const [first, second] = render()
  assert.notEqual(first.key, second.key)
  assert.equal(first.props.children.props.initialPath, '/work/original')
  assert.equal(second.props.children.props.initialPath, '/work/another')
  for (const panel of [first, second]) {
    assert.equal(panel.props.children.props.isConnected, true)
    assert.equal(panel.props.children.props.remoteTabId, 'server')
    assert.equal(panel.props.children.props.expectedSessionRevision, 'a')
  }
  session.sshConnectionId = 'b'
  state.activeLocalTabId = null
  open({ type: 'ssh' })
  const panels = render()
  assert.deepEqual(
    Array.from(panels, (panel) => panel.props.children.props.isConnected),
    [false, false, true]
  )
  assert.equal(panels[2].props.children.props.expectedSessionRevision, 'b')
})

test('unsupported targets never fall back to a local repository', () => {
  for (const reason of ['web', 'ftp', 'network-device', 'disconnected', 'missing-revision']) {
    const { source, session, state, shell, open } = fixture()
    if (reason === 'web') {
      shell.desktopApi.isDesktop = false
      open({ type: 'local', path: '/none' })
    }
    if (reason === 'ftp') source.sessionType = 'ftp'
    if (reason === 'network-device') session.deviceMode = reason
    if (reason === 'disconnected') session.connected = false
    if (reason === 'missing-revision') delete session.sshConnectionId
    open({ type: 'ssh' })
    assert.equal(state.localTabs.length, 0, reason)
  }
})

test('opening local version control or file transfers from home replaces the home tab in place and supports returning home', () => {
  const { state, actions, open, render } = fixture()
  state.localTabs = [{ id: 'home-1', kind: 'home', title: 'New Tab' }]
  state.activeLocalTabId = 'home-1'
  state.nextHomeTabNumber = 2
  state.order = ['session:server', 'home:home-1', 'session:other']

  open({ type: 'local', path: '/repo' })
  assert.equal(state.localTabs.length, 1)
  assert.equal(state.localTabs[0].kind, 'version-control')
  assert.equal(state.localTabs[0].fromHome, true)
  assert.deepEqual(Array.from(state.order), ['session:server', 'home:version-control-2', 'session:other'])
  const vcProps = render()[0].props.children.props
  assert.equal(typeof vcProps.onBackToHome, 'function')

  vcProps.onBackToHome()
  assert.equal(state.localTabs.length, 1)
  assert.equal(state.localTabs[0].kind, 'home')
  assert.equal(state.localTabs[0].id, 'home-3')
  assert.deepEqual(Array.from(state.order), ['session:server', 'home:home-3', 'session:other'])

  actions().openFileTransfers()
  assert.equal(state.localTabs.length, 1)
  assert.equal(state.localTabs[0].id, 'file-transfers')
  assert.equal(state.localTabs[0].kind, 'transfers')
  assert.equal(state.localTabs[0].fromHome, true)
  assert.equal(state.localTabs[0].initialTabId, undefined)
  assert.deepEqual(Array.from(state.order), ['session:server', 'home:file-transfers', 'session:other'])

  // Opening file transfers from a second home tab drops the empty home tab cleanly.
  state.localTabs.push({ id: 'home-4', kind: 'home', title: 'New Tab' })
  state.order.push('home:home-4')
  state.activeLocalTabId = 'home-4'
  actions().openFileTransfers()
  assert.equal(state.localTabs.length, 1)
  assert.equal(state.activeLocalTabId, 'file-transfers')
  assert.deepEqual(Array.from(state.order), ['session:server', 'home:file-transfers', 'session:other'])

  actions().returnTabToHome('file-transfers')
  assert.equal(state.localTabs.length, 1)
  assert.equal(state.localTabs[0].kind, 'home')
  assert.equal(state.localTabs[0].id, 'home-4')
  assert.deepEqual(Array.from(state.order), ['session:server', 'home:home-4', 'session:other'])
})

test('opening from a connected session or server management mode preserves existing tab creation behavior', () => {
  const ssh = fixture()
  ssh.open({ type: 'ssh' })
  assert.equal(ssh.state.localTabs[0].fromHome, undefined)
  assert.equal(ssh.render()[0].props.children.props.onBackToHome, undefined)
  ssh.state.activeLocalTabId = null
  ssh.actions().openFileTransfers()
  const transfer = ssh.state.localTabs.find((tab) => tab.kind === 'transfers')
  assert.equal(transfer.fromHome, undefined)
  assert.equal(transfer.initialTabId, 'server')

  const mgmt = fixture()
  mgmt.state.serverManagementMode = true
  mgmt.state.localTabs = [{ id: 'home-1', kind: 'home', title: 'Overview' }]
  mgmt.state.activeLocalTabId = 'home-1'
  mgmt.state.order = ['home:home-1']
  mgmt.open({ type: 'local', path: '/repo' })
  assert.equal(
    mgmt.state.localTabs.some((tab) => tab.id === 'home-1'),
    true
  )
  mgmt.state.activeLocalTabId = 'home-1'
  mgmt.actions().openFileTransfers()
  assert.equal(
    mgmt.state.localTabs.some((tab) => tab.id === 'home-1'),
    true
  )
  assert.equal(mgmt.state.localTabs.find((tab) => tab.kind === 'transfers').fromHome, undefined)
})
