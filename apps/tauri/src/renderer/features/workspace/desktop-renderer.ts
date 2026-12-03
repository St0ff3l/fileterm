import { isGpuCommandPacket, parseGpuCommandPacketAsync } from './desktop-egfx-protocol'
import type { ParsedGpuCommandPacket } from './desktop-egfx-protocol'
import { createDesktopEgfxRenderer, type DesktopEgfxRenderer } from './desktop-egfx-renderer'
import { drawDesktopFrame, parseDesktopFrame } from './desktop-input'

const VERTEX_SHADER_SOURCE = `#version 300 es
out vec2 vUv;
void main() {
  vec2 pos = vec2(
    gl_VertexID == 1 ? 3.0 : -1.0,
    gl_VertexID == 2 ? 3.0 : -1.0
  );
  vUv = vec2((pos.x + 1.0) * 0.5, 1.0 - (pos.y + 1.0) * 0.5);
  gl_Position = vec4(pos, 0.0, 1.0);
}
`

// Force opaque alpha in GPU fragment output so JS never iterates over pixel bytes.
const FRAGMENT_SHADER_SOURCE = `#version 300 es
precision mediump float;
uniform sampler2D uFrame;
in vec2 vUv;
out vec4 outColor;
void main() {
  outColor = vec4(texture(uFrame, vUv).rgb, 1.0);
}
`

export type DesktopDrawResult = {
  generation: number
  width: number
  height: number
  hasMore?: boolean
}

export type DesktopFrameCapture = {
  width: number
  height: number
  rgba: Uint8Array
  png: Uint8Array
}

export type DesktopCanvasRenderer = {
  mode: 'webgl2' | '2d'
  draw(bytes: ArrayBuffer, parsedGpuPacket?: ParsedGpuCommandPacket): Promise<DesktopDrawResult>
  present(): void
  captureFrame(): Promise<DesktopFrameCapture | null>
  setActualSize(actual: boolean): void
  dispose(): void
}

async function captureCanvasElement(canvas: HTMLCanvasElement): Promise<DesktopFrameCapture | null> {
  const { width, height } = canvas
  if (!width || !height) return null
  const offscreen = document.createElement('canvas')
  offscreen.width = width
  offscreen.height = height
  const ctx = offscreen.getContext('2d', { willReadFrequently: true })
  if (!ctx) return null
  ctx.drawImage(canvas, 0, 0)
  const imageData = ctx.getImageData(0, 0, width, height)
  const blob = await new Promise<Blob | null>((resolve) => offscreen.toBlob(resolve, 'image/png'))
  if (!blob) return null
  const png = new Uint8Array(await blob.arrayBuffer())
  return {
    width,
    height,
    rgba: new Uint8Array(imageData.data.buffer),
    png
  }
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

function createProgram(gl: WebGL2RenderingContext): WebGLProgram | null {
  const vs = compileShader(gl, gl.VERTEX_SHADER, VERTEX_SHADER_SOURCE)
  const fs = compileShader(gl, gl.FRAGMENT_SHADER, FRAGMENT_SHADER_SOURCE)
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
  return program
}

type GlResources = {
  program: WebGLProgram
  texture: WebGLTexture
  vao: WebGLVertexArrayObject | null
}

function initGlResources(gl: WebGL2RenderingContext, nearest: boolean): GlResources | null {
  const program = createProgram(gl)
  const texture = gl.createTexture()
  if (!program || !texture) {
    if (program) gl.deleteProgram(program)
    if (texture) gl.deleteTexture(texture)
    return null
  }
  const vao = gl.createVertexArray?.() ?? null
  if (vao) gl.bindVertexArray(vao)
  gl.useProgram(program)
  gl.activeTexture(gl.TEXTURE0)
  gl.bindTexture(gl.TEXTURE_2D, texture)
  gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1)
  gl.pixelStorei(gl.UNPACK_PREMULTIPLY_ALPHA_WEBGL, 0)
  gl.pixelStorei(gl.UNPACK_FLIP_Y_WEBGL, 0)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE)
  const filter = nearest ? gl.NEAREST : gl.LINEAR
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter)
  gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter)
  const uniform = gl.getUniformLocation(program, 'uFrame')
  if (uniform !== null) gl.uniform1i(uniform, 0)
  return { program, texture, vao }
}

/**
 * Creates a WebGL2 GPU texture renderer supporting both RGBA dirty patches and
 * zero-copy EGFX H.264/WebCodecs GPU command streams, with 2D Canvas fallback.
 */
