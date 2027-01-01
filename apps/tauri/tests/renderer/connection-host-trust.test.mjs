import { resolveSelectedTabIds } from '../../src/renderer/features/common/session-send-targets.ts'
import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import * as shared from '@fileterm/shared'
import { createTabLayout, getConnectionCapabilities } from '@fileterm/core'
import {
  changeConnectionProtocol,
  editSvnIdentity,
  svnProfileInput,
  switchConnectionProtocolDraft
} from '../../src/renderer/features/connections/connection-modal-utils.ts'
import * as queue from '../../src/renderer/hooks/ssh-interaction-queue.ts'
import {
  acceptConnectionTestHostTrust,
  invalidateChangedConnectionHostTrust,
  matchesTestedForm
} from '../../src/renderer/hooks/connection-host-trust.ts'

const draft = {
  type: 'ssh',
  name: 'Server',
  host: 'example.test',
  port: 22,
  username: 'user',
  password: 'test',
  group: 'Default',
  remotePath: '/',
  trustedHostFingerprint: ''
}
const request = {
  kind: 'host-verification',
  requestId: 'request-1',
  flowId: 'flow-1',
  tabId: 'connection-test-1',
  profileId: '',
  connectionName: 'Server',
  authenticationTarget: 'direct',
  hopIndex: 0,
  stage: 'host-key',
  sequence: 1,
  host: draft.host,
  port: draft.port,
  fingerprint: 'SHA256:accepted-key'
}

test('successful tests survive fingerprint writeback but never a changed destination', () => {
  assert.equal(matchesTestedForm(null, draft), false)
  assert.equal(matchesTestedForm(draft, draft), true)
  const trusted = acceptConnectionTestHostTrust(draft, request, null)
  assert.equal(matchesTestedForm(draft, trusted), true)
  assert.equal(matchesTestedForm(draft, { ...trusted, host: 'changed.test' }), false)
  assert.equal(matchesTestedForm(trusted, draft), false)
  const rdp = { ...draft, type: 'rdp' }
  assert.equal(matchesTestedForm(rdp, { ...rdp, rdpFingerprint: 'accepted' }), true)
})

// Execute the production hooks with deterministic state and IPC boundaries.
function hookHarness(file, dependencies, timers = { setTimeout, clearTimeout }) {
  const state = []
  let cursor = 0
  let effects = []
  const react = {
    useState(initial) {
      const slot = cursor++
      if (!(slot in state)) state[slot] = typeof initial === 'function' ? initial() : initial
      return [
        state[slot],
        (next) => {
          state[slot] = typeof next === 'function' ? next(state[slot]) : next
        }
      ]
    },
    useRef(initial) {
      const slot = cursor++
      if (!(slot in state)) state[slot] = { current: initial }
      return state[slot]
    },
    useCallback: (callback) => callback,
    useMemo: (factory) => factory(),
    useEffect(callback, deps) {
      const slot = cursor++
      if (!state[slot] || deps.some((value, index) => !Object.is(value, state[slot][index]))) {
        state[slot] = deps
        effects.push(callback)
      }
    }
  }
  const exports = {}
  const source = readFileSync(new URL('../../src/renderer/hooks/' + file + '.ts', import.meta.url), 'utf8')
  vm.runInNewContext(
    ts.transpileModule(source, { compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 } })
      .outputText,
    {
      exports,
      console,
      setTimeout: timers.setTimeout,
      clearTimeout: timers.clearTimeout,
      Error,
      require(name) {
        if (name === 'react') return react
        if (name === '@fileterm/shared') return shared
        if (name === '../features/connections/connection-modal-utils')
          return { changeConnectionProtocol, svnProfileInput }
        if (name === '../i18n') return dependencies[name] ?? { t: {} }
        if (name in dependencies) return dependencies[name]
        throw new Error('Unexpected dependency: ' + name)
      }
    }
  )
  return (name, options) => {
    cursor = 0
    effects = []
    const result = exports[name](options)
    effects.forEach((effect) => effect())
    return result
  }
}

