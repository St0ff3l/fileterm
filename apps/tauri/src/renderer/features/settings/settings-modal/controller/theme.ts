import { use, useEffect, useRef } from 'react'
import { AppearanceContext } from '../../../../hooks/use-theme-mode'
import { resolveThemeModeForConfig } from '../../../../app/theme-appearance'
import {
  createDefaultThemeConfig,
  normalizeThemeConfig,
  type ImportedFont,
  type TerminalAnsiColorName,
  type ThemeConfig
} from '@fileterm/core'
import {
  deriveThemeVariant,
  getSavedThemeConfig,
  getThemeConfigFromTokenPreset,
  isIterm2ThemePresetId,
  normalizeSavedTheme,
  themeVariantForMode
} from '../../../../app/theme-config'
import { registerImportedFont, unregisterImportedFont } from '../../../../app/imported-fonts'
import { t } from '../../../../i18n'
import {
  THEME_PRESETS,
  createCustomThemeId,
  findMatchingThemePreset,
  findSavedThemeForConfig,
  sameThemeConfig,
  themeBaseIdForConfig,
  type ThemePresetVariant
} from '../constants'
import type { SettingsModalControllerOptions } from './types'
import type { SettingsModalState } from './state'

function withoutFontFamily(config: ThemeConfig, family: string): ThemeConfig {
  const fonts = config.theme.fonts
  if (fonts.ui !== family && fonts.code !== family) return config
  return {
    ...config,
    theme: {
      ...config.theme,
      fonts: { ...fonts, ui: fonts.ui === family ? null : fonts.ui, code: fonts.code === family ? null : fonts.code }
    }
  }
}

