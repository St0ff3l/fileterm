import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

function load(path) {
  const exports = {}
  vm.runInNewContext(
    ts.transpileModule(readFileSync(new URL(`../../src/renderer/features/${path}`, import.meta.url), 'utf8'), {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    { exports }
  )
  return exports
}

test('switching from SSH to a desktop protocol resets the endpoint port and credentials', () => {
  const { changeConnectionProtocol } = load('connections/connection-modal-utils.ts')
  const ssh = {
    type: 'ssh',
    host: 'example.test',
    port: 4022,
    username: 'ssh-user',
    password: 'ssh-password',
    otpSecret: 'ssh-otp',
    jumpProfileIds: ['jump'],
    privateKeyId: 'key'
  }
  const rdp = changeConnectionProtocol(ssh, 'rdp', {})
  assert.equal(rdp.host, ssh.host)
  assert.equal(rdp.port, 3389)
  assert.equal(rdp.username, '')
  assert.equal(rdp.password, null)
  assert.equal(rdp.otpSecret, null)
  assert.equal(rdp.jumpProfileIds.length, 0)
  assert.equal(rdp.privateKeyId, undefined)
  assert.equal(ssh.port, 4022)
  assert.equal(changeConnectionProtocol(rdp, 'vnc', {}).port, 5900)
})

test('keyboard mapping keeps RDP scan codes and VNC keysyms distinct', () => {
  const { desktopKey } = load('workspace/desktop-input.ts')
  const deleteKey = desktopKey('Delete', 'Delete', false)
  assert.equal(deleteKey.code, 83)
  assert.equal(deleteKey.extended, true)
  assert.equal(deleteKey.keysym, 0xffff)
  assert.equal(deleteKey.down, false)
  assert.equal(desktopKey('KeyA', '中', true).keysym, 0x01004e2d)
})
