import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

const defaults = {
  useEmptyPassword: false,
  enableExecChannel: true,
  enableResourceMonitoring: true,
  resourceMonitoringIntervalSeconds: 1,
  resourceMonitoringMetrics: [],
  resourceMonitoringMetricOrder: [],
  reconnectMode: 'none',
  legacyAlgorithms: false
}
const exports = {}
const source = readFileSync(new URL('../../src/renderer/app/app-data.ts', import.meta.url), 'utf8')
vm.runInNewContext(
  ts.transpileModule(source, {
    compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
  }).outputText,
  {
    exports,
    require: (name) => {
      if (name === '@fileterm/core') {
        return {
          DEFAULT_RESOURCE_MONITORING_METRICS: [],
          DEFAULT_RESOURCE_MONITORING_METRIC_ORDER: [],
          DEFAULT_SSH_CONNECTION_DEFAULTS: defaults
        }
      }
      if (name === '../i18n') return { t: { defaultGroup: 'Default', copy: 'Copy' } }
      throw new Error(`Unexpected import ${name}`)
    }
  }
)

const profile = {
  id: 'profile-1',
  type: 'ssh',
  name: 'Test server',
  host: 'example.com',
  port: 22,
  username: 'user',
  group: 'Default',
  remotePath: '.'
}

test('new connections default to local files and saved profile modes restore when editing', () => {
  assert.equal(exports.defaultForm.filePaneMode, 'local')
  assert.equal(exports.profileToForm(profile).filePaneMode, 'local')
  assert.equal(exports.profileToForm({ ...profile, filePaneMode: 'remote-tree' }).filePaneMode, 'remote-tree')
})

test('connection edit restores saved tags and accepts legacy profiles without tags', () => {
  const tags = ['production', '数据库']
  assert.deepEqual(exports.profileToForm({ ...profile, tags }).tags, tags)
  assert.equal(exports.profileToForm(profile).tags, undefined)
})

test('no-delete mode survives opening a saved SSH or SFTP profile for editing', () => {
  for (const type of ['ssh', 'sftp']) {
    assert.equal(exports.profileToForm({ ...profile, type, sftpNoDelete: true }).sftpNoDelete, true)
    assert.equal(exports.profileToForm({ ...profile, type }).sftpNoDelete, false)
  }
})

test('each saved connection restores its own local default directory in the edit form', () => {
  for (const type of ['ssh', 'sftp', 'ftp']) {
    assert.equal(exports.profileToForm({ ...profile, type, localPath: '/projects/a' }).localPath, '/projects/a')
    assert.equal(exports.profileToForm({ ...profile, type, localPath: '/projects/b' }).localPath, '/projects/b')
    assert.equal(exports.profileToForm({ ...profile, type }).localPath, '')
  }
})

test('terminal following restores explicit settings and preserves legacy path defaults', () => {
  assert.equal(exports.defaultForm.followShellCwd, true)
  assert.equal(exports.profileToForm({ ...profile, remotePath: '/srv' }).followShellCwd, false)
  assert.equal(exports.profileToForm({ ...profile, remotePath: '/' }).followShellCwd, true)
  assert.equal(exports.profileToForm({ ...profile, remotePath: '/', followShellCwd: false }).followShellCwd, false)
  assert.equal(exports.profileToForm({ ...profile, remotePath: '/srv', followShellCwd: true }).followShellCwd, true)
})

test('copying a connection prepares a new draft with settings and references the saved password without exposing it', () => {
  const source = {
    ...profile,
    authType: 'privateKey',
    privateKeyId: 'key-1',
    tags: ['production'],
    hasSavedPassword: true,
    password: 'secret',
    proxy: { type: 'socks5', host: 'proxy.example.com', port: 1080, password: 'proxy-secret' },
    trustedHostFingerprint: 'SHA256:original'
  }
  const draft = exports.profileToCopyForm(source, defaults)
  assert.equal(draft.name, 'Test server (Copy)')
  assert.equal(draft.group, source.group)
  assert.equal(draft.host, source.host)
  assert.equal(draft.privateKeyId, source.privateKeyId)
  assert.deepEqual(draft.tags, source.tags)
  assert.equal(draft.id, undefined)
  assert.equal(draft.password, '')
  assert.equal(draft.copyPasswordFromProfileId, source.id)
  assert.equal(draft.trustedHostFingerprint, '')
  assert.equal(draft.proxy.password, undefined)
  assert.equal(source.proxy.password, 'proxy-secret')
})
