export const GPU_PACKET_FLAG = 0x8000_0000
export const GPU_MORE_PENDING_FLAG = 0x4000_0000
export const GPU_DEFLATE_FLAG = 0x2000_0000
const GPU_OP_COUNT_MASK = 0x1fff_ffff

export const EGFX_OP_RESET_GRAPHICS = 1
export const EGFX_OP_CREATE_SURFACE = 2
export const EGFX_OP_DELETE_SURFACE = 3
export const EGFX_OP_MAP_SURFACE = 4
export const EGFX_OP_AVC420_FRAME = 5
export const EGFX_OP_BITMAP_RGBA = 6
export const EGFX_OP_SOLID_FILL = 7
export const EGFX_OP_SURFACE_TO_SURFACE = 8
export const EGFX_OP_SURFACE_TO_CACHE = 9
export const EGFX_OP_CACHE_TO_SURFACE = 10
export const EGFX_OP_EVICT_CACHE = 11
export const EGFX_OP_END_FRAME = 12

export const EGFX_AVC_MODE_420 = 0
export const EGFX_AVC_MODE_444_V1_MAIN = 1
export const EGFX_AVC_MODE_444_V1_AUX = 2
export const EGFX_AVC_MODE_444_V2_MAIN = 3
export const EGFX_AVC_MODE_444_V2_AUX = 4
export type AvcFrameMode = 0 | 1 | 2 | 3 | 4

export const EGFX_BITMAP_FLAG_BGRA = 1

export type AvcBlitRect = {
  srcX: number
  srcY: number
  dstX: number
  dstY: number
  w: number
  h: number
}

export type GpuOp =
  | { kind: 'resetGraphics'; width: number; height: number }
  | { kind: 'createSurface'; surfaceId: number; width: number; height: number }
  | { kind: 'deleteSurface'; surfaceId: number }
  | { kind: 'mapSurface'; surfaceId: number; originX: number; originY: number; targetW: number; targetH: number }
  | { kind: 'avc420Frame'; surfaceId: number; avcMode: AvcFrameMode; blits: AvcBlitRect[]; h264: Uint8Array }
  | {
      kind: 'bitmapRgba'
      surfaceId: number
      x: number
      y: number
      w: number
      h: number
      rgba: Uint8Array
      bgra?: boolean
    }
  | {
      kind: 'solidFill'
      surfaceId: number
      rgba: [number, number, number, number]
      rects: Array<{ left: number; top: number; right: number; bottom: number }>
    }
  | {
      kind: 'surfaceToSurface'
      srcSurfaceId: number
      dstSurfaceId: number
      srcX: number
      srcY: number
      w: number
      h: number
      dstPoints: Array<{ x: number; y: number }>
    }
  | { kind: 'surfaceToCache'; surfaceId: number; cacheSlot: number; x: number; y: number; w: number; h: number }
  | { kind: 'cacheToSurface'; surfaceId: number; cacheSlot: number; dstPoints: Array<{ x: number; y: number }> }
  | { kind: 'evictCache'; cacheSlot: number }
  | { kind: 'endFrame'; frameId: number }

export type ParsedGpuCommandPacket = {
  generation: number
  width: number
  height: number
  hasMore: boolean
  ops: GpuOp[]
}

export function isGpuCommandPacket(bytes: ArrayBuffer): boolean {
  if (bytes.byteLength < 12) return false
  const flags = new DataView(bytes).getUint32(8, true)
  return (flags & GPU_PACKET_FLAG) !== 0
}

/** Reads the generation and `hasMore` flag from an un-inflated GPU packet header in constant time. */
export function peekGpuPacketMeta(bytes: ArrayBuffer): { generation: number; hasMore: boolean } | null {
  if (bytes.byteLength < 12) return null
  const view = new DataView(bytes)
  const flags = view.getUint32(8, true)
  if ((flags & GPU_PACKET_FLAG) === 0) return null
  return {
    generation: view.getUint32(0, true),
    hasMore: (flags & GPU_MORE_PENDING_FLAG) !== 0
  }
}

export function detectDeflateRawSupport(): boolean {
  if (typeof DecompressionStream !== 'function' || typeof Response !== 'function') {
    return false
  }
  try {
    new DecompressionStream('deflate-raw')
    return true
  } catch {
    return false
  }
}

