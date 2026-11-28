import { DEFAULT_PILL_BUTTONS, type FileTermDesktopApi } from '@fileterm/core'
import { useEffect, useState } from 'react'

export function normalizePillButtons(value: boolean | null | undefined): boolean {
  return typeof value === 'boolean' ? value : DEFAULT_PILL_BUTTONS
}

export function applyButtonShapeAttribute(pillButtons: boolean): void {
  if (typeof document === 'undefined') {
    return
  }
  document.documentElement.dataset.buttonShape = pillButtons ? 'pill' : 'classic'
}

export function usePillButtons(desktopApi: FileTermDesktopApi | undefined, initialValue?: boolean) {
  const [pillButtons, setPillButtons] = useState(() => normalizePillButtons(initialValue))

  useEffect(() => {
    applyButtonShapeAttribute(pillButtons)
  }, [pillButtons])

  useEffect(() => {
    if (!desktopApi) {
      return
    }
    let canceled = false

    desktopApi
      .getUiPreferences?.()
      .then((preferences) => {
        if (!canceled) {
          setPillButtons(normalizePillButtons(preferences.pillButtons))
        }
      })
      .catch(() => {})

    const unsubscribe = desktopApi.onUiPreferencesChanged?.((preferences) => {
      if (!canceled) {
        setPillButtons(normalizePillButtons(preferences.pillButtons))
      }
    })

    return () => {
      canceled = true
      unsubscribe?.()
    }
  }, [desktopApi])

  return [pillButtons, setPillButtons] as const
}