async function interactionFixture({
  failure,
  responseGate,
  form = draft,
  prompt = request,
  editingProfileId = null
} = {}) {
  let listener
  let currentForm = { ...form }
  const responses = []
  const errors = []
  let acceptedCount = 0
  const canceledTabs = []
  const render = hookHarness('use-ssh-interactions', { './ssh-interaction-queue': queue })
  const options = {
    desktopApi: {
      onSshInteraction: async (callback) => {
        listener = callback
        return () => {}
      },
      showCurrentWindow: async () => {},
      resolveSshInteraction: async (_id, response) => {
        responses.push(response)
        if (responseGate) await responseGate
        if (failure) throw new Error(failure)
      }
    },
    isConnectionFormWindow: true,
    onCanceled: (tabId) => canceledTabs.push(tabId),
    onError: (_scope, error) => errors.push(error),
    onHostTrustAccepted: (accepted) => {
      acceptedCount++
      currentForm = acceptConnectionTestHostTrust(currentForm, accepted, editingProfileId)
    }
  }
  await render('useSshInteractions', options).waitForSshInteractionListener()
  const tabId = prompt.tabId.startsWith('connection-test-')
    ? render('useSshInteractions', options).beginConnectionTest()
    : prompt.tabId
  listener({ ...prompt, tabId })
  return {
    tabId,
    hook: render('useSshInteractions', options),
    canceledTabs,
    responses,
    errors,
    get form() {
      return currentForm
    },
    get acceptedCount() {
      return acceptedCount
    }
  }
}

const credentialsPrompt = {
  ...request,
  kind: 'credentials',
  stage: 'credentials',
  reason: 'missing-password',
  passwordRequired: true
}

test('background SSH prompts survive form toggles and only the stopped flow is dismissed', async () => {
  const render = hookHarness('use-ssh-interactions', { './ssh-interaction-queue': queue })
  let showPrompt
  let endFlow
  let registrations = 0
  const options = {
    isMainWorkspaceWindow: true,
    isConnectionFormOpen: false,
    desktopApi: {
      onSshInteraction: async (listener) => {
        registrations++
        showPrompt = listener
        return () => {}
      },
      onSshInteractionFlowEnded: (listener) => {
        endFlow = listener
        return () => {}
      },
      showCurrentWindow: async () => {}
    }
  }
  const current = () => render('useSshInteractions', options)
  await current().waitForSshInteractionListener()
  options.isConnectionFormOpen = true
  current()
  options.isConnectionFormOpen = false
  current()
  assert.equal(registrations, 1)
  showPrompt(credentialsPrompt)
  assert.equal(current().request, null)
  showPrompt({ ...credentialsPrompt, tabId: 'tab-1' })
  showPrompt({ ...credentialsPrompt, tabId: 'tab-2', flowId: 'flow-2', requestId: 'request-2' })
  assert.equal(current().request.requestId, 'request-1')
  endFlow('flow-1')
  assert.equal(current().request.requestId, 'request-2')
  endFlow('flow-2')
  assert.equal(current().request, null)
})

test('SSH login forwards the chosen key without requiring a password', async () => {
  const fixture = await interactionFixture({ prompt: credentialsPrompt })
  await fixture.hook.submitCredentials({ authType: 'privateKey', username: ' ops ', privateKeyId: 'key-1' })
  assert.deepEqual(
    fixture.responses.map((response) => JSON.parse(JSON.stringify(response))),
    [
      {
        kind: 'credentials',
        canceled: false,
        authType: 'privateKey',
        username: 'ops',
        privateKeyId: 'key-1'
      }
    ]
  )
})

test('SSH login retains password input exactly and trims only the username', async () => {
  const fixture = await interactionFixture({ prompt: credentialsPrompt })
  await fixture.hook.submitCredentials({ authType: 'password', username: ' ops ', password: '  secret  ' })
  assert.equal(fixture.responses[0].username, 'ops')
  assert.equal(fixture.responses[0].password, '  secret  ')
})

