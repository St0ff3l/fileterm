export type ParsedH264AccessUnit = {
  sps: Uint8Array | null
  pps: Uint8Array | null
  isKeyFrame: boolean
  hasVcl: boolean
  avccData: Uint8Array
}

function isValidAvccStream(data: Uint8Array): boolean {
  if (data.byteLength < 5) return false
  let offset = 0
  while (offset + 4 <= data.byteLength) {
    const len = ((data[offset] << 24) >>> 0) | (data[offset + 1] << 16) | (data[offset + 2] << 8) | data[offset + 3]
    offset += 4
    if (len === 0 || offset + len > data.byteLength) return false
    offset += len
  }
  return offset === data.byteLength
}

function nextStartCode(data: Uint8Array, from: number): [number, number] | null {
  let i = from
  while (i + 2 < data.byteLength) {
    if (data[i + 2] > 1) {
      i += 3
      continue
    }
    if (data[i] === 0 && data[i + 1] === 0) {
      if (data[i + 2] === 1) return [3, i]
      if (i + 3 < data.byteLength && data[i + 2] === 0 && data[i + 3] === 1) return [4, i]
    }
    i += 1
  }
  return null
}

function looksLikeAnnexB(data: Uint8Array): boolean {
  if (data.byteLength >= 3 && data[0] === 0 && data[1] === 0 && data[2] === 1) return true
  if (data.byteLength >= 4 && data[0] === 0 && data[1] === 0 && data[2] === 0 && data[3] === 1) return true
  return nextStartCode(data, 0) !== null && !isValidAvccStream(data)
}

function bytesEqual(a: Uint8Array | null, b: Uint8Array | null): boolean {
  if (a === b) return true
  if (!a || !b || a.byteLength !== b.byteLength) return false
  for (let i = 0; i < a.byteLength; i++) {
    if (a[i] !== b[i]) return false
  }
  return true
}

/**
 * Parses an H.264 Annex B or AVCC access unit into out-of-band SPS/PPS parameter sets
 * and length-prefixed AVCC slice payload suitable for WebCodecs `VideoDecoder`.
 */
export function parseH264AccessUnit(data: Uint8Array): ParsedH264AccessUnit {
  let sps: Uint8Array | null = null
  let pps: Uint8Array | null = null
  let isKeyFrame = false
  let hasVcl = false
  const slices: Uint8Array[] = []
  let avccBytes = 0

  const recordNal = (nal: Uint8Array) => {
    if (!nal.byteLength) return
    const nalType = nal[0] & 0x1f
    if (nalType === 7) {
      sps = nal
      return
    }
    if (nalType === 8) {
      pps = nal
      return
    }
    if (nalType === 9) return
    if (nalType === 5) isKeyFrame = true
    if (nalType >= 1 && nalType <= 5) hasVcl = true
    slices.push(nal)
    avccBytes += 4 + nal.byteLength
  }

  if (looksLikeAnnexB(data)) {
    let current = nextStartCode(data, 0)
    while (current) {
      const [startLen, nalStart] = current
      const bodyStart = nalStart + startLen
      const next = nextStartCode(data, bodyStart)
      const bodyEnd = next ? next[1] : data.byteLength
      recordNal(data.subarray(bodyStart, bodyEnd))
      current = next
    }
  } else {
    let offset = 0
    while (offset + 4 <= data.byteLength) {
      const len = ((data[offset] << 24) >>> 0) | (data[offset + 1] << 16) | (data[offset + 2] << 8) | data[offset + 3]
      offset += 4
      if (len === 0 || offset + len > data.byteLength) {
        return { sps: null, pps: null, isKeyFrame: false, hasVcl: false, avccData: new Uint8Array(0) }
      }
      recordNal(data.subarray(offset, offset + len))
      offset += len
    }
  }

  const avccData = new Uint8Array(avccBytes)
  let writeAt = 0
  for (const nal of slices) {
    const len = nal.byteLength
    avccData[writeAt] = (len >>> 24) & 0xff
    avccData[writeAt + 1] = (len >>> 16) & 0xff
    avccData[writeAt + 2] = (len >>> 8) & 0xff
    avccData[writeAt + 3] = len & 0xff
    avccData.set(nal, writeAt + 4)
    writeAt += 4 + len
  }

  return { sps, pps, isKeyFrame, hasVcl, avccData }
}

