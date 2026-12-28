import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import * as filetermCore from '@fileterm/core'
import * as React from 'react'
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
  const vnc = changeConnectionProtocol({ ...rdp, rdpStandardSecurity: true }, 'vnc', {})
  assert.equal(vnc.port, 5900)
  assert.equal(vnc.rdpStandardSecurity, undefined)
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

test('RDP only forwards held buttons from a canvas press and releases them when switching views', async () => {
  const inputs = []
  const frames = new Map()
  let frameId = 0
  const modules = {
    react: { useRef: (current) => ({ current }) },
    '../../../bridge/tauri-api': { sendDesktopInput: async (_tabId, _generation, input) => inputs.push(input) },
    '../../i18n': { t: {} },
    './desktop-input': load('workspace/desktop-input.ts')
  }
  const { useDesktopInput } = load('workspace/use-desktop-input.ts', {
    window: {
      requestAnimationFrame: (callback) => {
        frames.set(++frameId, callback)
        return frameId
      },
      cancelAnimationFrame: (id) => frames.delete(id)
    },
    require: (name) => modules[name]
  })
  const captured = new Set()
  const canvas = {
    width: 100,
    height: 100,
    focus() {},
    getBoundingClientRect: () => ({ left: 0, top: 0, width: 100, height: 100 }),
    setPointerCapture: (id) => captured.add(id),
    hasPointerCapture: (id) => captured.has(id),
    releasePointerCapture: (id) => captured.delete(id)
  }
  const input = useDesktopInput({
    tabId: 'rdp',
    isRdp: true,
    active: true,
    ready: true,
    connected: true,
    generation: { current: 1 },
    canvas: { current: canvas },
    keys: { current: new Map() },
    pointer: { current: { x: 0, y: 0, buttons: 0 } }
  })
  function mouse(type, buttons, x) {
    input.mouse({ type, buttons, currentTarget: canvas, pointerId: 1, clientX: x, clientY: 10 })
  }
  async function flush() {
    for (const callback of frames.values()) callback()
    await new Promise((resolve) => setImmediate(resolve))
    return inputs.splice(0).map(({ buttons, x }) => [buttons, x])
  }

  mouse('pointermove', 1, 10)
  assert.deepEqual(await flush(), [[0, 10]])
  mouse('pointerdown', 1, 20)
  mouse('pointermove', 3, 30)
  mouse('pointermove', 3, 40)
  assert.deepEqual(await flush(), [
    [1, 20],
    [5, 30],
    [5, 40]
  ])
  input.releasePointer()
  assert.equal(captured.size, 0)
  mouse('pointermove', 1, 50)
  assert.deepEqual(await flush(), [
    [0, 40],
    [0, 50]
  ])
  mouse('pointerdown', 1, 60)
  mouse('pointerup', 0, 60)
  assert.deepEqual(await flush(), [
    [1, 60],
    [0, 60]
  ])
  mouse('pointerdown', 1, 70)
  captured.delete(1)
  input.lostPointerCapture({ pointerId: 1 })
  mouse('pointermove', 1, 80)
  assert.deepEqual(await flush(), [
    [1, 70],
    [0, 70],
    [0, 80]
  ])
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
    .replace("import { isGpuCommandPacket, parseGpuCommandPacketAsync } from './desktop-egfx-protocol'", '')
    .replace("import { createDesktopEgfxRenderer, type DesktopEgfxRenderer } from './desktop-egfx-renderer'", '')
    .replace("import { drawDesktopFrame, parseDesktopFrame } from './desktop-input'", '')
  vm.runInNewContext(
    ts.transpileModule(src, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports: rendererExports,
      isGpuCommandPacket: egfxProtoModule.isGpuCommandPacket,
      parseGpuCommandPacketAsync: egfxProtoModule.parseGpuCommandPacketAsync,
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
    EGFX_AVC_MODE_444_V2_AUX,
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

  // Op 2: AVC420_FRAME on surface 5 with avcMode=4 (AVC444v2 aux), 1 blit, and 3-byte H.264 payload
  view.setUint8(24, EGFX_OP_AVC420_FRAME)
  view.setUint16(26, 5, true)
  view.setUint32(28, 19, true)
  view.setUint16(32, 1, true)
  view.setUint16(34, EGFX_AVC_MODE_444_V2_AUX, true)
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
  assert.equal(parsed.ops[1].avcMode, EGFX_AVC_MODE_444_V2_AUX)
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

test('Retina HiDPI canvas metrics and automatic Windows DPI scale map 1:1 physical pixels cleanly', () => {
  const {
    resolutionForDesktopViewport,
    resolveDesktopResolutionMode,
    resolveEffectiveRdpScale,
    computeDesktopCanvasMetrics
  } = load('workspace/desktop-display.ts', {
    require(name) {
      if (name === 'react') return React
      if (name === '@fileterm/core') return filetermCore
      if (name === '../../../bridge/tauri-api') return { probeTopologyServices: async () => [] }
      throw new Error(`Unexpected module: ${name}`)
    }
  })

  assert.equal(resolveDesktopResolutionMode('keep', true), 'keep')
  assert.equal(resolveDesktopResolutionMode('follow', true), 'follow')
  assert.equal(resolveDesktopResolutionMode('1600x900', true), '1600x900')
  assert.equal(resolveDesktopResolutionMode(undefined, true), 'follow')
  assert.equal(resolveDesktopResolutionMode(undefined, false), 'keep')
  assert.equal(resolveDesktopResolutionMode('follow', true, true), 'keep')
  assert.equal(resolveDesktopResolutionMode('1920x1080', true, true), '1920x1080')
  assert.equal(resolutionForDesktopViewport({ width: 1065, height: 727 }, true, 2), '2130x1454')
  assert.equal(resolutionForDesktopViewport({ width: 1065, height: 727 }, false, 2), '1064x726')
  assert.equal(resolutionForDesktopViewport({ width: 2130, height: 1454 }, true, 3), '3840x2160')
  assert.equal(resolutionForDesktopViewport({ width: 0, height: 0 }, true, 2), undefined)

  assert.equal(resolveEffectiveRdpScale(undefined, true, 2), 200)
  assert.equal(resolveEffectiveRdpScale(150, true, 2), 150)
  assert.equal(resolveEffectiveRdpScale(undefined, false, 2), undefined)

  const retinaActual = computeDesktopCanvasMetrics({
    remote: { width: 2360, height: 1656 },
    view: { width: 1180, height: 828 },
    displayMode: 'actual',
    retinaScale: true,
    dpr: 2,
    activeMonitor: 'all'
  })
  assert.equal(retinaActual.renderedCanvasWidth, 1180)
  assert.equal(retinaActual.renderedCanvasHeight, 828)
  assert.equal(retinaActual.pixelExact, true)
  assert.equal(retinaActual.useNearestFilter, true)
  assert.equal(retinaActual.displayScale, '100%')

  const retinaFit = computeDesktopCanvasMetrics({
    remote: { width: 2360, height: 1656 },
    view: { width: 1180, height: 828 },
    displayMode: 'fit',
    retinaScale: true,
    dpr: 2,
    activeMonitor: 'all'
  })
  assert.equal(retinaFit.renderedCanvasWidth, 1180)
  assert.equal(retinaFit.renderedCanvasHeight, 828)
  assert.equal(retinaFit.pixelExact, true)
  assert.equal(retinaFit.useNearestFilter, true)
  assert.equal(retinaFit.displayScale, '100%')

  const fractionalFit = computeDesktopCanvasMetrics({
    remote: { width: 2560, height: 1440 },
    view: { width: 1000, height: 700 },
    displayMode: 'fit',
    retinaScale: false,
    dpr: 2,
    activeMonitor: 'all'
  })
  assert.equal(fractionalFit.pixelExact, false)
  assert.equal(fractionalFit.useNearestFilter, false)
  assert.equal(fractionalFit.displayScale, '39%')
})

test('parseGpuCommandPacketAsync inflates deflate-raw GPU packets accurately', async () => {
  const {
    GPU_PACKET_FLAG,
    GPU_DEFLATE_FLAG,
    EGFX_OP_RESET_GRAPHICS,
    EGFX_OP_BITMAP_RGBA,
    parseGpuCommandPacket,
    parseGpuCommandPacketAsync
  } = load('workspace/desktop-egfx-protocol.ts', {
    Blob,
    Response,
    DecompressionStream
  })

  const pixels = new Uint8Array(4 * 4 * 4).fill(0x5a)
  const body = new Uint8Array(8 + 4 + (8 + 8 + pixels.byteLength))
  const bodyView = new DataView(body.buffer)
  bodyView.setUint8(0, EGFX_OP_RESET_GRAPHICS)
  bodyView.setUint32(4, 4, true)
  bodyView.setUint16(8, 640, true)
  bodyView.setUint16(10, 480, true)
  const op2 = 12
  bodyView.setUint8(op2, EGFX_OP_BITMAP_RGBA)
  bodyView.setUint16(op2 + 2, 1, true)
  bodyView.setUint32(op2 + 4, 8 + pixels.byteLength, true)
  bodyView.setUint16(op2 + 8, 12, true)
  bodyView.setUint16(op2 + 10, 20, true)
  bodyView.setUint16(op2 + 12, 4, true)
  bodyView.setUint16(op2 + 14, 4, true)
  body.set(pixels, op2 + 16)

  const compressedStream = new Blob([body]).stream().pipeThrough(new CompressionStream('deflate-raw'))
  const compressed = new Uint8Array(await new Response(compressedStream).arrayBuffer())
  const packet = new Uint8Array(12 + compressed.byteLength)
  const headerView = new DataView(packet.buffer)
  headerView.setUint32(0, 15, true)
  headerView.setUint16(4, 640, true)
  headerView.setUint16(6, 480, true)
  headerView.setUint32(8, (GPU_PACKET_FLAG | GPU_DEFLATE_FLAG | 2) >>> 0, true)
  packet.set(compressed, 12)

  assert.throws(() => parseGpuCommandPacket(packet.buffer), /requires async parser/)
  const parsed = await parseGpuCommandPacketAsync(packet.buffer)
  assert.equal(parsed.generation, 15)
  assert.equal(parsed.width, 640)
  assert.equal(parsed.height, 480)
  assert.equal(parsed.ops.length, 2)
  assert.equal(parsed.ops[0].kind, 'resetGraphics')
  assert.equal(parsed.ops[1].kind, 'bitmapRgba')
  assert.equal(parsed.ops[1].surfaceId, 1)
  assert.equal(parsed.ops[1].x, 12)
  assert.equal(parsed.ops[1].y, 20)
  assert.deepEqual([...parsed.ops[1].rgba], [...pixels])
})

test('parseGpuCommandPacket parses bitmap BGRA flag and peekGpuPacketMeta reads header state', () => {
  const {
    GPU_PACKET_FLAG,
    GPU_MORE_PENDING_FLAG,
    EGFX_OP_BITMAP_RGBA,
    EGFX_BITMAP_FLAG_BGRA,
    parseGpuCommandPacket,
    peekGpuPacketMeta
  } = load('workspace/desktop-egfx-protocol.ts')

  assert.equal(peekGpuPacketMeta(new Uint8Array([1, 2, 3]).buffer), null)

  const pixels = new Uint8Array(2 * 2 * 4).fill(0x22)
  const opBytes = 8 + 8 + pixels.byteLength
  const pkt = new Uint8Array(12 + opBytes * 2)
  const view = new DataView(pkt.buffer)
  view.setUint32(0, 19, true)
  view.setUint16(4, 320, true)
  view.setUint16(6, 240, true)
  view.setUint32(8, (GPU_PACKET_FLAG | GPU_MORE_PENDING_FLAG | 2) >>> 0, true)

  // Op 1: flags=0 (RGBA)
  view.setUint8(12, EGFX_OP_BITMAP_RGBA)
  view.setUint8(13, 0)
  view.setUint16(14, 1, true)
  view.setUint32(16, 8 + pixels.byteLength, true)
  view.setUint16(20, 0, true)
  view.setUint16(22, 0, true)
  view.setUint16(24, 2, true)
  view.setUint16(26, 2, true)
  pkt.set(pixels, 28)

  // Op 2: flags=1 (BGRA)
  const off2 = 12 + opBytes
  view.setUint8(off2, EGFX_OP_BITMAP_RGBA)
  view.setUint8(off2 + 1, EGFX_BITMAP_FLAG_BGRA)
  view.setUint16(off2 + 2, 1, true)
  view.setUint32(off2 + 4, 8 + pixels.byteLength, true)
  view.setUint16(off2 + 8, 4, true)
  view.setUint16(off2 + 10, 6, true)
  view.setUint16(off2 + 12, 2, true)
  view.setUint16(off2 + 14, 2, true)
  pkt.set(pixels, off2 + 16)

  assert.deepEqual({ ...peekGpuPacketMeta(pkt.buffer) }, { generation: 19, hasMore: true })
  const parsed = parseGpuCommandPacket(pkt.buffer)
  assert.equal(parsed.ops.length, 2)
  assert.equal(parsed.ops[0].bgra, false)
  assert.equal(parsed.ops[1].bgra, true)
})

test('createDesktopEgfxRenderer uploads bitmapRgba directly via texSubImage2D without reallocating textures', async () => {
  const protoModule = load('workspace/desktop-egfx-protocol.ts')
  const shadersModule = load('workspace/desktop-egfx-shaders.ts')
  const rendererExports = {}
  const src = readFileSync(
    new URL('../../src/renderer/features/workspace/desktop-egfx-renderer.ts', import.meta.url),
    'utf8'
  )
  const rewritten = src
    .replace(/import\s*\{[\s\S]*?\}\s*from\s*'\.\/desktop-egfx-protocol'/, '')
    .replace(/import\s*\{[\s\S]*?\}\s*from\s*'\.\/desktop-egfx-shaders'/, '')
    .replace("import { createAvc444GpuCombiner } from './desktop-egfx-avc444'", '')
    .replace("import { WebCodecsH264Decoder } from './desktop-h264'", '')
  const submitCalls = []
  vm.runInNewContext(
    ts.transpileModule(rewritten, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports: rendererExports,
      ...protoModule,
      ...shadersModule,
      createAvc444GpuCombiner: () => ({
        applyFrame: async () => 'unsupported',
        compositeRects: () => {},
        deleteSurface: () => {},
        clearSurfaces: () => {},
        handleContextLost: () => {},
        handleContextRestored: () => {},
        dispose: () => {}
      }),
      WebCodecsH264Decoder: class {
        submit(data, wantFrame) {
          submitCalls.push({ len: data.byteLength, wantFrame })
          if (!wantFrame) return null
          return Promise.resolve({
            displayWidth: 100,
            displayHeight: 100,
            close() {}
          })
        }
        dispose() {}
      }
    }
  )

  const texImages = []
  const subUploads = []
  const shaderSources = []
  const programUses = []
  let drawArraysCount = 0
  let nextTexId = 1
  let boundTex = null
  const glMock = {
    VERTEX_SHADER: 1,
    FRAGMENT_SHADER: 2,
    COMPILE_STATUS: 3,
    LINK_STATUS: 4,
    TEXTURE0: 5,
    TEXTURE_2D: 6,
    TEXTURE_WRAP_S: 7,
    TEXTURE_WRAP_T: 8,
    CLAMP_TO_EDGE: 9,
    TEXTURE_MIN_FILTER: 10,
    TEXTURE_MAG_FILTER: 11,
    LINEAR: 12,
    NEAREST: 13,
    RGBA8: 14,
    RGBA: 15,
    UNSIGNED_BYTE: 16,
    FRAMEBUFFER: 17,
    COLOR_ATTACHMENT0: 18,
    COLOR_BUFFER_BIT: 19,
    UNPACK_ALIGNMENT: 20,
    UNPACK_PREMULTIPLY_ALPHA_WEBGL: 21,
    UNPACK_FLIP_Y_WEBGL: 22,
    UNPACK_ROW_LENGTH: 23,
    TRIANGLE_STRIP: 24,
    createShader: (type) => ({ type }),
    shaderSource: (shader, source) => shaderSources.push({ type: shader.type, source }),
    compileShader: () => {},
    getShaderParameter: () => true,
    deleteShader: () => {},
    createProgram: () => ({ id: shaderSources.length }),
    attachShader: () => {},
    linkProgram: () => {},
    getProgramParameter: () => true,
    deleteProgram: () => {},
    getUniformLocation: () => ({}),
    uniform1i: () => {},
    uniform1f: () => {},
    uniform4f: () => {},
    useProgram: (program) => programUses.push(program.id),
    createTexture: () => ({ id: nextTexId++ }),
    deleteTexture: () => {},
    createFramebuffer: () => ({}),
    deleteFramebuffer: () => {},
    framebufferTexture2D: () => {},
    bindFramebuffer: () => {},
    clearColor: () => {},
    clear: () => {},
    createVertexArray: () => ({}),
    deleteVertexArray: () => {},
    bindVertexArray: () => {},
    activeTexture: () => {},
    bindTexture: (_target, tex) => {
      boundTex = tex
    },
    texParameteri: () => {},
    pixelStorei: () => {},
    texImage2D: (_t, _l, _if, w, h, _b, _f, _ty, pixels) => texImages.push({ tex: boundTex, w, h, pixels }),
    texSubImage2D: (_t, _l, x, y, w, h, _f, _ty, pixels) =>
      subUploads.push({ tex: boundTex, x, y, w, h, len: pixels ? pixels.byteLength : null }),
    viewport: () => {},
    drawArrays: () => {
      drawArraysCount += 1
    }
  }

  const renderer = rendererExports.createDesktopEgfxRenderer(glMock)
  const canvas = { width: 0, height: 0 }
  const rgba = new Uint8Array(8 * 8 * 4).fill(0x7f)
  await renderer.execute(
    {
      generation: 1,
      width: 100,
      height: 100,
      hasMore: false,
      ops: [
        { kind: 'createSurface', surfaceId: 3, width: 100, height: 100 },
        { kind: 'mapSurface', surfaceId: 3, originX: 0, originY: 0, targetW: 0, targetH: 0 },
        { kind: 'bitmapRgba', surfaceId: 3, x: 10, y: 12, w: 8, h: 8, rgba, bgra: false }
      ]
    },
    canvas,
    false
  )

  // Only createSurface allocates a surface texture; RGBA bitmapRgba uploads directly via texSubImage2D.
  assert.equal(texImages.length, 1)
  assert.equal(subUploads.length, 1)
  assert.equal(subUploads[0].tex, texImages[0].tex)
  assert.equal(subUploads[0].x, 10)
  assert.equal(subUploads[0].y, 12)
  assert.equal(subUploads[0].w, 8)
  assert.equal(subUploads[0].h, 8)
  assert.equal(subUploads[0].len, rgba.byteLength)
  // Only the final present() blit calls drawArrays; bitmapRgba itself does zero FBO shader blits.
  assert.equal(drawArraysCount, 1)

  // BGRA bitmap grows persistent bgraTex once and reuses it on smaller/same rects with GPU .bgr shader.
  assert.ok(shaderSources.some((entry) => entry.source.includes('.bgr')))
  const bgraLarge = new Uint8Array(12 * 10 * 4).fill(0x33)
  const bgraSmall = new Uint8Array(6 * 6 * 4).fill(0x44)
  await renderer.execute(
    {
      generation: 1,
      width: 100,
      height: 100,
      hasMore: false,
      ops: [
        { kind: 'bitmapRgba', surfaceId: 3, x: 2, y: 4, w: 12, h: 10, rgba: bgraLarge, bgra: true },
        { kind: 'bitmapRgba', surfaceId: 3, x: 20, y: 20, w: 6, h: 6, rgba: bgraSmall, bgra: true }
      ]
    },
    canvas,
    false
  )
  // bgraTex grew once to 12x10 (texImages.length goes from 1 -> 2), then reused without reallocation.
  assert.equal(texImages.length, 2)
  assert.equal(texImages[1].w, 12)
  assert.equal(texImages[1].h, 10)
  assert.equal(texImages[1].pixels, null)

  // Coalesced packet with 2 identical-rect AVC420 frames skips VideoFrame retrieval on the superseded frame.
  const avcBlits = [{ srcX: 0, srcY: 0, dstX: 0, dstY: 0, w: 100, h: 100 }]
  const h264a = new Uint8Array([0, 0, 0, 1, 0x65])
  const h264b = new Uint8Array([0, 0, 0, 1, 0x41])
  await renderer.execute(
    {
      generation: 1,
      width: 100,
      height: 100,
      hasMore: false,
      ops: [
        { kind: 'avc420Frame', surfaceId: 3, avcMode: protoModule.EGFX_AVC_MODE_420, blits: avcBlits, h264: h264a },
        { kind: 'avc420Frame', surfaceId: 3, avcMode: protoModule.EGFX_AVC_MODE_420, blits: avcBlits, h264: h264b }
      ]
    },
    canvas,
    false
  )
  assert.deepEqual(submitCalls, [
    { len: 5, wantFrame: false },
    { len: 5, wantFrame: true }
  ])
  // videoTex was only uploaded once for the winning AVC frame.
  assert.equal(texImages.length, 3)
  renderer.dispose()
})

test('desktop renderer executes pre-parsed GPU packets without re-parsing', async () => {
  const inputModule = load('workspace/desktop-input.ts', {
    ImageData: class {}
  })
  const rendererExports = {}
  const src = readFileSync(
    new URL('../../src/renderer/features/workspace/desktop-renderer.ts', import.meta.url),
    'utf8'
  )
    .replace("import { isGpuCommandPacket, parseGpuCommandPacketAsync } from './desktop-egfx-protocol'", '')
    .replace("import { createDesktopEgfxRenderer, type DesktopEgfxRenderer } from './desktop-egfx-renderer'", '')
    .replace("import { drawDesktopFrame, parseDesktopFrame } from './desktop-input'", '')
  const executed = []
  let asyncParseCalls = 0
  let isGpuCalls = 0
  vm.runInNewContext(
    ts.transpileModule(src, {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }).outputText,
    {
      exports: rendererExports,
      isGpuCommandPacket: () => {
        isGpuCalls += 1
        return false
      },
      parseGpuCommandPacketAsync: async () => {
        asyncParseCalls += 1
        throw new Error('should not re-parse pre-parsed GPU packet')
      },
      createDesktopEgfxRenderer: () => ({
        execute: async (packet) => {
          executed.push(packet)
        },
        present: () => {},
        handleContextLost: () => {},
        handleContextRestored: () => {},
        dispose: () => {}
      }),
      drawDesktopFrame: inputModule.drawDesktopFrame,
      parseDesktopFrame: inputModule.parseDesktopFrame,
      ImageData: class {}
    }
  )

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
    LINEAR: 14,
    UNPACK_PREMULTIPLY_ALPHA_WEBGL: 19,
    UNPACK_FLIP_Y_WEBGL: 20,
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
    useProgram: () => {},
    activeTexture: () => {},
    bindTexture: () => {},
    pixelStorei: () => {},
    texParameteri: () => {},
    getUniformLocation: () => ({}),
    uniform1i: () => {}
  }
  const canvas = {
    width: 0,
    height: 0,
    addEventListener: () => {},
    removeEventListener: () => {},
    getContext: (kind) => (kind === 'webgl2' ? glMock : null)
  }
  const renderer = rendererExports.createDesktopCanvasRenderer(canvas)
  const preParsed = {
    generation: 5,
    width: 800,
    height: 600,
    hasMore: true,
    ops: [{ kind: 'endFrame', frameId: 1 }]
  }
  const result = await renderer.draw(new ArrayBuffer(12), preParsed)
  assert.equal(isGpuCalls, 0)
  assert.equal(asyncParseCalls, 0)
  assert.equal(executed.length, 1)
  assert.equal(executed[0], preParsed)
  assert.deepEqual({ ...result }, { generation: 5, width: 800, height: 600, hasMore: true })
  renderer.dispose()
})