test('gateway login can submit only a password while Rust holds the ticket', async () => {
  const fixture = await interactionFixture({ prompt: { ...credentialsPrompt, passwordOnly: true } })
  await fixture.hook.submitCredentials({ authType: 'password', username: '', password: '' })
  assert.equal(fixture.responses.length, 0)
  await fixture.hook.submitCredentials({ authType: 'password', username: '', password: 'manual-fixture' })
  assert.equal(fixture.responses[0].password, 'manual-fixture')
  assert.equal(fixture.responses[0].username, '')
})

test('SSH login rejects an empty username, password, or key selection before IPC', async () => {
  const fixture = await interactionFixture({ prompt: credentialsPrompt })
  for (const input of [
    { authType: 'password', username: ' ', password: 'secret' },
    { authType: 'password', username: 'ops', password: '' },
    { authType: 'privateKey', username: 'ops', privateKeyId: '' }
  ])
    await fixture.hook.submitCredentials(input)
  assert.equal(fixture.responses.length, 0)
})

async function saveForm(form, editingProfileId = null, saveAgain = false) {
  const saved = []
  const requests = []
  let currentId = editingProfileId
  const render = hookHarness('use-app-data-operations', {
    '../app/app-utils': {},
    '../features/common/session-send-targets': {},
    './use-workspace-data-ops': { useWorkspaceDataOps: () => ({}) }
  })
  const options = {
    form,
    editingProfileId,
    desktopApi: {
      createProfile: async (payload) => {
        saved.push(payload)
        requests.push('create')
        return { createdProfileId: 'created-profile', profiles: [{ id: 'other' }, { id: 'created-profile' }] }
      },
      updateProfile: async (id, payload) => {
        saved.push(payload)
        requests.push(id)
        return { profiles: [{ id }] }
      }
    },
    setIsBusy() {},
    applySnapshot() {},
    closeConnectionForm() {
      assert.fail('save must keep the form open')
    },
    closeCurrentWindow() {
      assert.fail('save must keep the window open')
    },
    onProfileSaved(profile) {
      currentId = profile.id
    },
    setFormError(error) {
      if (error !== null) throw new Error(error)
    },
    formatError: (_scope, error) => String(error)
  }
  const event = { preventDefault() {} }
  assert.equal(await render('useAppDataOperations', options).handleSaveProfile(event), true)
  if (saveAgain) {
    assert.equal(
      await render('useAppDataOperations', { ...options, editingProfileId: currentId }).handleSaveProfile(event),
      true
    )
    assert.deepEqual(requests, ['create', 'created-profile'])
  }
  assert.equal(saved.length, saveAgain ? 2 : 1)
  return saved[0]
}

test('saving an open new connection twice creates once and updates the returned profile ID', async () => {
  await saveForm(draft, null, true)
})

test('SVN keeps a newly entered password only for the same normalized endpoint and username', () => {
  const form = { ...draft, type: 'svn', remotePath: 'svn://repo.test/研', username: 'reader', password: 'new' }
  assert.equal(editSvnIdentity(form, { remotePath: ' svn://repo.test:3690/%E7%A0%94 ' }).password, 'new')
  assert.equal(editSvnIdentity(form, { username: ' reader ' }).password, 'new')
  for (const remotePath of ['', 'svn://other.test/研', 'svn://repo.test/other', 'svn://repo.test:3691/研']) {
    assert.equal(editSvnIdentity(form, { remotePath }).password, '')
  }
  assert.equal(editSvnIdentity(form, { username: 'other' }).password, '')
  assert.equal(editSvnIdentity({ ...form, password: null }, { username: 'other' }).password, null)
})

test('SVN saves derive the endpoint from the repository URL and isolate unrelated protocol settings', async () => {
  for (const [remotePath, host, port] of [
    ['https://repo.test/project/trunk', 'repo.test', 443],
    ['http://repo.test/project', 'repo.test', 80],
    ['svn://repo.test/project', 'repo.test', 3690],
    ['svn://repo.test:3691/team@host', 'repo.test', 3691],
    ['https://[2001:db8::1]:9443/trunk', '2001:db8::1', 9443],
    ['file:///C:/Repositories/project', 'localhost', 0]
  ]) {
    const payload = await saveForm({ ...draft, type: 'svn', remotePath, localPath: '/tmp/wc', proxyPassword: 'unused' })
    assert.equal(payload.host, host)
    assert.equal(payload.port, port)
    assert.equal(payload.remotePath, remotePath)
    assert.equal(payload.localPath, '/tmp/wc')
    assert.equal(payload.proxyPassword, undefined)
    assert.equal(payload.trustedHostFingerprint, undefined)
    assert.equal(createTabLayout(payload), 'svn')
    assert.ok(Object.values(getConnectionCapabilities(payload)).every((value) => !value))
  }
})

