import { createContext, useEffect, useMemo, useSyncExternalStore } from 'react'
import type { SavedTheme, ThemeConfig } from '@fileterm/core'
import { resolveAppearance, subscribeToSystemTheme, systemThemeVariant } from '../app/theme-appearance'
import { applyThemeVariables, clearThemeVariables, type ThemeMode } from '../app/theme-config'

export type { ThemeMode } from '../app/theme-config'

export const AppearanceContext = createContext({
  followSystemTheme: false,
  setFollowSystemTheme: (_follow: boolean) => {}
})

const noSubscription = () => () => {}
const fixedAppearance = () => undefined

export function useResolvedTheme(mode: ThemeMode, config: ThemeConfig, saved: SavedTheme[], follow: boolean) {
  const variant = useSyncExternalStore(
    follow ? subscribeToSystemTheme : noSubscription,
    follow ? systemThemeVariant : fixedAppearance
  )
  return useMemo(() => resolveAppearance(mode, config, saved, variant), [mode, config, saved, variant])
}

export function useThemeMode(themeName: ThemeMode = 'fileterm-dark', themeConfig?: ThemeConfig) {
  useEffect(() => {
    applyThemeVariables(themeName, themeConfig)
    return () => {
      clearThemeVariables()
      document.documentElement.style.removeProperty('color-scheme')
    }
  }, [themeConfig, themeName])
}
