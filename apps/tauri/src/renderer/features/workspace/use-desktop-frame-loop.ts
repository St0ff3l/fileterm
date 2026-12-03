import { useEffect, useEffectEvent, useRef, type Dispatch, type RefObject, type SetStateAction } from 'react'
import type { DesktopInput } from '@fileterm/core'
import { readDesktopFrame, sendDesktopInput, waitDesktopFrame } from '../../../bridge/tauri-api'
import {
  isGpuCommandPacket,
  parseGpuCommandPacketAsync,
  peekGpuPacketMeta,
  type ParsedGpuCommandPacket
} from './desktop-egfx-protocol'
import { createDesktopCanvasRenderer, type DesktopCanvasRenderer, type DesktopFrameCapture } from './desktop-renderer'
import type { DesktopFrameCounters } from './remote-desktop-toolbar-popover'

type KeyInput = Extract<DesktopInput, { kind: 'key' }>
type PrefetchedFrame = {
  data: ArrayBuffer
  readMs: number
  parsedPromise: Promise<ParsedGpuCommandPacket> | null
}

type UseDesktopFrameLoopParams = {
  active: boolean
  connected: boolean
  tabId: string
  actual: boolean
  frameRate: number
  canvas: RefObject<HTMLCanvasElement | null>
  generation: RefObject<number>
  counters: RefObject<DesktopFrameCounters>
  keys: RefObject<Map<string, KeyInput>>
  pointer: RefObject<{ x: number; y: number; buttons: number }>
  setRemote: Dispatch<SetStateAction<{ width: number; height: number }>>
  setReady: Dispatch<SetStateAction<boolean>>
  setError: Dispatch<SetStateAction<string>>
}

/**
 * Manages the event-driven remote desktop frame read/wait loop and keeps the
 * WebGL2 + WebCodecs renderer warm across tab switches while pausing reads when inactive.
 */
