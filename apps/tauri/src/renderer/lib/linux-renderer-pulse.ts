import type { FileTermDesktopApi } from '@fileterm/core'

// One outstanding frame at most. A callback confirms scheduling, not presentation by the GPU.
export function installLinuxRendererPulse(report: NonNullable<FileTermDesktopApi['reportRendererActivity']>) {
  let frame: number | undefined
  const pause = () => {
    if (frame !== undefined) window.cancelAnimationFrame(frame)
    frame = undefined
    report('hidden')
  }
  const tick = () => {
    if (document.hidden) return
    if (frame !== undefined) {
      report('frame-pending')
      return
    }
    report('pulse')
    frame = window.requestAnimationFrame(() => {
      frame = undefined
    })
  }
  const onVisibility = () => (document.hidden ? pause() : tick())
  document.addEventListener('visibilitychange', onVisibility)
  window.addEventListener('pagehide', pause)
  const timer = window.setInterval(tick, 2000)
  tick()
  return () => {
    window.clearInterval(timer)
    document.removeEventListener('visibilitychange', onVisibility)
    window.removeEventListener('pagehide', pause)
    pause()
  }
}
