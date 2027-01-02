import { useEffect, useRef, useState } from 'react'
import type { FileTermDesktopApi, UiPreferences } from '@fileterm/core'
import {
  changedSyncedUiPreferences,
  syncedUiPreferencesFrom,
  type SyncedUiPreferences
} from './workspace-ipc-sync-utils'

export function useSyncedUiPreferences({
  desktopApi,
  initialPreferences,
  current,
  apply,
  onError
}: {
  desktopApi?: FileTermDesktopApi
  initialPreferences?: UiPreferences
  current: SyncedUiPreferences
  apply(preferences: UiPreferences): void
  onError(scope: string, error: unknown): void
}) {
  const [ready, setReady] = useState(false)
  const initialized = useRef(false)
  const currentRef = useRef(current)
  const applyRef = useRef(apply)
  const errorRef = useRef(onError)
  currentRef.current = current
  applyRef.current = apply
  errorRef.current = onError
  const baseline = useRef(initialPreferences ? syncedUiPreferencesFrom(initialPreferences) : current)
  const lifecycle = useRef(0)
  const readVersion = useRef(0)
  const pending = useRef(0)
  const writes = useRef<Promise<void>>(Promise.resolve())
  const refreshRef = useRef<() => void>(() => {})

  useEffect(() => {
    const generation = ++lifecycle.current
    setReady(false)
    initialized.current = false
    if (!desktopApi) return
    let active = true
    pending.current = 0
    writes.current = Promise.resolve()
    const refresh = () => {
      if (pending.current) return
      const request = ++readVersion.current
      void desktopApi
        .getUiPreferences()
        .then((preferences) => {
          if (!active || request !== readVersion.current || pending.current) return
          const local = changedSyncedUiPreferences(baseline.current, currentRef.current)
          const merged: UiPreferences = {
            ...preferences,
            ...local,
            connectionDefaults: { ...preferences.connectionDefaults, ...local.connectionDefaults }
          }
          baseline.current = syncedUiPreferencesFrom(preferences)
          applyRef.current(merged)
          initialized.current = true
          setReady(true)
        })
        .catch((error: unknown) => {
          if (active && request === readVersion.current) errorRef.current('读取界面偏好', error)
        })
    }
    refreshRef.current = refresh
    const unsubscribe = desktopApi.onUiPreferencesChanged(refresh)
    refresh()
    return () => {
      active = false
      if (lifecycle.current === generation) lifecycle.current += 1
      refreshRef.current = () => {}
      unsubscribe()
    }
  }, [desktopApi])

  useEffect(() => {
    if (!desktopApi || !ready || !initialized.current) return
    const patch = changedSyncedUiPreferences(baseline.current, current)
    if (!Object.keys(patch).length) return
    baseline.current = current
    readVersion.current += 1
    pending.current += 1
    const generation = lifecycle.current
    writes.current = writes.current.then(async () => {
      try {
        await desktopApi.setUiPreferences(patch)
      } catch (error: unknown) {
        if (generation === lifecycle.current) errorRef.current('同步界面偏好', error)
      } finally {
        if (generation === lifecycle.current) {
          pending.current -= 1
          if (!pending.current) refreshRef.current()
        }
      }
    })
  }, [desktopApi, ready, current])
}
