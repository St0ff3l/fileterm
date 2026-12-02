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

test('parseDesktopFrame accepts up to 64 dirty regions and rejects 65', () => {
  const { parseDesktopFrame } = load('workspace/desktop-input.ts')
  const buildFrame = (count) => {
    const buf = new Uint8Array(12 + count * 12)
    const view = new DataView(buf.buffer)
    view.setUint32(0, 9, true)
    view.setUint16(4, 128, true)
    view.setUint16(6, 64, true)
    view.setUint32(8, count, true)
    for (let i = 0; i < count; i++) {
      const off = 12 + i * 12
      view.setUint16(off, i, true)
      view.setUint16(off + 2, 0, true)
      view.setUint16(off + 4, 1, true)
      view.setUint16(off + 6, 1, true)
    }
    return buf.buffer
  }
  const ok = parseDesktopFrame(buildFrame(64))
  assert.equal(ok.generation, 9)
  assert.equal(ok.patches.length, 64)
  assert.throws(() => parseDesktopFrame(buildFrame(65)), /Invalid desktop frame bounds/)
})

test('desktop renderer uses WebGL2 texSubImage2D without mutating pixels and falls back to 2D', async () => {
  const MockImageData = class {
    constructor(pixels, width, height) {
      Object.assign(this, { pixels, width, height })
    }
  }
  const inputModule = load('workspace/desktop-input.ts', { ImageData: MockImageData })
  const egfxProtoModule = load('workspace/desktop-egfx-protocol.ts')
  const rendererExports = {}
  const src = readFileSync(
    new URL('../../src/renderer/features/workspace/desktop-renderer.ts', import.meta.url),
    'utf8'
  )
    .replace("import { isGpuCommandPacket, parseGpuCommandPacket } from './desktop-egfx-protocol'", '')
    .replace("import { createDesktopEgfxRenderer, type DesktopEgfxRenderer } from './desktop-egfx-renderer'", '')
    .replace("import { drawDesktopFrame, parseDesktopFrame } from './desktop-input'", '')
  vm.runInNewContext(
    ts.transpileModule(src, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports: rendererExports,
      isGpuCommandPacket: egfxProtoModule.isGpuCommandPacket,
      parseGpuCommandPacket: egfxProtoModule.parseGpuCommandPacket,
      createDesktopEgfxRenderer: () => ({
        execute: async () => {},
        handleContextLost: () => {},
        handleContextRestored: () => {},
        dispose: () => {}
      }),
      drawDesktopFrame: inputModule.drawDesktopFrame,
      parseDesktopFrame: inputModule.parseDesktopFrame,
      ImageData: MockImageData
    }
  )

  const uploads = []
  const texImages = []
  let draws = 0
  const listeners = new Map()
  const glMock = {
    VERTEX_SHADER: 1,
    FRAGMENT_SHADER: 2,
    COMPILE_STATUS: 3,
    LINK_STATUS: 4,
    TEXTURE0: 5,
    TEXTURE_2D: 6,
    UNPACK_ALIGNMENT: 7,
    TEXTURE_WRAP_S: 8,
    TEXTURE_WRAP_T: 9,
    CLAMP_TO_EDGE: 10,
    TEXTURE_MIN_FILTER: 11,
    TEXTURE_MAG_FILTER: 12,
    NEAREST: 13,
    LINEAR: 14,
    RGBA8: 15,
    RGBA: 16,
    UNSIGNED_BYTE: 17,
    TRIANGLES: 18,
    UNPACK_PREMULTIPLY_ALPHA_WEBGL: 19,
    UNPACK_FLIP_Y_WEBGL: 20,
    FRAMEBUFFER: 21,
    createShader: () => ({}),
    shaderSource: () => {},
    compileShader: () => {},
    getShaderParameter: () => true,
    deleteShader: () => {},
    createProgram: () => ({}),
    attachShader: () => {},
    linkProgram: () => {},
    getProgramParameter: () => true,
    deleteProgram: () => {},
    createTexture: () => ({}),
    deleteTexture: () => {},
    createVertexArray: () => ({}),
    deleteVertexArray: () => {},
    bindVertexArray: () => {},
    bindFramebuffer: () => {},
    useProgram: () => {},
    activeTexture: () => {},
    bindTexture: () => {},
    pixelStorei: () => {},
    texParameteri: () => {},
    getUniformLocation: () => ({}),
    uniform1i: () => {},
    texImage2D: (_t, _l, _if, w, h, _b, _f, _ty, pixels) => texImages.push([w, h, pixels ? pixels.length : null]),
    texSubImage2D: (_t, _l, x, y, w, h, _f, _ty, pixels) => uploads.push([x, y, w, h, ...pixels]),
    viewport: () => {},
    drawArrays: () => {
      draws += 1
    }
  }
  const glCanvas = {
    width: 0,
    height: 0,
    addEventListener: (name, fn) => listeners.set(name, fn),
    removeEventListener: (name, fn) => {
      if (listeners.get(name) === fn) listeners.delete(name)
    },
    getContext: (kind) => (kind === 'webgl2' ? glMock : null)
  }
  const fullFrame = new Uint8Array([
    10, 0, 0, 0, 2, 0, 1, 0, 1, 0, 0, 0, 0, 0, 0, 0, 2, 0, 1, 0, 1, 2, 3, 4, 5, 6, 7, 8
  ])
  const frame = new Uint8Array([11, 0, 0, 0, 4, 0, 2, 0, 1, 0, 0, 0, 1, 0, 1, 0, 1, 0, 1, 0, 10, 20, 30, 0])
  let restored = 0
  const glRenderer = rendererExports.createDesktopCanvasRenderer(glCanvas, () => {
    restored += 1
  })
  assert.equal(glRenderer.mode, 'webgl2')
  await glRenderer.draw(fullFrame.buffer)
  assert.equal(draws, 1)
  assert.deepEqual([...texImages.map((item) => [...item])], [[2, 1, 8]])
  assert.equal(uploads.length, 0)

  const res = await glRenderer.draw(frame.buffer)
  assert.deepEqual({ ...res }, { generation: 11, width: 4, height: 2 })
  assert.equal(draws, 2)
  assert.deepEqual([...uploads.map((item) => [...item])], [[1, 1, 1, 1, 10, 20, 30, 0]])

  let prevented = false
  listeners.get('webglcontextlost')?.({
    preventDefault: () => {
      prevented = true
    }
  })
  assert.equal(prevented, true)
  await glRenderer.draw(frame.buffer)
  assert.equal(draws, 2)
  listeners.get('webglcontextrestored')?.()
  assert.equal(restored, 1)
  await glRenderer.draw(frame.buffer)
  assert.equal(draws, 3)
  glRenderer.dispose()

  const twoDDraws = []
  const canvas2d = {
    width: 0,
    height: 0,
    getContext: (kind) =>
      kind === '2d'
        ? {
            putImageData: ({ pixels, width, height }, x, y) => twoDDraws.push([x, y, width, height, ...pixels])
          }
        : null
  }
  const fallbackRenderer = rendererExports.createDesktopCanvasRenderer(canvas2d)
  assert.equal(fallbackRenderer.mode, '2d')
  await fallbackRenderer.draw(frame.buffer)
  assert.deepEqual([...twoDDraws], [[1, 1, 1, 1, 10, 20, 30, 255]])
})