test('SVN rejects credentials in URLs, unsupported schemes, remote file hosts and invalid ports', () => {
  for (const remotePath of [
    '',
    'svn+ssh://repo.test/project',
    'https://user:secret@repo.test/project',
    'https://@repo.test',
    'https://repo.test/project?token=value',
    'https://repo.test/#fragment',
    'file://other/share',
    'file:////other/share',
    'file://',
    'file://localhost',
    'file:///a%2Fb',
    'file:///a%5Cb',
    'file:///a%00b',
    'svn:///repo',
    'svn://host:0/project',
    'http://host:65536',
    'https://host/project\nname',
    'https://host\\name'
  ]) {
    assert.equal(svnProfileInput({ ...draft, type: 'svn', remotePath }), null)
  }
})

test('changing protocols keeps SVN URL, local working copy and credentials separate from SSH', () => {
  const drafts = new Map()
  const ssh = { ...draft, localPath: '/home/ssh' }
  const initial = switchConnectionProtocolDraft(drafts, ssh, 'svn', {})
  assert.equal(initial.remotePath, '')
  assert.equal(initial.localPath, '')
  assert.equal(initial.password, null)
  const svn = { ...initial, remotePath: 'https://repo.test/project', localPath: '/tmp/wc', password: 'other' }
  assert.equal(switchConnectionProtocolDraft(drafts, svn, 'ssh', {}), ssh)
  assert.equal(switchConnectionProtocolDraft(drafts, ssh, 'svn', {}), svn)
})

test('new connection: accept-and-save includes the tested key in the actual create payload', async () => {
  const fixture = await interactionFixture()
  await fixture.hook.acceptHostAndSave()
  assert.equal(fixture.responses[0].decision, 'accept-and-save')
  assert.equal(fixture.acceptedCount, 1)
  const saved = await saveForm(fixture.form)
  assert.equal(saved.trustedHostFingerprint, request.fingerprint)
  assert.equal(saved.host, request.host)
  assert.equal(saved.port, request.port)
})

test('existing connection: newly accepted key replaces the stale form key on update', async () => {
  const fixture = await interactionFixture({
    form: { ...draft, trustedHostFingerprint: 'SHA256:old' },
    prompt: { ...request, profileId: 'profile-1' },
    editingProfileId: 'profile-1'
  })
  await fixture.hook.acceptHostAndSave()
  assert.equal((await saveForm(fixture.form, 'profile-1')).trustedHostFingerprint, request.fingerprint)
})

test('only a resolved credential cancellation reports the originating tab', async () => {
  const fixture = await interactionFixture({ prompt: credentialsPrompt })
  await fixture.hook.cancelCredentials()
  assert.deepEqual(fixture.canceledTabs, [fixture.tabId])
  const failed = await interactionFixture({ prompt: credentialsPrompt, failure: 'IPC failed' })
  await failed.hook.cancelCredentials()
  assert.deepEqual(failed.canceledTabs, [])
})

for (const action of ['acceptHostOnce', 'rejectHost']) {
  test(action + ' does not save trust', async () => {
    const fixture = await interactionFixture()
    await fixture.hook[action]()
    assert.deepEqual(fixture.canceledTabs, action === 'rejectHost' ? [fixture.tabId] : [])
    assert.equal(fixture.acceptedCount, 0)
    assert.equal((await saveForm(fixture.form)).trustedHostFingerprint, '')
  })
}

for (const failure of [
  'SSH interaction request is no longer pending',
  'SSH interaction receiver is no longer available',
  'IPC failed'
]) {
  test('failed acknowledgement does not save trust: ' + failure, async () => {
    const fixture = await interactionFixture({ failure })
    await fixture.hook.acceptHostAndSave()
    assert.equal(fixture.acceptedCount, 0)
    assert.equal(fixture.errors.length, 1)
    assert.equal(fixture.form.trustedHostFingerprint, '')
  })
}

