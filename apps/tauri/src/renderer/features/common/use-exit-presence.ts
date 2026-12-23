import { useEffect, useState } from 'react'
import { motionDurationMs } from './motion-duration'

/** Keep only the closing surface mounted; reopening cancels its removal. */
export function useExitPresence(open: boolean) {
  const [present, setPresent] = useState(open)
  useEffect(() => {
    if (open) {
      setPresent(true)
      return
    }
    const duration = motionDurationMs(getComputedStyle(document.documentElement), '--duration-exit', 150)
    const timer = window.setTimeout(() => setPresent(false), duration)
    return () => window.clearTimeout(timer)
  }, [open])
  return open || present
}