export function createDesktopCanvasRenderer(
  canvas: HTMLCanvasElement,
  onContextRestored?: () => void,
  onDecoderError?: () => void
): DesktopCanvasRenderer {
  const gl = canvas.getContext('webgl2', {
    alpha: false,
    antialias: false,
    depth: false,
    stencil: false,
    preserveDrawingBuffer: false,
    powerPreference: 'high-performance'
  })

  let nearest = false
  let resources = gl ? initGlResources(gl, nearest) : null

  if (!gl || !resources) {
    return {
      mode: '2d',
      async draw(bytes: ArrayBuffer) {
        const generation = drawDesktopFrame(canvas, bytes)
        return { generation, width: canvas.width, height: canvas.height }
      },
      present() {},
      captureFrame() {
        return captureCanvasElement(canvas)
      },
      setActualSize(actual: boolean) {
        nearest = actual
      },
      dispose() {}
    }
  }

  let texWidth = 0
  let texHeight = 0
  let contextLost = false
  let egfxRenderer: DesktopEgfxRenderer | null = null

  const handleContextLost = (event: Event) => {
    event.preventDefault()
    contextLost = true
    egfxRenderer?.handleContextLost()
  }
  const handleContextRestored = () => {
    contextLost = false
    texWidth = 0
    texHeight = 0
    resources = initGlResources(gl, nearest)
    egfxRenderer?.handleContextRestored(gl)
    onContextRestored?.()
  }
  canvas.addEventListener?.('webglcontextlost', handleContextLost)
  canvas.addEventListener?.('webglcontextrestored', handleContextRestored)

  const applyFiltering = () => {
    if (!resources || contextLost) return
    gl.bindTexture(gl.TEXTURE_2D, resources.texture)
    const filter = nearest ? gl.NEAREST : gl.LINEAR
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MIN_FILTER, filter)
    gl.texParameteri(gl.TEXTURE_2D, gl.TEXTURE_MAG_FILTER, filter)
  }

  const present = () => {
    if (contextLost || !resources) return
    if (egfxRenderer) {
      egfxRenderer.present(canvas, nearest)
      return
    }
    if (!texWidth || !texHeight) return
    if (resources.vao) gl.bindVertexArray?.(resources.vao)
    gl.useProgram(resources.program)
    gl.bindFramebuffer?.(gl.FRAMEBUFFER, null)
    gl.viewport(0, 0, texWidth, texHeight)
    gl.activeTexture(gl.TEXTURE0)
    gl.bindTexture(gl.TEXTURE_2D, resources.texture)
    gl.drawArrays(gl.TRIANGLES, 0, 3)
  }

  return {
    mode: 'webgl2',
    async draw(bytes: ArrayBuffer, parsedGpuPacket?: ParsedGpuCommandPacket) {
      if (parsedGpuPacket || isGpuCommandPacket(bytes)) {
        const packet = parsedGpuPacket ?? (await parseGpuCommandPacketAsync(bytes))
        if (contextLost || !resources) {
          return { generation: packet.generation, width: packet.width, height: packet.height }
        }
        egfxRenderer ??= createDesktopEgfxRenderer(gl, onDecoderError)
        await egfxRenderer.execute(packet, canvas, nearest)
        return { generation: packet.generation, width: packet.width, height: packet.height, hasMore: packet.hasMore }
      }

      const { generation, width, height, patches } = parseDesktopFrame(bytes)
      if (contextLost || !resources) {
        return { generation, width, height }
      }
      if (canvas.width !== width || canvas.height !== height) {
        canvas.width = width
        canvas.height = height
      }
      if (resources.vao) gl.bindVertexArray?.(resources.vao)
      gl.useProgram(resources.program)
      gl.bindFramebuffer?.(gl.FRAMEBUFFER, null)
      gl.activeTexture(gl.TEXTURE0)
      gl.bindTexture(gl.TEXTURE_2D, resources.texture)
      const resized = texWidth !== width || texHeight !== height
      const singleFullFrame =
        patches.length === 1 &&
        patches[0].x === 0 &&
        patches[0].y === 0 &&
        patches[0].w === width &&
        patches[0].h === height
      if (resized) {
        texWidth = width
        texHeight = height
        gl.viewport(0, 0, width, height)
        if (singleFullFrame) {
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, patches[0].pixels)
        } else {
          gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, width, height, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
          for (const { x, y, w, h, pixels } of patches) {
            gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
          }
        }
      } else {
        for (const { x, y, w, h, pixels } of patches) {
          gl.texSubImage2D(gl.TEXTURE_2D, 0, x, y, w, h, gl.RGBA, gl.UNSIGNED_BYTE, pixels)
        }
      }
      gl.drawArrays(gl.TRIANGLES, 0, 3)
      return { generation, width, height }
    },
    present,
    captureFrame() {
      present()
      return captureCanvasElement(canvas)
    },
    setActualSize(actual: boolean) {
      if (nearest === actual) return
      nearest = actual
      applyFiltering()
      present()
    },
    dispose() {
      canvas.removeEventListener?.('webglcontextlost', handleContextLost)
      canvas.removeEventListener?.('webglcontextrestored', handleContextRestored)
      egfxRenderer?.dispose()
      egfxRenderer = null
      if (resources) {
        gl.deleteTexture(resources.texture)
        gl.deleteProgram(resources.program)
        if (resources.vao) gl.deleteVertexArray?.(resources.vao)
        resources = null
      }
    }
  }
}