test('H.264 access unit parser builds avcC record and length-prefixed AVCC slice payload', () => {
  const { parseH264AccessUnit, buildAvcC } = load('workspace/desktop-h264.ts')
  const annexB = new Uint8Array([
    0,
    0,
    0,
    1,
    0x67,
    0x42,
    0xc0,
    0x28, // SPS
    0,
    0,
    1,
    0x68,
    0xce,
    0x3c,
    0x80, // PPS
    0,
    0,
    0,
    1,
    0x09,
    0x10, // AUD (dropped)
    0,
    0,
    1,
    0x65,
    0x88,
    0x84,
    0x21 // IDR slice
  ])
  const parsed = parseH264AccessUnit(annexB)
  assert.equal(parsed.isKeyFrame, true)
  assert.equal(parsed.hasVcl, true)
  assert.deepEqual([...parsed.sps], [0x67, 0x42, 0xc0, 0x28])
  assert.deepEqual([...parsed.pps], [0x68, 0xce, 0x3c, 0x80])
  assert.deepEqual([...parsed.avccData], [0, 0, 0, 4, 0x65, 0x88, 0x84, 0x21])

  const { codec, description } = buildAvcC(parsed.sps, parsed.pps)
  assert.equal(codec, 'avc1.42c028')
  assert.equal(description[0], 1)
  assert.equal(description[4], 0xff)
  assert.equal(description[5], 0xe1)
})

