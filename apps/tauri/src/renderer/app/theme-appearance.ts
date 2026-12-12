import type { SavedTheme, ThemeConfig, ThemeMode, ThemeVariant } from '@fileterm/core'
import { deriveThemeVariant, getSavedThemeConfig } from './theme-variant'
import { findMatchingThemePreset, findSavedThemeForConfig, themeBaseIdForConfig } from './theme-presets'

const darkScheme = '(prefers-color-scheme: dark)'

export function systemThemeVariant(): ThemeVariant {
  return window.matchMedia(darkScheme).matches ? 'dark' : 'light'
}

export function subscribeToSystemTheme(notify: () => void) {
  const media = window.matchMedia(darkScheme)
  media.addEventListener('change', notify)
  return () => media.removeEventListener('change', notify)
}

export function resolveThemeModeForConfig(config: ThemeConfig): ThemeMode {
  return `${themeBaseIdForConfig(config)}-${config.variant}`
}

export function resolveAppearance(mode: ThemeMode, config: ThemeConfig, saved: SavedTheme[], variant?: ThemeVariant) {
  if (!variant) return { themeMode: mode, themeConfig: config }
  let themeConfig = config
  if (variant !== config.variant) {
    const preset = findMatchingThemePreset(config)
    if (preset) {
      themeConfig = preset.getConfig(variant)
      themeConfig.theme.fonts = config.theme.fonts
    } else {
      const match = findSavedThemeForConfig(saved, config)
      themeConfig = match ? getSavedThemeConfig(match, variant) : deriveThemeVariant(config, variant)
    }
  }
  return { themeMode: resolveThemeModeForConfig(themeConfig), themeConfig }
}
