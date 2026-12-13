import {
  createCodexThemeConfig,
  createDefaultThemeConfig,
  normalizeThemeConfig,
  type SavedTheme,
  type ThemeConfig
} from '@fileterm/core'
import { getSavedThemeConfig, getThemeConfigFromTokenPreset, type Iterm2ThemePresetId } from './theme-config'
import type { LocaleMessages } from '../i18n'

const ITERM2_THEME_PRESETS: Array<{ id: Iterm2ThemePresetId; labelKey: keyof LocaleMessages }> = [
  { id: 'iterm2-dracula', labelKey: 'themePresetDracula' },
  { id: 'iterm2-nord', labelKey: 'themePresetNord' },
  { id: 'iterm2-gruvbox', labelKey: 'themePresetGruvbox' },
  { id: 'iterm2-catppuccin', labelKey: 'themePresetCatppuccin' },
  { id: 'iterm2-solarized', labelKey: 'themePresetSolarized' },
  { id: 'iterm2-tokyonight', labelKey: 'themePresetTokyoNight' }
]

export type ThemePresetFamily = 'fileterm' | 'codex' | Iterm2ThemePresetId
export type ThemePresetVariant = ThemeConfig['variant']

export const THEME_PRESETS: Array<{
  id: ThemePresetFamily
  labelKey: keyof LocaleMessages
  getConfig: (variant: ThemePresetVariant) => ThemeConfig
}> = [
  {
    id: 'fileterm',
    labelKey: 'themePresetFileTerm',
    getConfig: (variant) => createDefaultThemeConfig(variant)
  },
  {
    id: 'codex',
    labelKey: 'themePresetCodex',
    getConfig: (variant) => createCodexThemeConfig(variant)
  },
  ...ITERM2_THEME_PRESETS.map((preset) => ({
    ...preset,
    getConfig: (variant: ThemePresetVariant) => getThemeConfigFromTokenPreset(preset.id, variant)
  }))
]

export function findMatchingThemePreset(themeConfig: ThemeConfig): (typeof THEME_PRESETS)[number] | undefined {
  if (!themeConfig) return undefined
  const normalizedTheme = normalizeThemeConfig(themeConfig, themeConfig.variant ?? 'dark')
  return THEME_PRESETS.find((preset) => {
    const matchesId =
      preset.id === 'fileterm'
        ? normalizedTheme.codeThemeId === 'fileterm' ||
          normalizedTheme.codeThemeId === 'fileterm-dark' ||
          normalizedTheme.codeThemeId === 'fileterm-light'
        : preset.id === 'codex'
          ? normalizedTheme.codeThemeId === 'codex' ||
            normalizedTheme.codeThemeId === 'codex-dark' ||
            normalizedTheme.codeThemeId === 'codex-light'
          : normalizedTheme.codeThemeId === preset.id
    // Preset identity is authoritative. User edits and saved/imported custom
    // themes are assigned `custom`, while legacy FileTerm/Codex color tokens
    // can legitimately differ from the current renderer defaults.
    return matchesId
  })
}

export function sameThemeConfig(left: ThemeConfig, right: ThemeConfig) {
  return JSON.stringify(left) === JSON.stringify(right)
}

export function findSavedThemeForConfig(savedThemes: SavedTheme[], themeConfig: ThemeConfig) {
  if (!themeConfig) return undefined
  const normalizedTheme = normalizeThemeConfig(themeConfig, themeConfig.variant ?? 'dark')
  return savedThemes.find((candidate) =>
    sameThemeConfig(getSavedThemeConfig(candidate, normalizedTheme.variant), normalizedTheme)
  )
}

export function themeBaseIdForConfig(themeConfig: ThemeConfig): 'fileterm' | 'codex' {
  if (themeConfig.baseThemeId) return themeConfig.baseThemeId
  return themeConfig.codeThemeId === 'codex' || themeConfig.codeThemeId.startsWith('codex-') ? 'codex' : 'fileterm'
}
