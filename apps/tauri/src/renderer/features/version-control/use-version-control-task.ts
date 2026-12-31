import { useCallback, useEffect, useRef, useState } from 'react'
import { localizeConnectionErrorText } from '../../i18n'

const BUSY_INDICATOR_DELAY_MS = 150

export function useVersionControlTask() {
  const [busy, setBusy] = useState(false)
  const [showBusy, setShowBusy] = useState(false)
  const [error, setError] = useState('')
  const [notice, setNotice] = useState('')
  const pending = useRef(false)
  const busyTimer = useRef<number | undefined>(undefined)

  useEffect(() => {
    return () => {
      if (busyTimer.current !== undefined) {
        window.clearTimeout(busyTimer.current)
        busyTimer.current = undefined
      }
    }
  }, [])

  const run = useCallback(async (operation: () => Promise<void>) => {
    if (pending.current) return
    pending.current = true
    setBusy(true)
    setError('')
    setNotice('')
    busyTimer.current = window.setTimeout(() => {
      if (pending.current) setShowBusy(true)
    }, BUSY_INDICATOR_DELAY_MS)
    try {
      await operation()
    } catch (cause) {
      setError(
        localizeConnectionErrorText(
          cause instanceof Error ? cause.message : String(cause).replace(/^command error: /, '')
        )
      )
    } finally {
      if (busyTimer.current !== undefined) {
        window.clearTimeout(busyTimer.current)
        busyTimer.current = undefined
      }
      pending.current = false
      setBusy(false)
      setShowBusy(false)
    }
  }, [])

  return { busy, showBusy, error, setError, notice, setNotice, run }
}