/**
 * Builds an ISO 14496-15 AVCDecoderConfigurationRecord (`avcC`) and matching RFC 6381
 * `avc1.PPCCLL` codec string required by Safari/WKWebView and Chromium `VideoDecoder`.
 */
export function buildAvcC(sps: Uint8Array, pps: Uint8Array): { codec: string; description: Uint8Array } {
  const profile = sps.byteLength > 1 ? sps[1] : 0x42
  const compat = sps.byteLength > 2 ? sps[2] : 0xe0
  const level = sps.byteLength > 3 ? sps[3] : 0x28
  const hex = (n: number) => n.toString(16).padStart(2, '0')
  const codec = `avc1.${hex(profile)}${hex(compat)}${hex(level)}`

  const description = new Uint8Array(11 + sps.byteLength + pps.byteLength)
  description[0] = 1 // configurationVersion
  description[1] = profile
  description[2] = compat
  description[3] = level
  description[4] = 0xff // lengthSizeMinusOne = 3 (4-byte NAL length)
  description[5] = 0xe1 // numOfSequenceParameterSets = 1
  description[6] = (sps.byteLength >>> 8) & 0xff
  description[7] = sps.byteLength & 0xff
  description.set(sps, 8)
  const ppsOffset = 8 + sps.byteLength
  description[ppsOffset] = 1 // numOfPictureParameterSets = 1
  description[ppsOffset + 1] = (pps.byteLength >>> 8) & 0xff
  description[ppsOffset + 2] = pps.byteLength & 0xff
  description.set(pps, ppsOffset + 3)

  return { codec, description }
}

let cachedSupport: Promise<boolean> | null = null

/** Probes whether the host WebView supports WebCodecs H.264 hardware/low-latency decoding and WebGL2. */
export function detectWebCodecsH264Support(): Promise<boolean> {
  if (cachedSupport) return cachedSupport
  cachedSupport = (async () => {
    if (
      typeof WebGL2RenderingContext === 'undefined' ||
      typeof VideoDecoder === 'undefined' ||
      typeof EncodedVideoChunk === 'undefined' ||
      typeof VideoDecoder.isConfigSupported !== 'function'
    ) {
      return false
    }
    if (typeof document !== 'undefined') {
      const probe = document.createElement('canvas').getContext('webgl2')
      if (!probe) return false
      probe.getExtension('WEBGL_lose_context')?.loseContext()
    }
    for (const hardwareAcceleration of ['prefer-hardware', 'no-preference'] as const) {
      try {
        const result = await VideoDecoder.isConfigSupported({
          codec: 'avc1.42c028',
          hardwareAcceleration,
          optimizeForLatency: true
        })
        if (result.supported) return true
      } catch {
        // Ignore unsupported option combination and test fallback.
      }
    }
    return false
  })()
  return cachedSupport
}

/**
 * Low-latency WebCodecs H.264 `VideoDecoder` wrapper outputting GPU-backed `VideoFrame`s.
 */
export class WebCodecsH264Decoder {
  private decoder: VideoDecoder | null = null
  private sps: Uint8Array | null = null
  private pps: Uint8Array | null = null
  private awaitingKeyFrame = true
  private timestampUs = 0
  private pendingFrames = new Map<
    number,
    { resolve(frame: VideoFrame | null): void; timer: ReturnType<typeof setTimeout> }
  >()
  private onErrorCallback?: () => void

  constructor(onError?: () => void) {
    this.onErrorCallback = onError
  }

  private clearPendingFrames() {
    for (const pending of this.pendingFrames.values()) {
      clearTimeout(pending.timer)
      pending.resolve(null)
    }
    this.pendingFrames.clear()
  }

  private ensureDecoder(): VideoDecoder | null {
    if (this.decoder && this.decoder.state !== 'closed') {
      return this.decoder
    }
    if (typeof VideoDecoder === 'undefined') return null
    this.decoder = new VideoDecoder({
      output: (frame) => {
        const pending = this.pendingFrames.get(frame.timestamp)
        if (pending) {
          this.pendingFrames.delete(frame.timestamp)
          clearTimeout(pending.timer)
          pending.resolve(frame)
        } else {
          frame.close()
        }
      },
      error: () => {
        this.clearPendingFrames()
        this.reset()
        this.onErrorCallback?.()
      }
    })
    return this.decoder
  }

