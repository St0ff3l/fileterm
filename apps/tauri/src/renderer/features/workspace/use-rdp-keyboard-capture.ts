import { useEffect, useRef, type RefObject } from 'react'
import { setRdpKeyboardCapture } from '../../../bridge/tauri-api'

// Make release from the old canvas reach the native hook before a new canvas claims it.
let pendingCapture = Promise.resolve()

export function useRdpKeyboardCapture({
  enabled,
  tabId,
  generation,
  canvas,
  mapWinToCtrl,
  releaseInput,
  onRelease,
  onError
}: {
  enabled: boolean
  tabId: string
  generation: number
  canvas: RefObject<HTMLCanvasElement | null>
  mapWinToCtrl: boolean
  releaseInput: () => void
  onRelease: (leaveExpandedView: boolean) => void
  onError: (error: unknown) => void
}) {
  const handlers = useRef({ releaseInput, onRelease, onError })
  handlers.current = { releaseInput, onRelease, onError }

  useEffect(() => {
    const element = canvas.current
    if (!enabled || !generation || !element) return
    let isCurrent = true
    let capturing = false
    let revision = 0

    function setCapture(next: boolean) {
      if (next === capturing) return
      capturing = next
      const request = ++revision
      if (next) handlers.current.releaseInput()
      pendingCapture = pendingCapture
        .then(() => {
          if (next && (!isCurrent || revision !== request)) return
          return setRdpKeyboardCapture(tabId, generation, next, mapWinToCtrl, (leaveExpandedView) => {
            if (isCurrent && revision === request) handlers.current.onRelease(leaveExpandedView)
          })
        })
        .catch((error: unknown) => {
          if (isCurrent && next && revision === request) handlers.current.onError(error)
        })
    }

    const focus = () => setCapture(document.activeElement === element && document.hasFocus())
    const blur = () => setCapture(false)
    element.addEventListener('focus', focus)
    element.addEventListener('blur', blur)
    window.addEventListener('focus', focus)
    window.addEventListener('blur', blur)
    focus()
    return () => {
      isCurrent = false
      blur()
      element.removeEventListener('focus', focus)
      element.removeEventListener('blur', blur)
      window.removeEventListener('focus', focus)
      window.removeEventListener('blur', blur)
    }
  }, [enabled, tabId, generation, canvas, mapWinToCtrl])
}
