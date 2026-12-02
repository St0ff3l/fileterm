import { useEffect, useEffectEvent, useRef, type Dispatch, type RefObject, type SetStateAction } from 'react'
import type { DesktopInput } from '@fileterm/core'
import { readDesktopFrame, sendDesktopInput, waitDesktopFrame } from '../../../bridge/tauri-api'
import { createDesktopCanvasRenderer, type DesktopCanvasRenderer, type DesktopFrameCapture } from './desktop-renderer'
import type { DesktopFrameCounters } from './remote-desktop-toolbar-popover'

type KeyInput = Extract<DesktopInput, { kind: 'key' }>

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
    setError('')
    forceFull.current = true
    renderer.current?.present()

    const scheduleNext = (delayMs: number) => {
      if (stopped) return
      timer = window.setTimeout(() => void update(), delayMs)
    }

    const applyFrame = async (data: ArrayBuffer, readStarted: number): Promise<'skip' | 'scheduled' | 'continue'> => {
      const activeRenderer = renderer.current
      if (!activeRenderer || !data.byteLength) return 'skip'
      const readMs = performance.now() - readStarted
      const drawStarted = performance.now()
      const { generation: next, width, height, hasMore } = await activeRenderer.draw(data)
      if (stopped) return 'scheduled'
      expectMore = Boolean(hasMore)
      const drawMs = performance.now() - drawStarted
      if (next !== generation.current) {
        keys.current.clear()
        pointer.current.buttons = 0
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
          if (expectMore || forceFull.current) {
            const readStarted = performance.now()
            const requestedFull = forceFull.current
            const data = await readDesktopFrame(tabId, generation.current, requestedFull)
            if (stopped) return
            const outcome = await applyFrame(data, readStarted)
            if (outcome === 'scheduled') return
            if (outcome === 'continue') continue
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
        if (!stopped) setError(String(error))
      }
    }

    void update()
    return () => {
      stopped = true
      window.clearTimeout(timer)
    }
  }, [active, connected, tabId])

  return {
    captureFrame(): Promise<DesktopFrameCapture | null> {
      return renderer.current ? renderer.current.captureFrame() : Promise.resolve(null)
    }
  }
}