test('accept-and-save waits for acknowledgement and ignores duplicate clicks', async () => {
  let acknowledge
  const responseGate = new Promise((resolve) => {
    acknowledge = resolve
  })
  const fixture = await interactionFixture({ responseGate })
  const pending = fixture.hook.acceptHostAndSave()
  await fixture.hook.acceptHostAndSave()
  assert.equal(fixture.acceptedCount, 0)
  acknowledge()
  await pending
  assert.equal(fixture.acceptedCount, 1)
  assert.equal(fixture.responses.length, 1)
})

test('other sessions, profiles, jump hosts and destinations cannot write the draft key', () => {
  for (const changes of [
    { tabId: 'tab-1' },
    { profileId: 'other' },
    { authenticationTarget: 'jump-host' },
    { host: 'other.test' },
    { port: 2222 }
  ]) {
    assert.equal(acceptConnectionTestHostTrust(draft, { ...request, ...changes }, null), draft)
  }
  const ftp = { ...draft, type: 'ftp' }
  assert.equal(acceptConnectionTestHostTrust(ftp, request, null), ftp)
})

test('target-hop trust normalizes IPv6 and default ports', () => {
  const form = { ...draft, host: ' [::1] ', port: 0, jumpProfileId: 'jump-1' }
  assert.equal(
    acceptConnectionTestHostTrust(form, { ...request, host: '::1', authenticationTarget: 'target' }, null)
      .trustedHostFingerprint,
    request.fingerprint
  )
})

test('destination changes invalidate trust; labels and credentials preserve it', () => {
  const accepted = acceptConnectionTestHostTrust(draft, request, null)
  for (const changes of [{ host: 'other.test' }, { port: 2222 }, { type: 'ftp' }, { jumpProfileId: 'jump-1' }]) {
    assert.equal(invalidateChangedConnectionHostTrust(accepted, { ...accepted, ...changes }).trustedHostFingerprint, '')
  }
  for (const changes of [{ name: 'New' }, { password: 'corrected' }, { host: ' example.test ' }]) {
    const next = { ...accepted, ...changes }
    assert.equal(invalidateChangedConnectionHostTrust(accepted, next), next)
  }
})

test('form setter clears changed destinations and fresh drafts do not inherit trust', () => {
  const render = hookHarness('use-workspace-modals', {
    '../app/app-data': { defaultForm: draft },
    './connection-host-trust': { invalidateChangedConnectionHostTrust }
  })
  const options = { folders: [], profiles: [], connectionDefaults: {} }
  let modals = render('useWorkspaceModals', options)
  modals.setForm((current) => acceptConnectionTestHostTrust(current, request, null))
  modals = render('useWorkspaceModals', options)
  assert.equal(modals.form.trustedHostFingerprint, request.fingerprint)
  modals.updateForm((current) => ({ ...current, host: 'other.test' }))
  modals = render('useWorkspaceModals', options)
  assert.equal(modals.form.trustedHostFingerprint, '')
  modals.setForm(draft)
  modals.setForm((current) => acceptConnectionTestHostTrust(current, request, null))
  modals.closeConnectionForm()
  modals.openCreateModal()
  assert.equal(render('useWorkspaceModals', options).form.trustedHostFingerprint, '')
})

test('the version control panel starts a fresh SVN repository without reusing an edited SSH draft', () => {
  const render = hookHarness('use-workspace-modals', {
    '../app/app-data': { defaultForm: draft },
    './connection-host-trust': { invalidateChangedConnectionHostTrust }
  })
  const options = { folders: [], profiles: [], connectionDefaults: {} }
  const modals = render('useWorkspaceModals', options)
  modals.setEditingProfileId('ssh-profile')
  modals.setForm({ ...draft, password: 'previous', remotePath: '/old' })
  modals.openCreateSvnConnection()
  const next = render('useWorkspaceModals', options)
  assert.equal(next.showConnectionForm, true)
  assert.equal(next.editingProfileId, null)
  assert.equal(next.form.type, 'svn')
  assert.equal(next.form.username, '')
  assert.equal(next.form.password, null)
  assert.equal(next.form.remotePath, '')
})

