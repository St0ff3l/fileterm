export const BLIT_VERTEX_SHADER = `#version 300 es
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

export const BLIT_FRAGMENT_SHADER = `#version 300 es
precision mediump float;
uniform sampler2D uTex;
in vec2 vUv;
out vec4 outColor;
void main() {
  outColor = vec4(texture(uTex, vUv).rgb, 1.0);
}
`

export const BGRA_BLIT_FRAGMENT_SHADER = `#version 300 es
precision mediump float;
uniform sampler2D uTex;
in vec2 vUv;
out vec4 outColor;
void main() {
  outColor = vec4(texture(uTex, vUv).bgr, 1.0);
}
`

export type GpuSurface = {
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

export type BlitProgram = {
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

/** Compiles and links a WebGL2 quad-blit shader program sharing `uTex` on texture unit 0. */
export function createBlitProgram(
  gl: WebGL2RenderingContext,
  fsSource: string = BLIT_FRAGMENT_SHADER
): BlitProgram | null {
  const vs = compileShader(gl, gl.VERTEX_SHADER, BLIT_VERTEX_SHADER)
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

export function createSurfaceTarget(
  gl: WebGL2RenderingContext,
  id: number,
  width: number,
  height: number
): GpuSurface | null {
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

export function deleteSurfaceTarget(gl: WebGL2RenderingContext, surface: GpuSurface) {
  gl.deleteFramebuffer(surface.fbo)
  gl.deleteTexture(surface.texture)
}