export function useDesktopFrameLoop({
  active,
  connected,
  tabId,
  actual,
  frameRate,
  canvas,
  generation,
  counters,
  keys,
  pointer,
  setRemote,
  setReady,
  setError
}: UseDesktopFrameLoopParams) {
  const renderer = useRef<DesktopCanvasRenderer | null>(null)
  const forceFull = useRef(true)
  const lastRefreshAt = useRef(0)
  const currentFrameRate = useEffectEvent(() => frameRate)

  useEffect(() => {
    renderer.current?.setActualSize(actual)
  }, [actual])

  useEffect(() => {
    if (!connected) return
    const element = canvas.current
    if (!element) return
    const requestRefresh = () => {
      forceFull.current = true
      const now = performance.now()
      if (now - lastRefreshAt.current < 500) return
      lastRefreshAt.current = now
      if (generation.current) {
        void sendDesktopInput(tabId, generation.current, { kind: 'refresh' }).catch(() => undefined)
      }
    }
    const created = createDesktopCanvasRenderer(element, requestRefresh, requestRefresh)
    created.setActualSize(actual)
    renderer.current = created
    forceFull.current = true
    return () => {
      if (renderer.current === created) renderer.current = null
      created.dispose()
    }
  }, [connected, tabId])

  useEffect(() => {
    if (!active || !connected) return
    let stopped = false
    let timer = 0
    let lastFrameAt = 0
    let expectMore = true
    const loopRenderer = renderer.current
    let prefetchedRead: Promise<PrefetchedFrame | null> | null = null
    setError('')
    forceFull.current = true
    renderer.current?.present()

    const scheduleNext = (delayMs: number) => {
      if (stopped) return
      timer = window.setTimeout(() => void update(), delayMs)
    }

    const startRead = (requestedFull: boolean): Promise<PrefetchedFrame> => {
      const readStarted = performance.now()
      return readDesktopFrame(tabId, generation.current, requestedFull).then((data) => {
        const readMs = performance.now() - readStarted
        const parsedPromise = data.byteLength > 0 && isGpuCommandPacket(data) ? parseGpuCommandPacketAsync(data) : null
        if (parsedPromise) void parsedPromise.catch(() => undefined)
        return { data, readMs, parsedPromise }
      })
    }

    const applyDetachedFrame = async (target: DesktopCanvasRenderer, frame: PrefetchedFrame) => {
      try {
        const meta = peekGpuPacketMeta(frame.data)
        if (meta && generation.current !== 0 && meta.generation !== generation.current) return
        const parsed = frame.parsedPromise ? await frame.parsedPromise : undefined
        if (renderer.current !== target) return
        await target.draw(frame.data, parsed)
      } catch {
        // Ignore teardown/stale errors when applying a drained EGFX delta to a backgrounded surface.
      }
    }

    const discardPrefetch = (pending: Promise<PrefetchedFrame | null>) => {
      void pending
        .then((fetched) => {
          if (fetched && fetched.data.byteLength > 0 && renderer.current === loopRenderer && loopRenderer) {
            return applyDetachedFrame(loopRenderer, fetched)
          }
          return undefined
        })
        .catch(() => undefined)
    }

    const applyFrame = async (
      frame: PrefetchedFrame,
      readStarted: number
    ): Promise<'skip' | 'scheduled' | 'continue'> => {
      const activeRenderer = renderer.current
      const { data, readMs, parsedPromise } = frame
      if (!activeRenderer || !data.byteLength) return 'skip'
      const meta = peekGpuPacketMeta(data)
      if (
        meta &&
        meta.generation === generation.current &&
        currentFrameRate() >= 60 &&
        !forceFull.current &&
        !prefetchedRead
      ) {
        if (meta.hasMore) {
          prefetchedRead = startRead(false)
        } else {
          const expectedGen = meta.generation
          prefetchedRead = waitDesktopFrame(tabId, expectedGen, 250).then((hasFrame) => {
            if (!hasFrame || stopped || forceFull.current || generation.current !== expectedGen) {
              return null
            }
            return startRead(false)
          })
        }
      }
      const drawStarted = performance.now()
      const parsed = parsedPromise ? await parsedPromise : undefined
      const { generation: next, width, height, hasMore } = await activeRenderer.draw(data, parsed)
      if (stopped) return 'scheduled'
      expectMore = Boolean(hasMore) || Boolean(prefetchedRead)
      const drawMs = performance.now() - drawStarted
      if (next !== generation.current) {
        keys.current.clear()
        pointer.current.buttons = 0
        if (prefetchedRead) {
          void prefetchedRead.catch(() => undefined)
          prefetchedRead = null
        }
      }
      if (counters.current.generation !== next) {
        counters.current = { generation: next, frames: 0, bytes: 0, readMs, drawMs }
      }
      counters.current.frames += 1
      counters.current.bytes += data.byteLength
      counters.current.readMs = readMs
      counters.current.drawMs = drawMs
      setRemote((previous) => (previous.width === width && previous.height === height ? previous : { width, height }))
      generation.current = next
      forceFull.current = false
      lastFrameAt = performance.now()
      setReady(true)
      const rate = currentFrameRate()
      const remaining = rate < 60 && !expectMore ? Math.ceil(1000 / rate - (lastFrameAt - readStarted)) : 0
      if (remaining > 0) {
        scheduleNext(remaining)
        return 'scheduled'
      }
      return 'continue'
    }

    const update = async () => {
      try {
        while (!stopped) {
          if (expectMore || forceFull.current || prefetchedRead) {
            const readStarted = performance.now()
            const pending = prefetchedRead
            prefetchedRead = null
            let fetched: PrefetchedFrame | null
            if (forceFull.current) {
              if (pending) discardPrefetch(pending)
              fetched = await startRead(true)
            } else if (pending) {
              fetched = await pending
            } else {
              fetched = await startRead(false)
            }
            if (stopped) {
              if (fetched && fetched.data.byteLength > 0 && renderer.current === loopRenderer && loopRenderer) {
                void applyDetachedFrame(loopRenderer, fetched)
              }
              return
            }
            if (fetched) {
              const outcome = await applyFrame(fetched, readStarted)
              if (outcome === 'scheduled') return
              if (outcome === 'continue') continue
            }
            expectMore = false
          }
          const waitedWithFull = forceFull.current
          while (!stopped) {
            const hasFrame = await waitDesktopFrame(tabId, generation.current, 250)
            if (stopped) return
            if (!hasFrame && (!forceFull.current || waitedWithFull)) continue
            const rate = currentFrameRate()
            const remaining =
              rate < 60 && lastFrameAt > 0 ? Math.ceil(1000 / rate - (performance.now() - lastFrameAt)) : 0
            if (remaining > 0) {
              expectMore = true
              scheduleNext(remaining)
              return
            }
            expectMore = true
            break
          }
        }
      } catch (error) {
        if (prefetchedRead) {
          void prefetchedRead.catch(() => undefined)
          prefetchedRead = null
        }
        if (!stopped) setError(String(error))
      }
    }

    void update()
    return () => {
      stopped = true
      const pending = prefetchedRead
      prefetchedRead = null
      if (pending) discardPrefetch(pending)
      window.clearTimeout(timer)
    }
  }, [active, connected, tabId])

  return {
    captureFrame(): Promise<DesktopFrameCapture | null> {
      return renderer.current ? renderer.current.captureFrame() : Promise.resolve(null)
    }
  }
}
