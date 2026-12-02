import {
  EGFX_AVC_MODE_444_V1_AUX,
  EGFX_AVC_MODE_444_V1_MAIN,
  EGFX_AVC_MODE_444_V2_AUX,
  EGFX_AVC_MODE_444_V2_MAIN,
  type AvcBlitRect,
  type AvcFrameMode
} from './desktop-egfx-protocol'

const FULLSCREEN_VERTEX_SHADER = `#version 300 es
void main() {
  vec2 pos = vec2(gl_VertexID == 1 ? 3.0 : -1.0, gl_VertexID == 2 ? 3.0 : -1.0);
  gl_Position = vec4(pos, 0.0, 1.0);
}
`

const MAIN_VIEW_FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D uYTex;
uniform sampler2D uUTex;
uniform sampler2D uVTex;
uniform int uIsNv12;
uniform ivec2 uOffset;
uniform ivec2 uYSize;
uniform ivec2 uUVSize;
out vec4 outColor;
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy) + uOffset;
  ivec2 yp = clamp(p, ivec2(0), uYSize - 1);
  ivec2 uvp = clamp(p >> 1, ivec2(0), uUVSize - 1);
  float y = texelFetch(uYTex, yp, 0).r;
  float u = texelFetch(uUTex, uvp, 0).r;
  float v = uIsNv12 != 0 ? texelFetch(uUTex, uvp, 0).g : texelFetch(uVTex, uvp, 0).r;
  outColor = vec4(y, u, v, 1.0);
}
`

const AUX_VIEW_FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D uYTex;
uniform sampler2D uUTex;
uniform sampler2D uVTex;
uniform int uIsNv12;
uniform int uIsV2;
uniform int uMacroWidth;
uniform ivec2 uOffset;
uniform ivec2 uYSize;
uniform ivec2 uUVSize;
out vec4 outColor;
float fetchU(ivec2 pos) {
  return texelFetch(uUTex, clamp(pos, ivec2(0), uUVSize - 1), 0).r;
}
float fetchV(ivec2 pos) {
  ivec2 cp = clamp(pos, ivec2(0), uUVSize - 1);
  return uIsNv12 != 0 ? texelFetch(uUTex, cp, 0).g : texelFetch(uVTex, cp, 0).r;
}
float fetchY(ivec2 pos) {
  return texelFetch(uYTex, clamp(pos, ivec2(0), uYSize - 1), 0).r;
}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy) + uOffset;
  if ((p.x & 1) == 0 && (p.y & 1) == 0) {
    discard;
  }
  float u = 0.5;
  float v = 0.5;
  if (uIsV2 == 0) {
    if ((p.y & 1) == 1) {
      int mb = p.y - (p.y & 15);
      int uRow = mb + ((p.y & 15) >> 1);
      u = fetchY(ivec2(p.x, uRow));
      v = fetchY(ivec2(p.x, uRow + 8));
    } else {
      u = fetchU(p >> 1);
      v = fetchV(p >> 1);
    }
  } else {
    int halfW = uMacroWidth >> 1;
    int quarterW = halfW >> 1;
    if ((p.x & 1) == 1) {
      u = fetchY(ivec2(p.x >> 1, p.y));
      v = fetchY(ivec2(halfW + (p.x >> 1), p.y));
    } else if ((p.x & 3) == 0) {
      int row = p.y >> 1;
      int col = p.x >> 2;
      u = fetchU(ivec2(col, row));
      v = fetchU(ivec2(quarterW + col, row));
    } else {
      int row = p.y >> 1;
      int col = p.x >> 2;
      u = fetchV(ivec2(col, row));
      v = fetchV(ivec2(quarterW + col, row));
    }
  }
  outColor = vec4(0.0, u, v, 1.0);
}
`