test('GPU EGFX packet parser decodes ordered compositor and AVC420 commands', () => {
  const {
    GPU_PACKET_FLAG,
    GPU_MORE_PENDING_FLAG,
    EGFX_OP_RESET_GRAPHICS,
    EGFX_OP_AVC420_FRAME,
    isGpuCommandPacket,
    parseGpuCommandPacket
  } = load('workspace/desktop-egfx-protocol.ts')

  const buf = new Uint8Array(12 + (8 + 4) + (8 + 16 + 3))
  const view = new DataView(buf.buffer)
  view.setUint32(0, 7, true)
  view.setUint16(4, 1920, true)
  view.setUint16(6, 1080, true)
  view.setUint32(8, (GPU_PACKET_FLAG | GPU_MORE_PENDING_FLAG | 2) >>> 0, true)

  // Op 1: RESET_GRAPHICS (1920x1080)
  view.setUint8(12, EGFX_OP_RESET_GRAPHICS)
  view.setUint32(16, 4, true)
  view.setUint16(20, 1920, true)
  view.setUint16(22, 1080, true)

  // Op 2: AVC420_FRAME on surface 5 with 1 blit and 3-byte H.264 payload
  view.setUint8(24, EGFX_OP_AVC420_FRAME)
  view.setUint16(26, 5, true)
  view.setUint32(28, 19, true)
  view.setUint16(32, 1, true)
  view.setUint16(36, 10, true)
  view.setUint16(38, 20, true)
  view.setUint16(40, 10, true)
  view.setUint16(42, 20, true)
  view.setUint16(44, 100, true)
  view.setUint16(46, 50, true)
  buf.set([0x65, 0x88, 0x84], 48)

  assert.equal(isGpuCommandPacket(buf.buffer), true)
  const parsed = parseGpuCommandPacket(buf.buffer)
  assert.equal(parsed.generation, 7)
  assert.equal(parsed.hasMore, true)
  assert.equal(parsed.ops.length, 2)
  assert.equal(parsed.ops[0].kind, 'resetGraphics')
  assert.equal(parsed.ops[1].kind, 'avc420Frame')
  assert.equal(parsed.ops[1].surfaceId, 5)
  assert.deepEqual([...parsed.ops[1].h264], [0x65, 0x88, 0x84])

  view.setUint32(8, (GPU_PACKET_FLAG | 2) >>> 0, true)
  assert.equal(parseGpuCommandPacket(buf.buffer).hasMore, false)
})

test('WebCodecsH264Decoder pipelines FIFO frames and discards non-blocking aux frames', async () => {
  let closedCount = 0

  class FakeEncodedVideoChunk {
    constructor(init) {
      this.init = init
    }
  }
  class FakeVideoDecoder {
    constructor({ output }) {
      this.output = output
      this.state = 'unconfigured'
      this.decodeQueueSize = 0
    }
    configure() {
      this.state = 'configured'
    }
    decode(chunk) {
      this.decodeQueueSize += 1
      queueMicrotask(() => {
        this.decodeQueueSize = Math.max(0, this.decodeQueueSize - 1)
        this.output({
          timestamp: chunk.init.timestamp,
          displayWidth: 64,
          displayHeight: 64,
          close() {
            closedCount += 1
          }
        })
      })
    }
    reset() {
      this.state = 'unconfigured'
    }
    close() {
      this.state = 'closed'
    }
  }

  const { WebCodecsH264Decoder } = load('workspace/desktop-h264.ts', {
    VideoDecoder: FakeVideoDecoder,
    EncodedVideoChunk: FakeEncodedVideoChunk,
    setTimeout,
    clearTimeout
  })
  const decoder = new WebCodecsH264Decoder()
  const key = new Uint8Array([
    0, 0, 0, 1, 0x67, 0x42, 0xc0, 0x28, 0, 0, 0, 1, 0x68, 0xce, 0x3c, 0x80, 0, 0, 0, 1, 0x65, 0x88
  ])
  const aux = new Uint8Array([0, 0, 0, 1, 0x41, 0x9a])
  const p1 = decoder.submit(key, true)
  const p2 = decoder.submit(aux, false)
  assert.equal(p2, null)
  const frame1 = await p1
  assert.ok(frame1)
  assert.equal(frame1.displayWidth, 64)
  frame1.close()
  await new Promise((resolve) => setTimeout(resolve, 0))
  assert.equal(closedCount, 2)
  decoder.dispose()
})

test('PrintScreen mapping, Cmd-to-Ctrl remapping, and UTF-8 clipboard chunking work safely', () => {
  const { desktopKey, mapRemoteKeyboardEvent, chunkDesktopText } = load('workspace/desktop-input.ts', { TextEncoder })
  const prt = desktopKey('PrintScreen', 'PrintScreen', true)
  assert.equal(prt.code, 55)
  assert.equal(prt.extended, true)
  assert.equal(prt.keysym, 0xff61)

  assert.deepEqual({ ...mapRemoteKeyboardEvent('MetaLeft', 'Meta', true) }, { code: 'ControlLeft', key: 'Control' })
  assert.deepEqual({ ...mapRemoteKeyboardEvent('MetaRight', 'Meta', true) }, { code: 'ControlRight', key: 'Control' })
  assert.deepEqual({ ...mapRemoteKeyboardEvent('MetaLeft', 'Meta', false) }, { code: 'MetaLeft', key: 'Meta' })

  const repeated = '中文'.repeat(60) // 360 UTF-8 bytes (> 256)
  const chunks = chunkDesktopText(repeated, 256)
  assert.ok(chunks.length >= 2)
  assert.equal(chunks.join(''), repeated)
  for (const chunk of chunks) {
    assert.ok(new TextEncoder().encode(chunk).length <= 256)
  }
})
