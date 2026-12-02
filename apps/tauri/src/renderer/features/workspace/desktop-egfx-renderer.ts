import {
  EGFX_AVC_MODE_420,
  EGFX_AVC_MODE_444_V1_AUX,
  EGFX_AVC_MODE_444_V1_MAIN,
  EGFX_AVC_MODE_444_V2_AUX,
  EGFX_AVC_MODE_444_V2_MAIN,
  type AvcBlitRect,
  type GpuOp,
  type ParsedGpuCommandPacket
} from './desktop-egfx-protocol'
import { createAvc444GpuCombiner } from './desktop-egfx-avc444'
import { WebCodecsH264Decoder } from './desktop-h264'

const BLIT_VERTEX_SHADER = `#version 300 es
uniform vec4 uSrcRect;
uniform vec4 uDstRect;
uniform float uFlipY;
out vec2 vUv;
void main() {
  vec2 unit = vec2(
    (gl_VertexID == 1 || gl_VertexID == 3) ? 1.0 : 0.0,
    (gl_VertexID == 2 || gl_VertexID == 3) ? 1.0 : 0.0
  );
  vUv = uSrcRect.xy + unit * uSrcRect.zw;
  vec2 ndc = uDstRect.xy + unit * uDstRect.zw;
  float y = uFlipY > 0.5 ? (1.0 - ndc.y * 2.0) : (ndc.y * 2.0 - 1.0);
  gl_Position = vec4(ndc.x * 2.0 - 1.0, y, 0.0, 1.0);
}
`

const BLIT_FRAGMENT_SHADER = `#version 300 es
precision mediump float;
uniform sampler2D uTex;
in vec2 vUv;
out vec4 outColor;
void main() {
  outColor = vec4(texture(uTex, vUv).rgb, 1.0);
}
`

type GpuSurface = {
  id: number
  width: number
  height: number
  texture: WebGLTexture
  fbo: WebGLFramebuffer
  mapped: boolean
  originX: number
  originY: number
  targetW: number
  targetH: number
}

type BlitProgram = {
  program: WebGLProgram
  srcRect: WebGLUniformLocation | null
  dstRect: WebGLUniformLocation | null
  flipY: WebGLUniformLocation | null
}

function compileShader(gl: WebGL2RenderingContext, type: number, source: string): WebGLShader | null {
  const shader = gl.createShader(type)
  if (!shader) return null
  gl.shaderSource(shader, source)
  gl.compileShader(shader)
  if (!gl.getShaderParameter(shader, gl.COMPILE_STATUS)) {
    gl.deleteShader(shader)
    return null
  }
  return shader
}

function createBlitProgram(gl: WebGL2RenderingContext): BlitProgram | null {
  const vs = compileShader(gl, gl.VERTEX_SHADER, BLIT_VERTEX_SHADER)
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, BLIT_FRAGMENT_SHADER)
  if (!vs || !fs) {
    if (vs) gl.deleteShader(vs)
    if (fs) gl.deleteShader(fs)
    return null
  }
  const program = gl.createProgram()
  if (!program) {
    gl.deleteShader(vs)
    gl.deleteShader(fs)
    return null
  }
  gl.attachShader(program, vs)
  gl.attachShader(program, fs)
  gl.linkProgram(program)
  gl.deleteShader(vs)
  gl.deleteShader(fs)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) {
    gl.deleteProgram(program)
    return null
  }
  gl.useProgram(program)
  const texLoc = gl.getUniformLocation(program, 'uTex')
  if (texLoc !== null) gl.uniform1i(texLoc, 0)
  return {
    program,
    srcRect: gl.getUniformLocation(program, 'uSrcRect'),
    dstRect: gl.getUniformLocation(program, 'uDstRect'),
    flipY: gl.getUniformLocation(program, 'uFlipY')
  }
}

function createSurfaceTarget(gl: WebGL2RenderingContext, id: number, width: number, height: number): GpuSurface | null {
  const texture = gl.createTexture()
  const fbo = gl.createFramebuffer()
  if (!texture || !fbo) {
    if (texture) gl.deleteTexture(texture)
    if (fbo) gl.deleteFramebuffer(fbo)
    return null
  }
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
  gl.bindFramebuffer(gl.FRAMEBUFFER, fbo)
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
  gl.clearColor(0, 0, 0, 1)
  gl.clear(gl.COLOR_BUFFER_BIT)
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  return { id, width, height, texture, fbo, mapped: false, originX: 0, originY: 0, targetW: 0, targetH: 0 }
}