const YUV444_TO_RGBA_FRAGMENT = `#version 300 es
precision highp float;
uniform sampler2D uYuv444;
uniform ivec2 uMaxCoord;
out vec4 outColor;
float reverseFilter(float avg, float rightVal, float belowVal, float diagVal) {
  float reversed = clamp(4.0 * avg - rightVal - belowVal - diagVal, 0.0, 255.0);
  return abs(reversed - avg) < 30.0 ? avg : reversed;
}
void main() {
  ivec2 p = ivec2(gl_FragCoord.xy);
  vec3 center = texelFetch(uYuv444, p, 0).rgb * 255.0;
  float y = center.r;
  float u = center.g;
  float v = center.b;
  if ((p.x & 1) == 0 && (p.y & 1) == 0 && p.x < uMaxCoord.x && p.y < uMaxCoord.y) {
    vec2 rightUv = texelFetch(uYuv444, p + ivec2(1, 0), 0).gb * 255.0;
    vec2 belowUv = texelFetch(uYuv444, p + ivec2(0, 1), 0).gb * 255.0;
    vec2 diagUv = texelFetch(uYuv444, p + ivec2(1, 1), 0).gb * 255.0;
    u = reverseFilter(u, rightUv.x, belowUv.x, diagUv.x);
    v = reverseFilter(v, rightUv.y, belowUv.y, diagUv.y);
  }
  float luma = 256.0 * y;
  float du = u - 128.0;
  float dv = v - 128.0;
  float r = clamp(floor((luma + 403.0 * dv) / 256.0), 0.0, 255.0) / 255.0;
  float g = clamp(floor((luma - 48.0 * du - 120.0 * dv) / 256.0), 0.0, 255.0) / 255.0;
  float b = clamp(floor((luma + 475.0 * du) / 256.0), 0.0, 255.0) / 255.0;
  outColor = vec4(r, g, b, 1.0);
}
`

type ShaderProgram = {
  program: WebGLProgram
  uniforms: Record<string, WebGLUniformLocation | null>
}

type Yuv444Target = {
  paddedW: number
  paddedH: number
  texture: WebGLTexture
  fbo: WebGLFramebuffer
}

type PlaneTex = {
  texture: WebGLTexture
  width: number
  height: number
  internalFormat: number
}

function ceil16(value: number) {
  return ((value + 15) >> 4) << 4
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

function linkProgram(gl: WebGL2RenderingContext, fsSource: string, uniformNames: string[]): ShaderProgram | null {
  const vs = compileShader(gl, gl.VERTEX_SHADER, FULLSCREEN_VERTEX_SHADER)
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, fsSource)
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
  const uniforms: Record<string, WebGLUniformLocation | null> = {}
  for (const name of uniformNames) uniforms[name] = gl.getUniformLocation(program, name)
  return { program, uniforms }
}

function createNearestTex(gl: WebGL2RenderingContext): WebGLTexture | null {
  const texture = gl.createTexture()
  if (!texture) return null
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, gl.NEAREST)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, gl.NEAREST)
  return texture
}

function createYuv444Target(gl: WebGL2RenderingContext, surfaceW: number, surfaceH: number): Yuv444Target | null {
  const paddedW = Math.max(16, ceil16(surfaceW))
  const paddedH = Math.max(16, ceil16(surfaceH))
  const texture = createNearestTex(gl)
  const fbo = gl.createFramebuffer()
  if (!texture || !fbo) {
    if (texture) gl.deleteTexture(texture)
    if (fbo) gl.deleteFramebuffer(fbo)
    return null
  }
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, paddedW, paddedH, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
  gl.bindFramebuffer(gl.FRAMEBUFFER, fbo)
  gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, texture, 0)
  gl.clearColor(0, 128 / 255, 128 / 255, 1)
  gl.clear(gl.COLOR_BUFFER_BIT)
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  return { paddedW, paddedH, texture, fbo }
}

export type Avc444GpuCombiner = {
  applyFrame(
    surfaceId: number,
    surfaceW: number,
    surfaceH: number,
    surfaceFbo: WebGLFramebuffer,
    avcMode: AvcFrameMode,
    blits: AvcBlitRect[],
    frame: VideoFrame,
    deferComposite: boolean
  ): Promise<'applied' | 'deferred' | 'unsupported'>
  compositeRects(
    surfaceId: number,
    surfaceW: number,
    surfaceH: number,
    surfaceFbo: WebGLFramebuffer,
    blits: AvcBlitRect[]
  ): void
  deleteSurface(surfaceId: number): void
  clearSurfaces(): void
  handleContextLost(): void
  handleContextRestored(gl: WebGL2RenderingContext): void
  dispose(): void
}

/**
 * Reconstructs lossless-chroma AVC444 / AVC444v2 frames entirely on the GPU via WebGL2 shaders,
 * matching MS-RDPEGFX 3.3.8.3.1–3.3.8.3.3.
 */
