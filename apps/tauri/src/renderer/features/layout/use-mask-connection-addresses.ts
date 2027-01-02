import { useCallback, useEffect, useRef, useState } from 'react'
import { DEFAULT_MASK_CONNECTION_ADDRESSES, type FileTermDesktopApi } from '@fileterm/core'

function normalizeMaskConnectionAddresses(value: unknown): boolean {
  return typeof value === 'boolean' ? value : DEFAULT_MASK_CONNECTION_ADDRESSES
}

/**
 * Whether the connection summary obscures its private IP and access address,
 * kept current from preference events. Only the settings page writes it; the
 * setter is for its optimistic updates.
 */
export function useMaskConnectionAddresses(
  desktopApi: FileTermDesktopApi | undefined,
  initialValue?: boolean
): readonly [boolean, (nextValue: boolean) => void] {
  const [maskConnectionAddresses, setValue] = useState(() => normalizeMaskConnectionAddresses(initialValue))
  const hasInitialValue = initialValue !== undefined
  const request = useRef(0)
  const setMaskConnectionAddresses = useCallback((value: boolean) => {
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
          if (!canceled && current === request.current)
            setValue(normalizeMaskConnectionAddresses(preferences.maskConnectionAddresses))
        })
        .catch(() => {})
    }
    const unsubscribe = desktopApi.onUiPreferencesChanged((preferences) => {
      if (canceled) return
      if (preferences.maskConnectionAddresses === true) setValue(true)
      refresh()
    })
    if (!hasInitialValue) refresh()

    return () => {
      canceled = true
      unsubscribe()
    }
  }, [desktopApi, hasInitialValue])

  return [maskConnectionAddresses, setMaskConnectionAddresses] as const
}