export function useThemeSettingsController({
  state,
  options
}: {
  state: SettingsModalState
  options: Pick<
    SettingsModalControllerOptions,
    'theme' | 'themeConfig' | 'customThemes' | 'onSetTheme' | 'onSetThemeConfig' | 'onSetCustomThemes'
  >
}) {
  const { theme, themeConfig, customThemes, onSetTheme, onSetThemeConfig, onSetCustomThemes } = options
  const latest = useRef({ themeConfig, customThemes, onSetThemeConfig, onSetCustomThemes })
  latest.current = { themeConfig, customThemes, onSetThemeConfig, onSetCustomThemes }
  const {
    desktopApi,
    importedFonts,
    setImportedFonts,
    isImportingFont,
    setIsImportingFont,
    fontImportError,
    setFontImportError,
    fontImportLoadError,
    fontToDelete,
    setFontToDelete,
    themeConfigMessage,
    setThemeConfigMessage,
    customThemeName,
    setCustomThemeName,
    editingCustomThemeId,
    setEditingCustomThemeId,
    showDeleteThemeConfirm,
    setShowDeleteThemeConfirm
  } = state

  const { followSystemTheme, setFollowSystemTheme } = use(AppearanceContext)
  const themeVariant = themeVariantForMode(theme)
  const normalizedThemeConfig = normalizeThemeConfig(themeConfig, themeVariant)
  const syncedPresetKeyRef = useRef<string | null>(null)
  const themeFeedbackEventIdRef = useRef(0)
  const presetSyncKey = `${themeConfig.codeThemeId}:${themeVariant}:${themeConfig.theme.overrides ? 'overridden' : 'base'}`
  const showThemeConfigFeedback = (text: string, kind: 'success' | 'error' | 'warning') => {
    setThemeConfigMessage({ id: ++themeFeedbackEventIdRef.current, text, kind })
  }

  useEffect(() => {
    if (syncedPresetKeyRef.current === presetSyncKey) return
    syncedPresetKeyRef.current = presetSyncKey
    if (!isIterm2ThemePresetId(themeConfig.codeThemeId) || themeConfig.theme.overrides) return
    const currentPreset = getThemeConfigFromTokenPreset(themeConfig.codeThemeId, themeVariant)
    currentPreset.theme.fonts = themeConfig.theme.fonts
    if (JSON.stringify(normalizeThemeConfig(themeConfig, themeVariant)) !== JSON.stringify(currentPreset)) {
      onSetThemeConfig(currentPreset)
    }
  }, [onSetThemeConfig, presetSyncKey, themeConfig, themeVariant])

  const setThemeConfigValue = (nextValue: ThemeConfig) => {
    onSetThemeConfig(
      normalizeThemeConfig(
        {
          ...nextValue,
          codeThemeId: 'custom',
          baseThemeId: themeBaseIdForConfig(nextValue)
        },
        themeVariant
      )
    )
    setThemeConfigMessage(null)
  }

  const updateThemeBody = (patch: Partial<ThemeConfig['theme']>) => {
    setThemeConfigValue({
      ...normalizedThemeConfig,
      theme: {
        ...normalizedThemeConfig.theme,
        ...patch
      }
    })
  }

  const updateThemeSemanticColors = (patch: Partial<ThemeConfig['theme']['semanticColors']>) => {
    updateThemeBody({
      semanticColors: {
        ...normalizedThemeConfig.theme.semanticColors,
        ...patch
      }
    })
  }

  const updateThemeFonts = (patch: Partial<ThemeConfig['theme']['fonts']>) => {
    onSetThemeConfig({
      ...normalizedThemeConfig,
      theme: { ...normalizedThemeConfig.theme, fonts: { ...normalizedThemeConfig.theme.fonts, ...patch } }
    })
    setThemeConfigMessage(null)
  }

  const importFont = async () => {
    if (!desktopApi || isImportingFont) return

    setIsImportingFont(true)
    setFontImportError(null)
    try {
      const font = await desktopApi.importFont()
      if (!font) return

      const dataUrl = await desktopApi.getImportedFontData(font.id)
      if (dataUrl) registerImportedFont(font, dataUrl)
      setImportedFonts((current) => [font, ...current.filter((item) => item.id !== font.id)])
    } catch (cause: unknown) {
      console.error('[FileTerm] 导入字体', cause)
      setFontImportError(t.themeFontImportFailed)
    } finally {
      setIsImportingFont(false)
    }
  }

  const handleDeleteFont = async (font: ImportedFont) => {
    if (!desktopApi) return
    try {
      const success = await desktopApi.deleteImportedFont(font.id)
      if (!success) {
        setFontImportError(t.themeFontDeleteFailed)
        return
      }
      unregisterImportedFont(font.id)
      setImportedFonts((current) => current.filter((item) => item.id !== font.id))
      setFontToDelete(null)
      let remaining: ImportedFont[]
      try {
        remaining = await desktopApi.listImportedFonts()
      } catch {
        setFontImportError(t.themeFontRefreshAfterDeleteFailed)
        return
      }
      setImportedFonts(remaining)
      if (!remaining.some((item) => item.family === font.family)) {
        const current = latest.current
        const config = withoutFontFamily(current.themeConfig, font.family)
        if (config !== current.themeConfig) current.onSetThemeConfig(config)
        let changed = false
        const saved = current.customThemes.map((item) => {
          const nextConfig = withoutFontFamily(item.config, font.family)
          const dark = item.variants?.dark && withoutFontFamily(item.variants.dark, font.family)
          const light = item.variants?.light && withoutFontFamily(item.variants.light, font.family)
          if (nextConfig === item.config && dark === item.variants?.dark && light === item.variants?.light) return item
          changed = true
          return {
            ...item,
            config: nextConfig,
            ...(item.variants && { variants: { ...item.variants, ...(dark && { dark }), ...(light && { light }) } })
          }
        })
        if (changed) current.onSetCustomThemes(saved)
      }
      setFontImportError(null)
    } catch (cause: unknown) {
      console.error('[FileTerm] 删除字体', cause)
      setFontImportError(t.themeFontDeleteFailed)
    }
  }

  const updateTerminalTheme = (patch: Partial<ThemeConfig['theme']['terminal']>) => {
    updateThemeBody({
      terminal: {
        ...themeConfig.theme.terminal,
        ...patch
      }
    })
  }

  const updateTerminalAnsiColor = (name: TerminalAnsiColorName, value: string) => {
    updateTerminalTheme({
      ansi: {
        ...themeConfig.theme.terminal.ansi,
        [name]: value
      }
    })
  }

  const updateTerminalSearchColors = (patch: Partial<ThemeConfig['theme']['terminal']['search']>) => {
    updateTerminalTheme({
      search: {
        ...themeConfig.theme.terminal.search,
        ...patch
      }
    })
  }

  const applyThemePreset = (presetId: string, variant: ThemePresetVariant = themeVariant, keepFonts = false) => {
    if (presetId === 'custom') {
      const nextThemeConfig = normalizeThemeConfig(
        {
          ...createDefaultThemeConfig(variant),
          codeThemeId: 'custom',
          baseThemeId: 'fileterm'
        },
        variant
      )
      onSetThemeConfig(nextThemeConfig)
      onSetTheme(resolveThemeModeForConfig(nextThemeConfig))
      setEditingCustomThemeId(null)
      setCustomThemeName('')
      showThemeConfigFeedback(t.themePresetApplied, 'success')
      return
    }

    if (presetId.startsWith('saved:')) {
      const savedId = presetId.slice('saved:'.length)
      const savedTheme = customThemes.find((candidate) => candidate.id === savedId)
      if (!savedTheme) return
      const nextThemeConfig = getSavedThemeConfig(savedTheme, variant)
      onSetThemeConfig(nextThemeConfig)
      onSetTheme(resolveThemeModeForConfig(nextThemeConfig))
      setEditingCustomThemeId(savedTheme.id)
      setCustomThemeName(savedTheme.name)
      showThemeConfigFeedback(t.themePresetApplied, 'success')
      return
    }

    const preset = THEME_PRESETS.find((candidate) => candidate.id === presetId)
    if (!preset) return
    const nextThemeConfig = normalizeThemeConfig(preset.getConfig(variant), variant)
    if (keepFonts) nextThemeConfig.theme.fonts = themeConfig.theme.fonts
    onSetThemeConfig(nextThemeConfig)
    onSetTheme(resolveThemeModeForConfig(nextThemeConfig))
    setEditingCustomThemeId(null)
    setCustomThemeName('')
    showThemeConfigFeedback(t.themePresetApplied, 'success')
  }

  const saveCustomTheme = () => {
    const name = customThemeName.trim()
    if (!name) {
      showThemeConfigFeedback(t.themeNameRequired, 'warning')
      return
    }

    const nextThemeConfig = normalizeThemeConfig(
      {
        ...themeConfig,
        codeThemeId: 'custom',
        baseThemeId: themeBaseIdForConfig(themeConfig)
      },
      themeVariant
    )
    const existingTheme = editingCustomThemeId
      ? customThemes.find((candidate) => candidate.id === editingCustomThemeId)
      : undefined
    const id = existingTheme?.id ?? createCustomThemeId()
    const normalizedExistingTheme = existingTheme ? normalizeSavedTheme(existingTheme) : null
    const variants = {
      dark: normalizedExistingTheme?.variants?.dark ?? deriveThemeVariant(nextThemeConfig, 'dark'),
      light: normalizedExistingTheme?.variants?.light ?? deriveThemeVariant(nextThemeConfig, 'light')
    }
    variants[themeVariant] = nextThemeConfig
    variants.dark.theme.fonts = { ...nextThemeConfig.theme.fonts }
    variants.light.theme.fonts = { ...nextThemeConfig.theme.fonts }
    const nextCustomThemes = [
      ...customThemes.filter((candidate) => candidate.id !== id),
      { id, name, config: nextThemeConfig, variants }
    ]

    onSetCustomThemes(nextCustomThemes)
    onSetThemeConfig(nextThemeConfig)
    onSetTheme(resolveThemeModeForConfig(nextThemeConfig))
    setEditingCustomThemeId(id)
    setCustomThemeName(name)
    showThemeConfigFeedback(existingTheme ? t.themeUpdated : t.themeSaved, 'success')
  }

  const deleteCustomTheme = () => {
    if (!selectedSavedTheme) return
    const idToDelete = selectedSavedTheme.id
    const nextCustomThemes = customThemes.filter((candidate) => candidate.id !== idToDelete)
    onSetCustomThemes(nextCustomThemes)
    setEditingCustomThemeId(null)
    setCustomThemeName('')
    applyThemePreset('fileterm')
    showThemeConfigFeedback(t.themeDeleted, 'success')
    setShowDeleteThemeConfirm(false)
  }

  const switchThemeVariant = (nextVariant: ThemePresetVariant | 'system') => {
    setFollowSystemTheme(nextVariant === 'system')
    if (nextVariant === 'system') return
    if (themeVariant === nextVariant && themeConfig.variant === nextVariant) {
      // Pin the currently displayed variant even when it matches the OS.
      if (followSystemTheme) onSetThemeConfig(themeConfig)
      return
    }

    const matchingPreset = findMatchingThemePreset(themeConfig)
    if (matchingPreset) {
      applyThemePreset(matchingPreset.id, nextVariant, true)
      return
    }

    const isCodexTheme = themeConfig.codeThemeId === 'codex' || themeConfig.codeThemeId.startsWith('codex-')
    const isFileTermTheme =
      themeConfig.codeThemeId === 'fileterm' ||
      themeConfig.codeThemeId === 'fileterm-dark' ||
      themeConfig.codeThemeId === 'fileterm-light'
    if (isCodexTheme) {
      applyThemePreset('codex', nextVariant)
      return
    }
    if (isFileTermTheme) {
      applyThemePreset('fileterm', nextVariant)
      return
    }

    const savedTheme =
      (editingCustomThemeId ? customThemes.find((candidate) => candidate.id === editingCustomThemeId) : undefined) ??
      findSavedThemeForConfig(customThemes, themeConfig)
    if (savedTheme) {
      const currentSavedVariant = getSavedThemeConfig(savedTheme, themeVariant)
      const nextThemeConfig = sameThemeConfig(currentSavedVariant, themeConfig)
        ? getSavedThemeConfig(savedTheme, nextVariant)
        : deriveThemeVariant(themeConfig, nextVariant)
      onSetTheme(resolveThemeModeForConfig(nextThemeConfig))
      onSetThemeConfig(nextThemeConfig)
      return
    }

    const nextThemeConfig = deriveThemeVariant(themeConfig, nextVariant)
    onSetTheme(resolveThemeModeForConfig(nextThemeConfig))
    onSetThemeConfig(nextThemeConfig)
  }

  const selectedThemePreset = findMatchingThemePreset(themeConfig)
  const matchingSavedTheme = findSavedThemeForConfig(customThemes, themeConfig)
  const editingSavedTheme = editingCustomThemeId
    ? customThemes.find((candidate) => candidate.id === editingCustomThemeId)
    : undefined
  const selectedSavedTheme = editingSavedTheme ?? matchingSavedTheme
  const themePresetValue = selectedSavedTheme ? `saved:${selectedSavedTheme.id}` : (selectedThemePreset?.id ?? 'custom')
  const themePresetLabel = selectedSavedTheme
    ? selectedSavedTheme.name
    : selectedThemePreset
      ? t[selectedThemePreset.labelKey]
      : t.themePresetCustom
  const themePresetCode = selectedSavedTheme || !selectedThemePreset ? 'custom' : selectedThemePreset.id

  useEffect(() => {
    if (!editingCustomThemeId && matchingSavedTheme) {
      setEditingCustomThemeId(matchingSavedTheme.id)
      setCustomThemeName(matchingSavedTheme.name)
    }
  }, [editingCustomThemeId, matchingSavedTheme])

  return {
    importedFonts,
    isImportingFont,
    importFont,
    fontToDelete,
    setFontToDelete,
    handleDeleteFont,
    fontImportError,
    fontImportLoadError,
    themeConfig,
    themeVariant,
    followSystemTheme,
    normalizedThemeConfig,
    onSetTheme,
    customThemes,
    themeConfigMessage,
    themePresetValue,
    themePresetLabel,
    themePresetCode,
    applyThemePreset,
    switchThemeVariant,
    customThemeName,
    setCustomThemeName,
    saveCustomTheme,
    selectedSavedTheme,
    editingSavedTheme,
    showDeleteThemeConfirm,
    setShowDeleteThemeConfirm,
    deleteCustomTheme,
    updateThemeBody,
    updateThemeSemanticColors,
    updateThemeFonts,
    updateTerminalTheme,
    updateTerminalAnsiColor,
    updateTerminalSearchColors
  }
}
