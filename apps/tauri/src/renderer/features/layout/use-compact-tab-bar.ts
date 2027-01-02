import { useCallback, useEffect, useRef, useState } from 'react'
import { DEFAULT_COMPACT_TAB_BAR, type FileTermDesktopApi } from '@fileterm/core'

function normalizeCompactTabBar(value: unknown): boolean {
  return typeof value === 'boolean' ? value : DEFAULT_COMPACT_TAB_BAR
}

/**
 * Whether the top tab bar uses the compact height, kept current from
 * preference events. Only the settings page writes it; the setter is for its
 * optimistic updates.
 */
export function useCompactTabBar(desktopApi: FileTermDesktopApi | undefined, initialValue?: boolean) {
  const [compactTabBar, setValue] = useState(() => normalizeCompactTabBar(initialValue))
  const hasInitialValue = initialValue !== undefined
  const request = useRef(0)
  const revision = useRef(0)
  const setCompactTabBar = useCallback((value: boolean) => {
    request.current += 1
    setValue(value)
  }, [])

  useEffect(() => {
    if (!desktopApi) {
      return
    }

    let canceled = false
    const refresh = () => {
      const current = ++request.current
      void desktopApi
        .getUiPreferences()
        .then((preferences) => {
          if (!canceled && current === request.current) setValue(normalizeCompactTabBar(preferences.compactTabBar))
        })
        .catch(() => {})
    }
    const unsubscribe = desktopApi.onUiPreferencesChanged(() => {
      revision.current += 1
      refresh()
    })
    if (!hasInitialValue) refresh()

    return () => {
      canceled = true
      unsubscribe()
    }
  }, [desktopApi, hasInitialValue])

  return [compactTabBar, setCompactTabBar, revision] as const
}
