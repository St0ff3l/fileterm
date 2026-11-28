import { DEFAULT_PILL_BUTTONS, type FileTermDesktopApi } from '@fileterm/core'
import { useEffect, useState } from 'react'

export function normalizePillButtons(value: boolean | null | undefined): boolean {
  return typeof value === 'boolean' ? value : DEFAULT_PILL_BUTTONS
}

function readDocumentPillButtons(): boolean {
  if (typeof document === 'undefined') {
    return DEFAULT_PILL_BUTTONS
  }
  const shape = document.documentElement.dataset.buttonShape
  if (shape === 'pill') return true
  if (shape === 'classic') return false
  return DEFAULT_PILL_BUTTONS
}

export function applyButtonShapeAttribute(pillButtons: boolean): void {
  if (typeof document === 'undefined') {
    return
  }
  document.documentElement.dataset.buttonShape = pillButtons ? 'pill' : 'classic'
}

export function usePillButtons(desktopApi: FileTermDesktopApi | undefined, initialValue?: boolean) {
  const [pillButtons, setPillButtons] = useState(() =>
    typeof initialValue === 'boolean' ? initialValue : readDocumentPillButtons()
  )
  const hasInitialValue = typeof initialValue === 'boolean'

  useEffect(() => {
    if (typeof initialValue === 'boolean') {
      setPillButtons(initialValue)
    }
  }, [initialValue])

  useEffect(() => {
    applyButtonShapeAttribute(pillButtons)
  }, [pillButtons])

  useEffect(() => {
    if (!desktopApi) {
      return
    }
    let canceled = false

    if (!hasInitialValue) {
      desktopApi
        .getUiPreferences?.()
        .then((preferences) => {
          if (!canceled && typeof preferences?.pillButtons === 'boolean') {
            setPillButtons(preferences.pillButtons)
          }
        })
        .catch(() => {})
    }

    const unsubscribe = desktopApi.onUiPreferencesChanged?.((preferences) => {
      if (!canceled && typeof preferences?.pillButtons === 'boolean') {
        setPillButtons(preferences.pillButtons)
      }
    })

    return () => {
      canceled = true
      unsubscribe?.()
    }
  }, [desktopApi, hasInitialValue])

  return [pillButtons, setPillButtons] as const
}