test('RDP certificate approval pins only the matching form and only when saving trust', async () => {
  const form = { ...draft, type: 'rdp', port: 3389 }
  const prompt = { ...request, protocol: 'rdp', port: 3389, fingerprint: 'a'.repeat(64) }
  const once = await interactionFixture({ form, prompt })
  await once.hook.acceptHostOnce()
  assert.equal(once.form.rdpFingerprint, undefined)

  const saved = await interactionFixture({ form, prompt })
  await saved.hook.acceptHostAndSave()
  assert.equal(saved.form.rdpFingerprint, prompt.fingerprint)
  assert.equal(saved.form.trustedHostFingerprint, '')
  assert.equal(invalidateChangedConnectionHostTrust(saved.form, { ...saved.form, port: 3390 }).rdpFingerprint, '')
  assert.equal(acceptConnectionTestHostTrust({ ...form, type: 'ssh' }, prompt, null).rdpFingerprint, undefined)
})

test('connection testing reports only the endpoint required by the selected protocol', async () => {
  const errors = []
  const render = hookHarness('use-app-data-operations', {
    '../app/app-utils': {},
    '../features/common/session-send-targets': {},
    './use-workspace-data-ops': { useWorkspaceDataOps: () => ({}) },
    '../i18n': {
      t: {
        connectionHostRequired: 'host required',
        serialDevicePathRequired: 'serial device required',
        serialBaudInvalid: 'invalid rate',
        serialBaudOutOfRange: 'rate out of range'
      }
    }
  })
  for (const type of ['rdp', 'vnc', 'serial']) {
    const hook = render('useAppDataOperations', {
      form: { type, host: '', devicePath: '' },
      setFormError: (error) => errors.push(error)
    })
    assert.equal(await hook.handleTestConnection(), false)
  }
  for (const baudRate of [0, 4294967296]) {
    const hook = render('useAppDataOperations', {
      form: { type: 'serial', host: '', devicePath: 'COM1', baudRate },
      setFormError: (error) => errors.push(error)
    })
    assert.equal(await hook.handleTestConnection(), false)
  }
  assert.deepEqual(errors, [
    'host required',
    'host required',
    'serial device required',
    'invalid rate',
    'rate out of range'
  ])
})

test('template dispatch keeps a focused split leaf out of SSH broadcasts', async () => {
  const sent = []
  const failures = []
  const sessions = Object.fromEntries(
    ['right', 'root', 'peer'].map((id) => [id, { connected: true, aiSessionRevision: `rev-${id}` }])
  )
  const render = hookHarness('use-app-data-operations', {
    '../app/app-utils': {
      settledResultsError: (_scope, results) =>
        results.some((result) => result.status === 'rejected') ? new Error('target unavailable') : null
    },
    '../features/common/session-send-targets': { resolveSelectedTabIds },
    './use-workspace-data-ops': { useWorkspaceDataOps: () => ({}) }
  })
  const hook = render('useAppDataOperations', {
    desktopApi: {
      executeCommandTemplate: async (id, _command, _args, options) => sent.push([id, options.sessionRevision])
    },
    sessions,
    activePaneTab: { id: 'right', paneRootTabId: 'root', sessionType: 'ssh' },
    sessionSendTargets: [{ tabId: 'root' }, { tabId: 'peer' }],
    setIsBusy() {},
    onError: (_scope, error) => failures.push(error)
  })
  for (const [scope, expected] of [
    ['current', ['right']],
    ['all-ssh', ['root', 'peer']],
    ['selected-ssh', ['peer']]
  ]) {
    await hook.executeCommandTemplate('template', [], {}, scope, ['right', 'peer', 'peer'])
    assert.deepEqual(
      sent.splice(0),
      expected.map((id) => [id, `rev-${id}`])
    )
  }
  assert.deepEqual(failures, [])
  sessions.peer.aiSessionRevision = undefined
  await hook.executeCommandTemplate('template', [], {}, 'all-ssh', [])
  assert.deepEqual(sent.splice(0), [['root', 'rev-root']])
  assert.equal(failures.length, 1)
})

