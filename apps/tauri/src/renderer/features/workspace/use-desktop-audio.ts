import { useEffect, useRef, type RefObject } from 'react'
import { readDesktopAudio, waitDesktopAudio } from '../../../bridge/tauri-api'

type UseDesktopAudioParams = {
  enabled: boolean
  connected: boolean
  tabId: string
  generation: RefObject<number>
  volume: number
  muted: boolean
}

export function useDesktopAudio({ enabled, connected, tabId, generation, volume, muted }: UseDesktopAudioParams) {
  const audioContext = useRef<AudioContext | null>(null)
  const gainNode = useRef<GainNode | null>(null)
  const nextPlayTime = useRef(0)
  const currentVolume = useRef({ volume, muted })
  currentVolume.current = { volume, muted }

  useEffect(() => {
    const gain = gainNode.current
    if (!gain || !audioContext.current) return
    gain.gain.setValueAtTime(muted ? 0 : Math.max(0, Math.min(1, volume / 100)), audioContext.current.currentTime)
  }, [volume, muted])

  useEffect(() => {
    if (!enabled || !connected) return
    let stopped = false
    let retryTimer = 0

    const sleep = (ms: number) =>
      new Promise<void>((resolve) => {
        retryTimer = window.setTimeout(resolve, ms)
      })

    const ensureAudio = (sampleRate: number): { ctx: AudioContext; gain: GainNode } | null => {
      const AudioCtor = window.AudioContext
      if (!AudioCtor) return null
      if (!audioContext.current) {
        const ctx = new AudioCtor({ sampleRate })
        const gain = ctx.createGain()
        gain.gain.value = currentVolume.current.muted ? 0 : Math.max(0, Math.min(1, currentVolume.current.volume / 100))
        gain.connect(ctx.destination)
        audioContext.current = ctx
        gainNode.current = gain
        nextPlayTime.current = ctx.currentTime
      }
      if (audioContext.current.state === 'suspended') {
        void audioContext.current.resume().catch(() => undefined)
      }
      return gainNode.current ? { ctx: audioContext.current, gain: gainNode.current } : null
    }

    const playPacket = (bytes: ArrayBuffer) => {
      if (bytes.byteLength <= 8) return
      const view = new DataView(bytes)
      const sampleRate = view.getUint32(0, true)
      const channels = view.getUint16(4, true)
      if (!sampleRate || !channels || channels > 2) return
      const pcmByteLength = bytes.byteLength - 8
      const frameCount = Math.floor(pcmByteLength / (channels * 2))
      if (frameCount <= 0) return
      const engine = ensureAudio(sampleRate)
      if (!engine) return
      const { ctx, gain } = engine
      const buffer = ctx.createBuffer(channels, frameCount, sampleRate)
      for (let ch = 0; ch < channels; ch++) {
        const channelData = buffer.getChannelData(ch)
        for (let i = 0; i < frameCount; i++) {
          const offset = 8 + (i * channels + ch) * 2
          channelData[i] = view.getInt16(offset, true) / 32768
        }
      }
      const source = ctx.createBufferSource()
      source.buffer = buffer
      source.connect(gain)
      const now = ctx.currentTime
      if (nextPlayTime.current < now || nextPlayTime.current - now > 0.25) {
        nextPlayTime.current = now + 0.02
      }
      source.start(nextPlayTime.current)
      nextPlayTime.current += buffer.duration
    }

    const pump = async () => {
      while (!stopped) {
        const gen = generation.current
        if (!gen) {
          await sleep(100)
          continue
        }
        try {
          const packet = await readDesktopAudio(tabId, gen)
          if (stopped) return
          if (generation.current !== gen) continue
          if (packet.byteLength > 8) {
            playPacket(packet)
            continue
          }
          await waitDesktopAudio(tabId, gen, 300)
        } catch {
          if (!stopped) await sleep(250)
        }
      }
    }

    void pump()

    return () => {
      stopped = true
      window.clearTimeout(retryTimer)
      nextPlayTime.current = 0
      const ctx = audioContext.current
      audioContext.current = null
      gainNode.current = null
      if (ctx) void ctx.close().catch(() => undefined)
    }
  }, [enabled, connected, tabId])
}
