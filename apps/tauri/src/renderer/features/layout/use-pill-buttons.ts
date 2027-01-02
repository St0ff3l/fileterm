import { DEFAULT_PILL_BUTTONS, type FileTermDesktopApi } from '@fileterm/core'
import { useCallback, useEffect, useRef, useState } from 'react'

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
  const [pillButtons, setValue] = useState(() =>
    typeof initialValue === 'boolean' ? initialValue : readDocumentPillButtons()
  )
  const hasInitialValue = typeof initialValue === 'boolean'
  const request = useRef(0)
  const revision = useRef(0)
  const setPillButtons = useCallback((value: boolean) => {
    request.current += 1
    setValue(value)
  }, [])

  useEffect(() => {
    if (typeof initialValue === 'boolean') {
      revision.current += 1
      setPillButtons(initialValue)
    }
  }, [initialValue, setPillButtons])

  useEffect(() => {
    applyButtonShapeAttribute(pillButtons)
  }, [pillButtons])

  useEffect(() => {
    if (!desktopApi) {
      return
    }
    let canceled = false
    const refresh = () => {
      const current = ++request.current
      const pending = desktopApi.getUiPreferences?.()
      if (!pending) return
      void pending
        .then((preferences) => {
          if (!canceled && current === request.current && typeof preferences.pillButtons === 'boolean')
            setValue(preferences.pillButtons)
        })
        .catch(() => {})
    }
    const unsubscribe = desktopApi.onUiPreferencesChanged?.(() => {
      revision.current += 1
      refresh()
    })
    if (!hasInitialValue) refresh()

    return () => {
      canceled = true
      unsubscribe?.()
    }
  }, [desktopApi, hasInitialValue])

  return [pillButtons, setPillButtons, revision] as const
}