  private configure(sps: Uint8Array, pps: Uint8Array): boolean {
    const decoder = this.ensureDecoder()
    if (!decoder) return false
    const { codec, description } = buildAvcC(sps, pps)
    for (const hardwareAcceleration of ['prefer-hardware', 'no-preference'] as const) {
      try {
        decoder.configure({
          codec,
          description,
          optimizeForLatency: true,
          hardwareAcceleration
        })
        this.awaitingKeyFrame = true
        return true
      } catch {
        // Retry with softer preference if driver refuses hint.
      }
    }
    return false
  }

  /**
   * Submits an H.264 access unit to `VideoDecoder`. When `wantFrame` is false and the
   * decoder queue is shallow, submission returns `null` immediately without waiting for output.
   */
  submit(data: Uint8Array, wantFrame = true): Promise<VideoFrame | null> | null {
    const parsed = parseH264AccessUnit(data)
    let paramsChanged = false
    if (parsed.sps && !bytesEqual(parsed.sps, this.sps)) {
      this.sps = parsed.sps.slice()
      paramsChanged = true
    }
    if (parsed.pps && !bytesEqual(parsed.pps, this.pps)) {
      this.pps = parsed.pps.slice()
      paramsChanged = true
    }
    if (paramsChanged && this.sps && this.pps) {
      if (!this.configure(this.sps, this.pps)) return null
    }
    if (!parsed.hasVcl || !parsed.avccData.byteLength) return null
    if (!this.decoder || this.decoder.state !== 'configured') return null
    if (this.awaitingKeyFrame && !parsed.isKeyFrame) {
      return null
    }

    const chunkTimestamp = this.timestampUs
    this.timestampUs += 16_667
    const needsWait = wantFrame || this.decoder.decodeQueueSize >= 8
    if (!needsWait) {
      try {
        const chunk = new EncodedVideoChunk({
          type: parsed.isKeyFrame ? 'key' : 'delta',
          timestamp: chunkTimestamp,
          data: parsed.avccData
        })
        this.decoder.decode(chunk)
        this.awaitingKeyFrame = false
      } catch {
        this.clearPendingFrames()
        this.reset()
        this.onErrorCallback?.()
      }
      return null
    }

    const promise = new Promise<VideoFrame | null>((resolve) => {
      const timer = setTimeout(() => {
        const pending = this.pendingFrames.get(chunkTimestamp)
        if (pending?.resolve === settledResolve) {
          this.pendingFrames.delete(chunkTimestamp)
          resolve(null)
        }
      }, 250)
      const settledResolve = (frame: VideoFrame | null) => {
        clearTimeout(timer)
        resolve(frame)
      }
      this.pendingFrames.set(chunkTimestamp, { resolve: settledResolve, timer })
      try {
        const chunk = new EncodedVideoChunk({
          type: parsed.isKeyFrame ? 'key' : 'delta',
          timestamp: chunkTimestamp,
          data: parsed.avccData
        })
        this.decoder?.decode(chunk)
        this.awaitingKeyFrame = false
      } catch {
        this.pendingFrames.delete(chunkTimestamp)
        clearTimeout(timer)
        this.clearPendingFrames()
        this.reset()
        this.onErrorCallback?.()
        resolve(null)
      }
    })

    if (!wantFrame) {
      return promise.then((frame) => {
        frame?.close()
        return null
      })
    }
    return promise
  }

  async decode(data: Uint8Array): Promise<VideoFrame | null> {
    return (await this.submit(data, true)) ?? null
  }

  reset() {
    this.clearPendingFrames()
    this.sps = null
    this.pps = null
    this.awaitingKeyFrame = true
    if (this.decoder && this.decoder.state === 'configured') {
      try {
        this.decoder.reset()
      } catch {
        this.dispose()
      }
    }
  }

  dispose() {
    this.clearPendingFrames()
    if (this.decoder && this.decoder.state !== 'closed') {
      try {
        this.decoder.close()
      } catch {
        // Ignore already-closed errors.
      }
    }
    this.decoder = null
    this.sps = null
    this.pps = null
    this.awaitingKeyFrame = true
  }
}