function deleteSurfaceTarget(gl: WebGL2RenderingContext, surface: GpuSurface) {
  gl.deleteFramebuffer(surface.fbo)
  gl.deleteTexture(surface.texture)
}

type LostSurfaceSpec = {
  id: number
  width: number
  height: number
  mapped: boolean
  originX: number
  originY: number
  targetW: number
  targetH: number
}

export type DesktopEgfxRenderer = {
  execute(packet: ParsedGpuCommandPacket, canvas: HTMLCanvasElement, nearest: boolean): Promise<void>
  present(canvas: HTMLCanvasElement, nearest: boolean): void
  handleContextLost(): void
  handleContextRestored(gl: WebGL2RenderingContext): void
  dispose(): void
}

/**
 * Executes Rust-forwarded EGFX GPU commands directly in WebGL2, decoding AVC420
 * frames through per-surface WebCodecs `VideoDecoder`s into `VideoFrame` textures with zero CPU RGBA copies.
 */
export function createDesktopEgfxRenderer(
  initialGl: WebGL2RenderingContext,
  onDecoderError?: () => void
): DesktopEgfxRenderer {
  let gl = initialGl
  let blitProg = createBlitProgram(gl)
  const avc444 = createAvc444GpuCombiner(gl)
  let videoTex: WebGLTexture | null = gl.createTexture()
  let vao: WebGLVertexArrayObject | null = gl.createVertexArray?.() ?? null
  const surfaces = new Map<number, GpuSurface>()
  const cacheSlots = new Map<number, GpuSurface>()
  const decoders = new Map<number, WebCodecsH264Decoder>()
  const deferredAvcBlits = new Map<number, AvcBlitRect[]>()
  let lostSurfaceSpecs: LostSurfaceSpec[] = []
  let scratch: GpuSurface | null = null
  const texFilters = new WeakMap<WebGLTexture, number>()
  let videoTexW = 0
  let videoTexH = 0
  let outputWidth = 0
  let outputHeight = 0

  const getDecoder = (surfaceId: number): WebCodecsH264Decoder => {
    let decoder = decoders.get(surfaceId)
    if (!decoder) {
      decoder = new WebCodecsH264Decoder(onDecoderError)
      decoders.set(surfaceId, decoder)
    }
    return decoder
  }

  const disposeDecoders = () => {
    for (const decoder of decoders.values()) decoder.dispose()
    decoders.clear()
  }

  const initStaticTextures = () => {
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0)
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0)
    if (videoTex) {
      gl.bindTexture(gl.TEXTURE_2D, videoTex)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.LINEAR)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.LINEAR)
      texFilters.set(videoTex, gl.LINEAR)
    }
  }
  initStaticTextures()

  const clearSurfaces = () => {
    for (const surface of surfaces.values()) deleteSurfaceTarget(gl, surface)
    surfaces.clear()
    deferredAvcBlits.clear()
    avc444.clearSurfaces()
    disposeDecoders()
  }

  const clearAllGpuTargets = () => {
    clearSurfaces()
    for (const entry of cacheSlots.values()) deleteSurfaceTarget(gl, entry)
    cacheSlots.clear()
    if (scratch) {
      deleteSurfaceTarget(gl, scratch)
      scratch = null
    }
  }

  const ensureScratch = (w: number, h: number): GpuSurface | null => {
    if (scratch && scratch.width >= w && scratch.height >= h) return scratch
    if (scratch) deleteSurfaceTarget(gl, scratch)
    scratch = createSurfaceTarget(gl, -1, Math.max(w, 64), Math.max(h, 64))
    return scratch
  }

  const blitRect = (
    targetFbo: WebGLFramebuffer | null,
    targetW: number,
    targetH: number,
    srcTex: WebGLTexture,
    srcW: number,
    srcH: number,
    sx: number,
    sy: number,
    dx: number,
    dy: number,
    w: number,
    h: number,
    dstW: number,
    dstH: number,
    filter: number,
    flipY: boolean
  ) => {
    if (!blitProg || w <= 0 || h <= 0 || dstW <= 0 || dstH <= 0 || srcW <= 0 || srcH <= 0) return
    if (vao) gl.bindVertexArray(vao)
    gl.useProgram(blitProg.program)
    gl.bindFramebuffer(gl.FRAMEBUFFER, targetFbo)
    gl.viewport(0, 0, targetW, targetH)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, srcTex)
    if (texFilters.get(srcTex) !== filter) {
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter)
      gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter)
      texFilters.set(srcTex, filter)
    }
    gl.uniform4f(blitProg.srcRect, sx / srcW, sy / srcH, w / srcW, h / srcH)
    gl.uniform4f(blitProg.dstRect, dx / targetW, dy / targetH, dstW / targetW, dstH / targetH)
    gl.uniform1f(blitProg.flipY, flipY ? 1.0 : 0.0)
    gl.drawArrays(gl.TRIANGLE_STRIP, 0, 4)
  }

  const applyOp = async (
    op: GpuOp,
    prefetchedFrame?: Promise<VideoFrame | null> | null,
    deferComposite = false
  ): Promise<boolean> => {
    switch (op.kind) {
      case 'resetGraphics':
        outputWidth = op.width
        outputHeight = op.height
        clearSurfaces()
        return true
      case 'createSurface': {
        const existing = surfaces.get(op.surfaceId)
        if (existing) deleteSurfaceTarget(gl, existing)
        const created = createSurfaceTarget(gl, op.surfaceId, op.width, op.height)
        if (created) surfaces.set(op.surfaceId, created)
        return false
      }
      case 'deleteSurface': {
        const existing = surfaces.get(op.surfaceId)
        if (existing) {
          deleteSurfaceTarget(gl, existing)
          surfaces.delete(op.surfaceId)
        }
        deferredAvcBlits.delete(op.surfaceId)
        avc444.deleteSurface(op.surfaceId)
        const decoder = decoders.get(op.surfaceId)
        if (decoder) {
          decoder.dispose()
          decoders.delete(op.surfaceId)
        }
        return false
      }
      case 'mapSurface': {
        const surface = surfaces.get(op.surfaceId)
        if (surface) {
          surface.mapped = true
          surface.originX = op.originX
          surface.originY = op.originY
          surface.targetW = op.targetW
          surface.targetH = op.targetH
        }
        return true
      }
      case 'avc420Frame': {
        const pending =
          prefetchedFrame !== undefined
            ? prefetchedFrame
            : getDecoder(op.surfaceId).submit(op.h264, op.blits.length > 0)
        if (!op.blits.length) {
          if (pending) await pending
          return false
        }
        const frame = pending ? await pending : null
        if (!frame) return false
        try {
          const surface = surfaces.get(op.surfaceId)
          if (!surface || !videoTex || !op.blits.length) return false
          const isAux = op.avcMode === EGFX_AVC_MODE_444_V1_AUX || op.avcMode === EGFX_AVC_MODE_444_V2_AUX
          if (op.avcMode !== EGFX_AVC_MODE_420) {
            const gpuState = await avc444.applyFrame(
              op.surfaceId,
              surface.width,
              surface.height,
              surface.fbo,
              op.avcMode,
              op.blits,
              frame,
              true
            )
            if (gpuState !== 'unsupported') {
              const queued = deferredAvcBlits.get(op.surfaceId)
              const combined = queued ? [...queued, ...op.blits] : op.blits
              if (deferComposite) {
                deferredAvcBlits.set(op.surfaceId, combined)
                return false
              }
              deferredAvcBlits.delete(op.surfaceId)
              avc444.compositeRects(op.surfaceId, surface.width, surface.height, surface.fbo, combined)
              return true
            }
            if (isAux) return false
          }
          const srcW = frame.visibleRect?.width ?? (frame.displayWidth || frame.codedWidth)
          const srcH = frame.visibleRect?.height ?? (frame.displayHeight || frame.codedHeight)
          gl.bindTexture(gl.TEXTURE_2D, videoTex)
          if (videoTexW !== srcW || videoTexH !== srcH) {
            gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, frame)
            videoTexW = srcW
            videoTexH = srcH
          } else {
            gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, gl.RGBA, gl.UNSIGNED_BYTE, frame)
          }
          for (const blit of op.blits) {
            const w = Math.min(blit.w, srcW - blit.srcX, surface.width - blit.dstX)
            const h = Math.min(blit.h, srcH - blit.srcY, surface.height - blit.dstY)
            if (w <= 0 || h <= 0) continue
            blitRect(
              surface.fbo,
              surface.width,
              surface.height,
              videoTex,
              srcW,
              srcH,
              blit.srcX,
              blit.srcY,
              blit.dstX,
              blit.dstY,
              w,
              h,
              w,
              h,
              gl.NEAREST,
              false
            )
          }
          return true
        } finally {
          frame.close()
        }
      }
      case 'bitmapRgba': {
        const surface = surfaces.get(op.surfaceId)
        if (!surface || op.w <= 0 || op.h <= 0 || op.x >= surface.width || op.y >= surface.height) return false
        const w = Math.min(op.w, surface.width - op.x)
        const h = Math.min(op.h, surface.height - op.y)
        gl.activeTexture(gl.TEXTURE0)
        gl.bindTexture(gl.TEXTURE_2D, surface.texture)
        if (w !== op.w) gl.pixelStorei(gl.UNPACK_ROW_LENGTH, op.w)
        gl.texSubImage2D(gl.TEXTURE_2D, 0, op.x, op.y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, op.rgba)
        if (w !== op.w) gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0)
        return true
      }
      case 'solidFill': {
        const surface = surfaces.get(op.surfaceId)
        if (!surface) return false
        gl.bindFramebuffer(gl.FRAMEBUFFER, surface.fbo)
        gl.enable(gl.SCISSOR_TEST)
        gl.clearColor(op.rgba[0] / 255, op.rgba[1] / 255, op.rgba[2] / 255, 1)
        for (const r of op.rects) {
          const w = Math.min(surface.width, r.right) - r.left
          const h = Math.min(surface.height, r.bottom) - r.top
          if (w > 0 && h > 0) {
            gl.scissor(r.left, r.top, w, h)
            gl.clear(gl.COLOR_BUFFER_BIT)
          }
        }
        gl.disable(gl.SCISSOR_TEST)
        return true
      }
      case 'surfaceToSurface': {
        const src = surfaces.get(op.srcSurfaceId)
        const dst = surfaces.get(op.dstSurfaceId)
        if (!src || !dst || op.w <= 0 || op.h <= 0 || !op.dstPoints.length) return false
        if (src === dst) {
          const tmp = ensureScratch(op.w, op.h)
          if (!tmp) return false
          blitRect(
            tmp.fbo,
            tmp.width,
            tmp.height,
            src.texture,
            src.width,
            src.height,
            op.srcX,
            op.srcY,
            0,
            0,
            op.w,
            op.h,
            op.w,
            op.h,
            gl.NEAREST,
            false
          )
          for (const pt of op.dstPoints) {
            blitRect(
              dst.fbo,
              dst.width,
              dst.height,
              tmp.texture,
              tmp.width,
              tmp.height,
              0,
              0,
              pt.x,
              pt.y,
              op.w,
              op.h,
              op.w,
              op.h,
              gl.NEAREST,
              false
            )
          }
        } else {
          for (const pt of op.dstPoints) {
            blitRect(
              dst.fbo,
              dst.width,
              dst.height,
              src.texture,
              src.width,
              src.height,
              op.srcX,
              op.srcY,
              pt.x,
              pt.y,
              op.w,
              op.h,
              op.w,
              op.h,
              gl.NEAREST,
              false
            )
          }
        }
        return true
      }
      case 'surfaceToCache': {
        const src = surfaces.get(op.surfaceId)
        if (!src || op.w <= 0 || op.h <= 0) return false
        const prev = cacheSlots.get(op.cacheSlot)
        if (prev) deleteSurfaceTarget(gl, prev)
        const tile = createSurfaceTarget(gl, op.cacheSlot, op.w, op.h)
        if (!tile) return false
        blitRect(
          tile.fbo,
          tile.width,
          tile.height,
          src.texture,
          src.width,
          src.height,
          op.x,
          op.y,
          0,
          0,
          op.w,
          op.h,
          op.w,
          op.h,
          gl.NEAREST,
          false
        )
        cacheSlots.set(op.cacheSlot, tile)
        return false
      }
      case 'cacheToSurface': {
        const tile = cacheSlots.get(op.cacheSlot)
        const dst = surfaces.get(op.surfaceId)
        if (!tile || !dst || !op.dstPoints.length) return false
        for (const pt of op.dstPoints) {
          blitRect(
            dst.fbo,
            dst.width,
            dst.height,
            tile.texture,
            tile.width,
            tile.height,
            0,
            0,
            pt.x,
            pt.y,
            tile.width,
            tile.height,
            tile.width,
            tile.height,
            gl.NEAREST,
            false
          )
        }
        return true
      }
      case 'evictCache': {
        const prev = cacheSlots.get(op.cacheSlot)
        if (prev) {
          deleteSurfaceTarget(gl, prev)
          cacheSlots.delete(op.cacheSlot)
        }
        return false
      }
      case 'endFrame':
        return false
    }
  }

  const present = (canvas: HTMLCanvasElement, nearest: boolean) => {
    if (!blitProg || !outputWidth || !outputHeight) return
    if (canvas.width !== outputWidth || canvas.height !== outputHeight) {
      canvas.width = outputWidth
      canvas.height = outputHeight
    }
    let hasMapped = false
    for (const surface of surfaces.values()) {
      if (surface.mapped) {
        hasMapped = true
        break
      }
    }
    if (!hasMapped) {
      if (surfaces.size === 0) {
        gl.bindFramebuffer(gl.FRAMEBUFFER, null)
        gl.viewport(0, 0, outputWidth, outputHeight)
        gl.clearColor(0, 0, 0, 1)
        gl.clear(gl.COLOR_BUFFER_BIT)
      }
      return
    }

    let coversAll = false
    for (const surface of surfaces.values()) {
      if (!surface.mapped) continue
      const dstW = surface.targetW > 0 ? surface.targetW : surface.width
      const dstH = surface.targetH > 0 ? surface.targetH : surface.height
      if (surface.originX === 0 && surface.originY === 0 && dstW >= outputWidth && dstH >= outputHeight) {
        coversAll = true
        break
      }
    }

    gl.bindFramebuffer(gl.FRAMEBUFFER, null)
    gl.viewport(0, 0, outputWidth, outputHeight)
    if (!coversAll) {
      gl.clearColor(0, 0, 0, 1)
      gl.clear(gl.COLOR_BUFFER_BIT)
    }
    const filter = nearest ? gl.NEAREST : gl.LINEAR
    for (const surface of surfaces.values()) {
      if (!surface.mapped) continue
      const dstW = surface.targetW > 0 ? surface.targetW : surface.width
      const dstH = surface.targetH > 0 ? surface.targetH : surface.height
      blitRect(
        null,
        outputWidth,
        outputHeight,
        surface.texture,
        surface.width,
        surface.height,
        0,
        0,
        surface.originX,
        surface.originY,
        surface.width,
        surface.height,
        dstW,
        dstH,
        filter,
        true
      )
    }
  }

  return {
    async execute(packet, canvas, nearest) {
      if (!blitProg || !videoTex) return
      gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
      gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0)
      gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0)
      gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0)
      outputWidth = packet.width
      outputHeight = packet.height
      if (canvas.width !== outputWidth || canvas.height !== outputHeight) {
        canvas.width = outputWidth
        canvas.height = outputHeight
      }
      let needsPresent = false
      let segmentStart = 0
      while (segmentStart < packet.ops.length) {
        let segmentEnd = segmentStart
        while (segmentEnd < packet.ops.length) {
          const kind = packet.ops[segmentEnd].kind
          if (segmentEnd > segmentStart && (kind === 'resetGraphics' || kind === 'deleteSurface')) {
            break
          }
          segmentEnd += 1
        }
        const prefetched = new Map<number, Promise<VideoFrame | null> | null>()
        for (let i = segmentStart; i < segmentEnd; i++) {
          const op = packet.ops[i]
          if (op.kind === 'avc420Frame') {
            prefetched.set(i, getDecoder(op.surfaceId).submit(op.h264, op.blits.length > 0))
          }
        }
        for (let i = segmentStart; i < segmentEnd; i++) {
          const op = packet.ops[i]
          let deferComposite = false
          if (
            op.kind === 'avc420Frame' &&
            (op.avcMode === EGFX_AVC_MODE_444_V1_MAIN || op.avcMode === EGFX_AVC_MODE_444_V2_MAIN)
          ) {
            for (let j = i + 1; j < segmentEnd; j++) {
              const nextOp = packet.ops[j]
              if (nextOp.kind === 'avc420Frame' && nextOp.surfaceId === op.surfaceId) {
                if (nextOp.avcMode === EGFX_AVC_MODE_444_V1_AUX || nextOp.avcMode === EGFX_AVC_MODE_444_V2_AUX) {
                  deferComposite = true
                }
                break
              }
              if (
                (nextOp.kind === 'bitmapRgba' ||
                  nextOp.kind === 'solidFill' ||
                  nextOp.kind === 'surfaceToCache' ||
                  nextOp.kind === 'cacheToSurface') &&
                nextOp.surfaceId === op.surfaceId
              ) {
                break
              }
              if (
                nextOp.kind === 'surfaceToSurface' &&
                (nextOp.srcSurfaceId === op.surfaceId || nextOp.dstSurfaceId === op.surfaceId)
              ) {
                break
              }
            }
          }
          if (await applyOp(op, prefetched.get(i), deferComposite)) needsPresent = true
        }
        for (const [surfaceId, leftoverBlits] of deferredAvcBlits) {
          const surface = surfaces.get(surfaceId)
          if (surface && leftoverBlits.length) {
            avc444.compositeRects(surfaceId, surface.width, surface.height, surface.fbo, leftoverBlits)
            needsPresent = true
          }
        }
        deferredAvcBlits.clear()
        segmentStart = segmentEnd
      }
      let hasMappedSurface = false
      for (const surface of surfaces.values()) {
        if (surface.mapped) {
          hasMappedSurface = true
          break
        }
      }
      if (outputWidth > 0 && outputHeight > 0 && (needsPresent || hasMappedSurface)) {
        present(canvas, nearest)
      }
    },
    present,
    handleContextLost() {
      lostSurfaceSpecs = [...surfaces.values()].map(
        ({ id, width, height, mapped, originX, originY, targetW, targetH }) => ({
          id,
          width,
          height,
          mapped,
          originX,
          originY,
          targetW,
          targetH
        })
      )
      surfaces.clear()
      cacheSlots.clear()
      deferredAvcBlits.clear()
      avc444.handleContextLost()
      scratch = null
      blitProg = null
      videoTex = null
      vao = null
      videoTexW = 0
      videoTexH = 0
      disposeDecoders()
    },
    handleContextRestored(restoredGl) {
      gl = restoredGl
      blitProg = createBlitProgram(gl)
      avc444.handleContextRestored(gl)
      videoTex = gl.createTexture()
      vao = gl.createVertexArray?.() ?? null
      videoTexW = 0
      videoTexH = 0
      initStaticTextures()
      for (const spec of lostSurfaceSpecs) {
        const recreated = createSurfaceTarget(gl, spec.id, spec.width, spec.height)
        if (recreated) {
          recreated.mapped = spec.mapped
          recreated.originX = spec.originX
          recreated.originY = spec.originY
          recreated.targetW = spec.targetW
          recreated.targetH = spec.targetH
          surfaces.set(spec.id, recreated)
        }
      }
      lostSurfaceSpecs = []
      disposeDecoders()
    },
    dispose() {
      lostSurfaceSpecs = []
      videoTexW = 0
      videoTexH = 0
      clearAllGpuTargets()
      avc444.dispose()
      if (videoTex) gl.deleteTexture(videoTex)
      if (blitProg) gl.deleteProgram(blitProg.program)
      if (vao) gl.deleteVertexArray?.(vao)
      videoTex = null
      blitProg = null
      vao = null
    }
  }
}
