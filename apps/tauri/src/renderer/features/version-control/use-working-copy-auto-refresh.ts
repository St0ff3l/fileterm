import { useEffect, useRef } from 'react'
import { nextAutoRefreshDelayMs } from './working-copy-sync'

export type AutoRefreshReason = 'poll' | 'focus' | 'activate'

const FOCUS_COOLDOWN_MS = 600

type Options = {
  enabled: boolean
  ready: boolean
  busy: boolean
  paused: boolean
  remote: boolean
  git: boolean
  onSync(reason: AutoRefreshReason): Promise<boolean>
}

export function useWorkingCopyAutoRefresh({ enabled, ready, busy, paused, remote, git, onSync }: Options) {
  const onSyncRef = useRef(onSync)
  const inFlightRef = useRef(false)
  const lastEndedAtRef = useRef(0)
  const lastDurationMsRef = useRef(0)
  const consecutiveFailuresRef = useRef(0)
  const wasEnabledRef = useRef(enabled)
  const timerRef = useRef<number | undefined>(undefined)

  useEffect(() => {
    onSyncRef.current = onSync
  }, [onSync])

  useEffect(() => {
    const clearTimer = () => {
      if (timerRef.current !== undefined) {
        window.clearTimeout(timerRef.current)
        timerRef.current = undefined
      }
    }

    const canRun = () => enabled && ready && !busy && !paused && !document.hidden
    let cancelled = false

    const scheduleNext = () => {
      if (cancelled) return
      clearTimer()
      if (!canRun()) return
      const delay = nextAutoRefreshDelayMs({
        remote,
        git,
        lastDurationMs: lastDurationMsRef.current,
        consecutiveFailures: consecutiveFailuresRef.current
      })
      timerRef.current = window.setTimeout(() => {
        timerRef.current = undefined
        void runSync('poll')
      }, delay)
    }

    const runSync = async (reason: AutoRefreshReason) => {
      if (cancelled || !canRun()) return
      if (inFlightRef.current) {
        scheduleNext()
        return
      }
      const now = performance.now()
      if ((reason === 'focus' || reason === 'activate') && lastEndedAtRef.current > 0) {
        if (now - lastEndedAtRef.current < FOCUS_COOLDOWN_MS) {
          scheduleNext()
          return
        }
      }
      clearTimer()
      inFlightRef.current = true
      const startedAt = performance.now()
      try {
        const applied = await onSyncRef.current(reason)
        if (applied) {
          lastDurationMsRef.current = performance.now() - startedAt
          consecutiveFailuresRef.current = 0
        }
      } catch {
        consecutiveFailuresRef.current += 1
      } finally {
        inFlightRef.current = false
        lastEndedAtRef.current = performance.now()
        scheduleNext()
      }
    }

    const justActivated = enabled && !wasEnabledRef.current
    wasEnabledRef.current = enabled

    if (!enabled || !ready) {
      clearTimer()
      return () => {
        cancelled = true
        clearTimer()
      }
    }

    const handleFocus = () => {
      if (canRun()) void runSync('focus')
    }
    const handleVisibilityChange = () => {
      if (!document.hidden && canRun()) {
        void runSync('focus')
      } else if (document.hidden) {
        clearTimer()
      }
    }

    window.addEventListener('focus', handleFocus)
    document.addEventListener('visibilitychange', handleVisibilityChange)

    if (justActivated && canRun()) {
      void runSync('activate')
    } else {
      scheduleNext()
    }

    return () => {
      cancelled = true
      clearTimer()
      window.removeEventListener('focus', handleFocus)
      document.removeEventListener('visibilitychange', handleVisibilityChange)
    }
  }, [enabled, ready, busy, paused, remote, git])
}