export function createAvc444GpuCombiner(initialGl: WebGL2RenderingContext): Avc444GpuCombiner {
  let gl = initialGl
  let mainProg: ShaderProgram | null = null
  let auxProg: ShaderProgram | null = null
  let convertProg: ShaderProgram | null = null
  let vao: WebGLVertexArrayObject | null = null
  let yPlane: PlaneTex | null = null
  let uPlane: PlaneTex | null = null
  let vPlane: PlaneTex | null = null
  let copyBuffer = new Uint8Array(0)
  const yuvTargets = new Map<number, Yuv444Target>()

  const initResources = () => {
    mainProg = linkProgram(gl, MAIN_VIEW_FRAGMENT, [
      'uYTex',
      'uUTex',
      'uVTex',
      'uIsNv12',
      'uOffset',
      'uYSize',
      'uUVSize'
    ])
    auxProg = linkProgram(gl, AUX_VIEW_FRAGMENT, [
      'uYTex',
      'uUTex',
      'uVTex',
      'uIsNv12',
      'uIsV2',
      'uMacroWidth',
      'uOffset',
      'uYSize',
      'uUVSize'
    ])
    convertProg = linkProgram(gl, YUV444_TO_RGBA_FRAGMENT, ['uYuv444', 'uMaxCoord'])
    vao = gl.createVertexArray?.() ?? null
    const ty = createNearestTex(gl)
    const tu = createNearestTex(gl)
    const tv = createNearestTex(gl)
    yPlane = ty ? { texture: ty, width: 0, height: 0, internalFormat: gl.R8 } : null
    uPlane = tu ? { texture: tu, width: 0, height: 0, internalFormat: gl.R8 } : null
    vPlane = tv ? { texture: tv, width: 0, height: 0, internalFormat: gl.R8 } : null
  }
  initResources()

  const ensureYuvTarget = (surfaceId: number, surfaceW: number, surfaceH: number): Yuv444Target | null => {
    const neededW = Math.max(16, ceil16(surfaceW))
    const neededH = Math.max(16, ceil16(surfaceH))
    const existing = yuvTargets.get(surfaceId)
    if (existing && existing.paddedW === neededW && existing.paddedH === neededH) return existing
    if (existing) {
      gl.deleteFramebuffer(existing.fbo)
      gl.deleteTexture(existing.texture)
    }
    const created = createYuv444Target(gl, surfaceW, surfaceH)
    if (created) yuvTargets.set(surfaceId, created)
    return created
  }

  const uploadPlane = (
    unit: number,
    slot: PlaneTex,
    data: Uint8Array,
    width: number,
    height: number,
    strideBytes: number,
    isRg8: boolean
  ) => {
    const internalFormat = isRg8 ? gl.RG8 : gl.R8
    const format = isRg8 ? gl.RG : gl.RED
    const rowPixels = isRg8 ? strideBytes >> 1 : strideBytes
    gl.activeTexture(gl.TEXTURE0 + unit)
    gl.bindTexture(gl.TEXTURE_2D, slot.texture)
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
    gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0)
    gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0)
    gl.pixelStorei(gl.UNPACK_ROW_LENGTH, rowPixels !== width ? rowPixels : 0)
    if (slot.width !== width || slot.height !== height || slot.internalFormat !== internalFormat) {
      gl.texImage2D(gl.TEXTURE_2D, 0, internalFormat, width, height, 0, format, gl.UNSIGNED_BYTE, data)
      slot.width = width
      slot.height = height
      slot.internalFormat = internalFormat
    } else {
      gl.texSubImage2D(gl.TEXTURE_2D, 0, 0, 0, width, height, format, gl.UNSIGNED_BYTE, data)
    }
    gl.pixelStorei(gl.UNPACK_ROW_LENGTH, 0)
  }

  const drawScissored = (x: number, y: number, w: number, h: number) => {
    if (w <= 0 || h <= 0) return
    gl.scissor(x, y, w, h)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }

  const compositeRects = (
    surfaceId: number,
    surfaceW: number,
    surfaceH: number,
    surfaceFbo: WebGLFramebuffer,
    blits: AvcBlitRect[]
  ) => {
    const target = yuvTargets.get(surfaceId)
    if (!target || !convertProg || !blits.length) return
    if (vao) gl.bindVertexArray(vao)
    gl.useProgram(convertProg.program)
    gl.bindFramebuffer(gl.FRAMEBUFFER, surfaceFbo)
    gl.viewport(0, 0, surfaceW, surfaceH)
    gl.colorMask(true, true, true, true)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, target.texture)
    gl.uniform1i(convertProg.uniforms.uYuv444, 0)
    gl.uniform2i(convertProg.uniforms.uMaxCoord, target.paddedW - 1, target.paddedH - 1)
    gl.enable(gl.SCISSOR_TEST)
    for (const blit of blits) {
      const w = Math.min(blit.w, surfaceW - blit.dstX)
      const h = Math.min(blit.h, surfaceH - blit.dstY)
      drawScissored(blit.dstX, blit.dstY, w, h)
    }
    gl.disable(gl.SCISSOR_TEST)
  }

  const copyFramePlanes = async (frame: VideoFrame) => {
    const visW = frame.visibleRect?.width ?? (frame.displayWidth || frame.codedWidth)
    const visH = frame.visibleRect?.height ?? (frame.displayHeight || frame.codedHeight)
    const fullRect =
      frame.codedWidth > visW || frame.codedHeight > visH
        ? { x: 0, y: 0, width: frame.codedWidth, height: frame.codedHeight }
        : undefined
    let layouts: PlaneLayout[]
    let copyW = visW
    let copyH = visH
    try {
      const size = fullRect ? frame.allocationSize({ rect: fullRect }) : frame.allocationSize()
      if (copyBuffer.byteLength < size) copyBuffer = new Uint8Array(size)
      const view = copyBuffer.subarray(0, size)
      layouts = fullRect ? await frame.copyTo(view, { rect: fullRect }) : await frame.copyTo(view)
      if (fullRect) {
        copyW = frame.codedWidth
        copyH = frame.codedHeight
      }
    } catch {
      const size = frame.allocationSize()
      if (copyBuffer.byteLength < size) copyBuffer = new Uint8Array(size)
      const view = copyBuffer.subarray(0, size)
      layouts = await frame.copyTo(view)
      copyW = visW
      copyH = visH
    }
    return { layouts, copyW, copyH }
  }

  return {
    async applyFrame(surfaceId, surfaceW, surfaceH, surfaceFbo, avcMode, blits, frame, deferComposite) {
      const fmt = frame.format
      if (
        (fmt !== 'NV12' && fmt !== 'I420' && fmt !== 'I420A') ||
        !mainProg ||
        !auxProg ||
        !yPlane ||
        !uPlane ||
        !vPlane
      ) {
        return 'unsupported'
      }
      if (!blits.length) return 'applied'
      const target = ensureYuvTarget(surfaceId, surfaceW, surfaceH)
      if (!target) return 'unsupported'

      let copied: { layouts: PlaneLayout[]; copyW: number; copyH: number }
      try {
        copied = await copyFramePlanes(frame)
      } catch {
        return 'unsupported'
      }
      const { layouts, copyW, copyH } = copied
      const isNv12 = fmt === 'NV12'
      const uvW = (copyW + 1) >> 1
      const uvH = (copyH + 1) >> 1
      if (layouts.length < (isNv12 ? 2 : 3)) return 'unsupported'

      const yBytes = copyBuffer.subarray(layouts[0].offset, layouts[0].offset + layouts[0].stride * copyH)
      uploadPlane(0, yPlane, yBytes, copyW, copyH, layouts[0].stride, false)
      const uvBytes = copyBuffer.subarray(layouts[1].offset, layouts[1].offset + layouts[1].stride * uvH)
      uploadPlane(1, uPlane, uvBytes, uvW, uvH, layouts[1].stride, isNv12)
      if (!isNv12) {
        const vBytes = copyBuffer.subarray(layouts[2].offset, layouts[2].offset + layouts[2].stride * uvH)
        uploadPlane(2, vPlane, vBytes, uvW, uvH, layouts[2].stride, false)
      } else {
        gl.activeTexture(gl.TEXTURE2)
        gl.bindTexture(gl.TEXTURE_2D, vPlane.texture)
      }

      if (vao) gl.bindVertexArray(vao)
      gl.bindFramebuffer(gl.FRAMEBUFFER, target.fbo)
      gl.viewport(0, 0, target.paddedW, target.paddedH)
      gl.enable(gl.SCISSOR_TEST)

      const isMain = avcMode === EGFX_AVC_MODE_444_V1_MAIN || avcMode === EGFX_AVC_MODE_444_V2_MAIN
      const isV2 = avcMode === EGFX_AVC_MODE_444_V2_MAIN || avcMode === EGFX_AVC_MODE_444_V2_AUX

      if (isMain) {
        gl.useProgram(mainProg.program)
        gl.uniform1i(mainProg.uniforms.uYTex, 0)
        gl.uniform1i(mainProg.uniforms.uUTex, 1)
        gl.uniform1i(mainProg.uniforms.uVTex, 2)
        gl.uniform1i(mainProg.uniforms.uIsNv12, isNv12 ? 1 : 0)
        gl.uniform2i(mainProg.uniforms.uYSize, copyW, copyH)
        gl.uniform2i(mainProg.uniforms.uUVSize, uvW, uvH)
        gl.colorMask(true, false, false, false)
        for (const blit of blits) {
          gl.uniform2i(mainProg.uniforms.uOffset, blit.srcX - blit.dstX, blit.srcY - blit.dstY)
          drawScissored(
            blit.dstX,
            blit.dstY,
            Math.min(blit.w, target.paddedW - blit.dstX),
            Math.min(blit.h, target.paddedH - blit.dstY)
          )
        }
        gl.colorMask(false, true, true, false)
        for (const blit of blits) {
          gl.uniform2i(mainProg.uniforms.uOffset, blit.srcX - blit.dstX, blit.srcY - blit.dstY)
          const left = blit.dstX & ~1
          const top = blit.dstY & ~1
          const right = Math.min(target.paddedW, ((blit.dstX + blit.w + 1) >> 1) << 1)
          const bottom = Math.min(target.paddedH, ((blit.dstY + blit.h + 1) >> 1) << 1)
          drawScissored(left, top, right - left, bottom - top)
        }
      } else if (avcMode === EGFX_AVC_MODE_444_V1_AUX || avcMode === EGFX_AVC_MODE_444_V2_AUX) {
        gl.useProgram(auxProg.program)
        gl.uniform1i(auxProg.uniforms.uYTex, 0)
        gl.uniform1i(auxProg.uniforms.uUTex, 1)
        gl.uniform1i(auxProg.uniforms.uVTex, 2)
        gl.uniform1i(auxProg.uniforms.uIsNv12, isNv12 ? 1 : 0)
        gl.uniform1i(auxProg.uniforms.uIsV2, isV2 ? 1 : 0)
        gl.uniform1i(auxProg.uniforms.uMacroWidth, ceil16(copyW))
        gl.uniform2i(auxProg.uniforms.uYSize, copyW, copyH)
        gl.uniform2i(auxProg.uniforms.uUVSize, uvW, uvH)
        gl.colorMask(false, true, true, false)
        for (const blit of blits) {
          gl.uniform2i(auxProg.uniforms.uOffset, blit.srcX - blit.dstX, blit.srcY - blit.dstY)
          const left = blit.dstX & ~1
          const top = blit.dstY & ~1
          const right = Math.min(target.paddedW, ((blit.dstX + blit.w + 1) >> 1) << 1)
          const bottom = Math.min(target.paddedH, ((blit.dstY + blit.h + 1) >> 1) << 1)
          drawScissored(left, top, right - left, bottom - top)
        }
      }
      gl.colorMask(true, true, true, true)
      gl.disable(gl.SCISSOR_TEST)

      if (deferComposite) return 'deferred'
      compositeRects(surfaceId, surfaceW, surfaceH, surfaceFbo, blits)
      return 'applied'
    },
    compositeRects,
    deleteSurface(surfaceId) {
      const existing = yuvTargets.get(surfaceId)
      if (existing) {
        gl.deleteFramebuffer(existing.fbo)
        gl.deleteTexture(existing.texture)
        yuvTargets.delete(surfaceId)
      }
    },
    clearSurfaces() {
      for (const target of yuvTargets.values()) {
        gl.deleteFramebuffer(target.fbo)
        gl.deleteTexture(target.texture)
      }
      yuvTargets.clear()
    },
    handleContextLost() {
      yuvTargets.clear()
      mainProg = null
      auxProg = null
      convertProg = null
      vao = null
      yPlane = null
      uPlane = null
      vPlane = null
    },
    handleContextRestored(restoredGl) {
      gl = restoredGl
      initResources()
    },
    dispose() {
      for (const target of yuvTargets.values()) {
        gl.deleteFramebuffer(target.fbo)
        gl.deleteTexture(target.texture)
      }
      yuvTargets.clear()
      for (const slot of [yPlane, uPlane, vPlane]) {
        if (slot) gl.deleteTexture(slot.texture)
      }
      for (const prog of [mainProg, auxProg, convertProg]) {
        if (prog) gl.deleteProgram(prog.program)
      }
      if (vao) gl.deleteVertexArray?.(vao)
      yPlane = null
      uPlane = null
      vPlane = null
      mainProg = null
      auxProg = null
      convertProg = null
      vao = null
      copyBuffer = new Uint8Array(0)
    }
  }
}