function parseGpuPacketHeader(bytes: ArrayBuffer) {
  if (bytes.byteLength < 12) throw new Error('Invalid GPU desktop frame')
  const view = new DataView(bytes)
  const generation = view.getUint32(0, true)
  const width = view.getUint16(4, true)
  const height = view.getUint16(6, true)
  const rawCount = view.getUint32(8, true)
  if ((rawCount & GPU_PACKET_FLAG) === 0 || !width || !height || width * height > 8192 * 4320) {
    throw new Error('Invalid GPU desktop frame bounds')
  }
  const hasMore = (rawCount & GPU_MORE_PENDING_FLAG) !== 0
  const compressed = (rawCount & GPU_DEFLATE_FLAG) !== 0
  const opCount = (rawCount & GPU_OP_COUNT_MASK) >>> 0
  return { generation, width, height, hasMore, compressed, opCount }
}

export function parseGpuCommandPacket(bytes: ArrayBuffer): ParsedGpuCommandPacket {
  const { generation, width, height, hasMore, compressed, opCount } = parseGpuPacketHeader(bytes)
  if (compressed) throw new Error('Compressed GPU desktop frame requires async parser')
  return { generation, width, height, hasMore, ops: parseGpuOps(bytes, 12, opCount) }
}

export async function parseGpuCommandPacketAsync(bytes: ArrayBuffer): Promise<ParsedGpuCommandPacket> {
  const { generation, width, height, hasMore, compressed, opCount } = parseGpuPacketHeader(bytes)
  if (!compressed) {
    return { generation, width, height, hasMore, ops: parseGpuOps(bytes, 12, opCount) }
  }
  const stream = new DecompressionStream('deflate-raw')
  const writer = stream.writable.getWriter()
  const writeDone = writer.write(new Uint8Array(bytes, 12)).then(() => writer.close())
  const [inflated] = await Promise.all([new Response(stream.readable).arrayBuffer(), writeDone])
  return { generation, width, height, hasMore, ops: parseGpuOps(inflated, 0, opCount) }
}