test('connection test challenges belong only to the active test, including Web overlays', async () => {
  const render = hookHarness('use-ssh-interactions', { './ssh-interaction-queue': queue })
  let listener
  const accepted = []
  const options = {
    isMainWorkspaceWindow: true,
    isConnectionFormOpen: false,
    desktopApi: {
      onSshInteraction: async (callback) => {
        listener = callback
        return () => {}
      },
      showCurrentWindow: async () => {},
      resolveSshInteraction: async () => {}
    }
  }
  const current = () => render('useSshInteractions', options)
  await current().waitForSshInteractionListener()
  const old = current().beginConnectionTest(() => accepted.push('old'))
  await current().endConnectionTest(old)
  const active = current().beginConnectionTest(() => accepted.push('overlay'))
  listener({ ...request, tabId: old })
  assert.equal(current().request, null)
  listener({ ...request, tabId: active })
  assert.equal(current().request.tabId, active)
  await current().acceptHostAndSave()
  assert.deepEqual(accepted, ['overlay'])
  await current().endConnectionTest(active)
  listener({ ...request, requestId: 'late', tabId: active })
  assert.equal(current().request, null)
})

test('a test completion waits for an accepted host decision before releasing its owner', async () => {
  const render = hookHarness('use-ssh-interactions', { './ssh-interaction-queue': queue })
  let listener, release
  const accepted = []
  const gate = new Promise((resolve) => {
    release = resolve
  })
  const options = {
    isMainWorkspaceWindow: true,
    desktopApi: {
      onSshInteraction: async (callback) => {
        listener = callback
        return () => {}
      },
      showCurrentWindow: async () => {},
      resolveSshInteraction: async () => gate
    }
  }
  const current = () => render('useSshInteractions', options)
  await current().waitForSshInteractionListener()
  const id = current().beginConnectionTest(() => accepted.push('owner'))
  listener({ ...request, tabId: id })
  const resolving = current().acceptHostAndSave()
  let ended = false
  const ending = current()
    .endConnectionTest(id)
    .then(() => {
      ended = true
    })
  await Promise.resolve()
  assert.equal(ended, false)
  release()
  await resolving
  await ending
  assert.deepEqual(accepted, ['owner'])
  assert.equal(ended, true)
  assert.equal(current().request, null)
})

test('closing the owner discards its queued request and any late trust acknowledgement', async () => {
  const render = hookHarness('use-ssh-interactions', { './ssh-interaction-queue': queue })
  let listener, release
  const accepted = []
  const gate = new Promise((resolve) => {
    release = resolve
  })
  const options = {
    isMainWorkspaceWindow: true,
    desktopApi: {
      onSshInteraction: async (callback) => {
        listener = callback
        return () => {}
      },
      showCurrentWindow: async () => {},
      resolveSshInteraction: async () => gate
    }
  }
  const current = () => render('useSshInteractions', options)
  await current().waitForSshInteractionListener()
  const id = current().beginConnectionTest(() => accepted.push('closed'))
  listener({ ...request, tabId: id })
  const resolving = current().acceptHostAndSave()
  const ending = current().endConnectionTest(id)
  current().cancelConnectionTest(id)
  assert.equal(await ending, false)
  assert.equal(current().request, null)
  release()
  await resolving
  assert.deepEqual(accepted, [])
})

test('ending one concurrent test preserves the other test and normal session queue', async () => {
  const render = hookHarness('use-ssh-interactions', { './ssh-interaction-queue': queue })
  let listener
  const options = {
    isMainWorkspaceWindow: true,
    desktopApi: {
      onSshInteraction: async (callback) => {
        listener = callback
        return () => {}
      },
      showCurrentWindow: async () => {}
    }
  }
  const current = () => render('useSshInteractions', options)
  await current().waitForSshInteractionListener()
  const first = current().beginConnectionTest()
  const second = current().beginConnectionTest()
  listener({ ...credentialsPrompt, requestId: 'first', flowId: 'flow-first', tabId: first })
  listener({ ...credentialsPrompt, requestId: 'second', flowId: 'flow-second', tabId: second })
  listener({ ...credentialsPrompt, requestId: 'session', flowId: 'flow-session', tabId: 'session-tab' })
  await current().endConnectionTest(first)
  assert.equal(current().request.requestId, 'second')
  current().cancelConnectionTest(second)
  assert.equal(current().request.requestId, 'session')
})

