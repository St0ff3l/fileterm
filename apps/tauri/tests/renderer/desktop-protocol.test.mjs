import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'

function load(path, globals = {}) {
  const exports = {}
  vm.runInNewContext(
    ts.transpileModule(readFileSync(new URL(`../../src/renderer/features/${path}`, import.meta.url), 'utf8'), {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    { exports, ...globals }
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

test('switching away from a desktop draft preserves its independent credentials and pin', () => {
  const { switchConnectionProtocolDraft } = load('connections/connection-modal-utils.ts')
  const drafts = new Map()
  const ssh = { type: 'ssh', host: 'host.test', name: 'Server', port: 22, username: 'ssh-user', password: 'ssh-pass' }
  const rdp = {
    ...switchConnectionProtocolDraft(drafts, ssh, 'rdp', {}, 'ssh'),
    port: 3391,
    username: 'rdp-user',
    password: 'rdp-pass',
    rdpFingerprint: 'a'.repeat(64)
  }
  const vnc = switchConnectionProtocolDraft(drafts, rdp, 'vnc', {}, 'ssh')
  assert.equal(vnc.name, 'Server · VNC')
  assert.equal(vnc.password, null)
  assert.equal(vnc.rdpFingerprint, undefined)
  assert.equal(switchConnectionProtocolDraft(drafts, vnc, 'rdp', {}, 'ssh'), rdp)
  assert.equal(switchConnectionProtocolDraft(drafts, rdp, 'ssh', {}, 'ssh'), ssh)
})

test('a sparse frame draws all of its rectangles in the same call', () => {
  const { drawDesktopFrame } = load('workspace/desktop-input.ts', {
    ImageData: class {
      constructor(pixels, width, height) {
        Object.assign(this, { pixels, width, height })
      }
    }
  })
  const bytes = new Uint8Array([
    42, 0, 0, 0, 8, 0, 6, 0, 2, 0, 0, 0, 1, 0, 2, 0, 1, 0, 1, 0, 10, 20, 30, 0, 7, 0, 5, 0, 1, 0, 1, 0, 50, 60, 70, 0
  ])
  const draws = []
  const canvas = {
    width: 0,
    height: 0,
    getContext: () => ({
      putImageData: ({ pixels, width, height }, x, y) => draws.push([x, y, width, height, ...pixels])
    })
  }
  assert.throws(() => drawDesktopFrame(canvas, bytes.slice(0, -1).buffer), /Invalid desktop frame bounds/)
  assert.equal(draws.length, 0)
  assert.equal(drawDesktopFrame(canvas, bytes.buffer), 42)
  assert.deepEqual([canvas.width, canvas.height], [8, 6])
  assert.deepEqual(draws, [
    [1, 2, 1, 1, 10, 20, 30, 255],
    [7, 5, 1, 1, 50, 60, 70, 255]
  ])
})

test('RDP trackpad input keeps scroll distance and coalesces compatible motion', () => {
  const { coalesceDesktopInput, desktopWheelDelta } = load('workspace/desktop-input.ts')
  assert.equal(desktopWheelDelta(-3.2, 0, true), -3)
  assert.equal(desktopWheelDelta(2, 1, true), 100)
  assert.equal(desktopWheelDelta(1, 2, true), 240)
  assert.equal(desktopWheelDelta(-3.2, 0, false), -120)
  const scroll = { kind: 'scroll', x: 20, y: 10, horizontal: false, delta: -25 }
  assert.equal(coalesceDesktopInput(scroll, scroll, true).delta, -50)
  assert.equal(coalesceDesktopInput(scroll, { ...scroll, delta: 25 }, true), undefined)
  assert.equal(coalesceDesktopInput(scroll, scroll, false), undefined)
  const pointer = { kind: 'pointer', x: 20, y: 10, buttons: 1 }
  assert.equal(coalesceDesktopInput(pointer, { ...pointer, x: 42 }, true).x, 42)
  assert.equal(coalesceDesktopInput(pointer, { ...pointer, buttons: 0 }, true), undefined)
})