function parseGpuOps(bytes: ArrayBuffer, startOffset: number, opCount: number): GpuOp[] {
  const view = new DataView(bytes)
  const ops: GpuOp[] = []
  let offset = startOffset
  for (let i = 0; i < opCount; i++) {
    if (offset + 8 > bytes.byteLength) throw new Error('Invalid GPU command header')
    const opcode = view.getUint8(offset)
    const opFlags = view.getUint8(offset + 1)
    const surfaceId = view.getUint16(offset + 2, true)
    const payloadLen = view.getUint32(offset + 4, true)
    offset += 8
    const end = offset + payloadLen
    if (end > bytes.byteLength) throw new Error('Invalid GPU command payload')
    switch (opcode) {
      case EGFX_OP_RESET_GRAPHICS:
        if (payloadLen < 4) throw new Error('Invalid RESET_GRAPHICS op')
        ops.push({
          kind: 'resetGraphics',
          width: view.getUint16(offset, true),
          height: view.getUint16(offset + 2, true)
        })
        break
      case EGFX_OP_CREATE_SURFACE:
        if (payloadLen < 4) throw new Error('Invalid CREATE_SURFACE op')
        ops.push({
          kind: 'createSurface',
          surfaceId,
          width: view.getUint16(offset, true),
          height: view.getUint16(offset + 2, true)
        })
        break
      case EGFX_OP_DELETE_SURFACE:
        ops.push({ kind: 'deleteSurface', surfaceId })
        break
      case EGFX_OP_MAP_SURFACE:
        if (payloadLen < 16) throw new Error('Invalid MAP_SURFACE op')
        ops.push({
          kind: 'mapSurface',
          surfaceId,
          originX: view.getUint32(offset, true),
          originY: view.getUint32(offset + 4, true),
          targetW: view.getUint32(offset + 8, true),
          targetH: view.getUint32(offset + 12, true)
        })
        break
      case EGFX_OP_AVC420_FRAME: {
        if (payloadLen < 4) throw new Error('Invalid AVC420_FRAME op')
        const blitCount = view.getUint16(offset, true)
        const rawMode = view.getUint16(offset + 2, true)
        const avcMode: AvcFrameMode = rawMode >= 1 && rawMode <= 4 ? (rawMode as AvcFrameMode) : EGFX_AVC_MODE_420
        const tableBytes = 4 + blitCount * 12
        if (tableBytes > payloadLen) throw new Error('Invalid AVC420_FRAME blits')
        const blits: AvcBlitRect[] = []
        let pos = offset + 4
        for (let b = 0; b < blitCount; b++) {
          blits.push({
            srcX: view.getUint16(pos, true),
            srcY: view.getUint16(pos + 2, true),
            dstX: view.getUint16(pos + 4, true),
            dstY: view.getUint16(pos + 6, true),
            w: view.getUint16(pos + 8, true),
            h: view.getUint16(pos + 10, true)
          })
          pos += 12
        }
        ops.push({
          kind: 'avc420Frame',
          surfaceId,
          avcMode,
          blits,
          h264: new Uint8Array(bytes, offset + tableBytes, payloadLen - tableBytes)
        })
        break
      }
      case EGFX_OP_BITMAP_RGBA: {
        if (payloadLen < 8) throw new Error('Invalid BITMAP_RGBA op')
        const x = view.getUint16(offset, true)
        const y = view.getUint16(offset + 2, true)
        const w = view.getUint16(offset + 4, true)
        const h = view.getUint16(offset + 6, true)
        const expected = w * h * 4
        if (8 + expected > payloadLen) throw new Error('Invalid BITMAP_RGBA pixels')
        ops.push({
          kind: 'bitmapRgba',
          surfaceId,
          x,
          y,
          w,
          h,
          rgba: new Uint8Array(bytes, offset + 8, expected),
          bgra: (opFlags & EGFX_BITMAP_FLAG_BGRA) !== 0
        })
        break
      }
      case EGFX_OP_SOLID_FILL: {
        if (payloadLen < 8) throw new Error('Invalid SOLID_FILL op')
        const rgba: [number, number, number, number] = [
          view.getUint8(offset),
          view.getUint8(offset + 1),
          view.getUint8(offset + 2),
          view.getUint8(offset + 3)
        ]
        const count = view.getUint16(offset + 4, true)
        if (8 + count * 8 > payloadLen) throw new Error('Invalid SOLID_FILL rects')
        const rects = []
        let pos = offset + 8
        for (let r = 0; r < count; r++) {
          rects.push({
            left: view.getUint16(pos, true),
            top: view.getUint16(pos + 2, true),
            right: view.getUint16(pos + 4, true),
            bottom: view.getUint16(pos + 6, true)
          })
          pos += 8
        }
        ops.push({ kind: 'solidFill', surfaceId, rgba, rects })
        break
      }
      case EGFX_OP_SURFACE_TO_SURFACE: {
        if (payloadLen < 12) throw new Error('Invalid SURFACE_TO_SURFACE op')
        const dstSurfaceId = view.getUint16(offset, true)
        const srcX = view.getUint16(offset + 2, true)
        const srcY = view.getUint16(offset + 4, true)
        const w = view.getUint16(offset + 6, true)
        const h = view.getUint16(offset + 8, true)
        const count = view.getUint16(offset + 10, true)
        if (12 + count * 4 > payloadLen) throw new Error('Invalid SURFACE_TO_SURFACE points')
        const dstPoints = []
        let pos = offset + 12
        for (let p = 0; p < count; p++) {
          dstPoints.push({ x: view.getUint16(pos, true), y: view.getUint16(pos + 2, true) })
          pos += 4
        }
        ops.push({ kind: 'surfaceToSurface', srcSurfaceId: surfaceId, dstSurfaceId, srcX, srcY, w, h, dstPoints })
        break
      }
      case EGFX_OP_SURFACE_TO_CACHE:
        if (payloadLen < 10) throw new Error('Invalid SURFACE_TO_CACHE op')
        ops.push({
          kind: 'surfaceToCache',
          surfaceId,
          cacheSlot: view.getUint16(offset, true),
          x: view.getUint16(offset + 2, true),
          y: view.getUint16(offset + 4, true),
          w: view.getUint16(offset + 6, true),
          h: view.getUint16(offset + 8, true)
        })
        break
      case EGFX_OP_CACHE_TO_SURFACE: {
        if (payloadLen < 4) throw new Error('Invalid CACHE_TO_SURFACE op')
        const cacheSlot = view.getUint16(offset, true)
        const count = view.getUint16(offset + 2, true)
        if (4 + count * 4 > payloadLen) throw new Error('Invalid CACHE_TO_SURFACE points')
        const dstPoints = []
        let pos = offset + 4
        for (let p = 0; p < count; p++) {
          dstPoints.push({ x: view.getUint16(pos, true), y: view.getUint16(pos + 2, true) })
          pos += 4
        }
        ops.push({ kind: 'cacheToSurface', surfaceId, cacheSlot, dstPoints })
        break
      }
      case EGFX_OP_EVICT_CACHE:
        if (payloadLen < 2) throw new Error('Invalid EVICT_CACHE op')
        ops.push({ kind: 'evictCache', cacheSlot: view.getUint16(offset, true) })
        break
      case EGFX_OP_END_FRAME:
        if (payloadLen < 4) throw new Error('Invalid END_FRAME op')
        ops.push({ kind: 'endFrame', frameId: view.getUint32(offset, true) })
        break
      default:
        throw new Error(`Unsupported GPU opcode ${opcode}`)
    }
    offset = end
  }
  if (offset !== bytes.byteLength) throw new Error('Trailing bytes in GPU desktop frame')
  return ops
}