test('a stuck host acknowledgement cannot keep a completed test busy indefinitely', async () => {
  let expire
  const timers = {
    setTimeout(callback, delay) {
      assert.equal(delay, 30_000)
      expire = callback
      return 1
    },
    clearTimeout() {}
  }
  const render = hookHarness('use-ssh-interactions', { './ssh-interaction-queue': queue }, timers)
  let listener, release
  const accepted = []
  const gate = new Promise((resolve) => {
    release = resolve
  })
  const options = {
    isMainWorkspaceWindow: true,
    desktopApi: {
      onSshInteraction: async (callback) => {
        listener = callback
        return () => {}
      },
      showCurrentWindow: async () => {},
      resolveSshInteraction: async () => gate
    }
  }
  const current = () => render('useSshInteractions', options)
  await current().waitForSshInteractionListener()
  const id = current().beginConnectionTest(() => accepted.push('expired'))
  listener({ ...request, tabId: id })
  const resolving = current().acceptHostAndSave()
  const ending = current().endConnectionTest(id)
  expire()
  assert.equal(await ending, false)
  assert.equal(current().request, null)
  release()
  await resolving
  assert.deepEqual(accepted, [])
})

test('desktop connection test forwards its owner and remains busy until ownership cleanup', async () => {
  const calls = [],
    busy = []
  let release
  const gate = new Promise((resolve) => {
    release = resolve
  })
  const render = hookHarness('use-app-data-operations', {
    '../app/app-utils': {},
    '../features/common/session-send-targets': {},
    './use-workspace-data-ops': { useWorkspaceDataOps: () => ({}) }
  })
  const hook = render('useAppDataOperations', {
    form: draft,
    editingProfileId: 'profile',
    isBusy: false,
    setIsBusy: (value) => busy.push(value),
    setFormError: () => {},
    waitForSshInteractionListener: async () => {},
    beginConnectionTest: () => 'connection-test-fixture',
    endConnectionTest: async (id) => {
      calls.push(['end', id])
      await gate
      return true
    },
    desktopApi: {
      testConnection: async (_form, profile, id) => {
        calls.push(['test', profile, id])
      }
    }
  })
  const running = hook.handleTestConnection()
  await new Promise((resolve) => setImmediate(resolve))
  assert.deepEqual(calls, [
    ['test', 'profile', 'connection-test-fixture'],
    ['end', 'connection-test-fixture']
  ])
  assert.deepEqual(busy, [true])
  assert.equal(await hook.handleTestConnection(), false)
  release()
  assert.equal(await running, true)
  assert.deepEqual(busy, [true, false])
})

test('desktop connection test reports an unconfirmed response as failure', async () => {
  const errors = [],
    busy = []
  const render = hookHarness('use-app-data-operations', {
    '../app/app-utils': {},
    '../features/common/session-send-targets': {},
    './use-workspace-data-ops': { useWorkspaceDataOps: () => ({}) },
    '../i18n': { t: { connectionTestConfirmationTimeout: 'confirmation timed out' } }
  })
  const hook = render('useAppDataOperations', {
    form: draft,
    editingProfileId: null,
    isBusy: false,
    setIsBusy: (value) => busy.push(value),
    setFormError: (value) => errors.push(value),
    formatError: (_scope, error) => error.message,
    waitForSshInteractionListener: async () => {},
    beginConnectionTest: () => 'connection-test-fixture',
    endConnectionTest: async () => false,
    desktopApi: { testConnection: async () => {} }
  })
  assert.equal(await hook.handleTestConnection(), false)
  assert.equal(errors.at(-1), 'confirmation timed out')
  assert.deepEqual(busy, [true, false])
})
