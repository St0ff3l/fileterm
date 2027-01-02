import { Input } from '../../../../components/common/input/input'
import { AlignedLabel } from '../../../../components/common/icon-label/icon-label'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import { SYSTEM_UI_FONT } from '../../../../app/font-stacks'
import { getThemeControlSurfaces } from '../../../../app/theme-config'
import './interface-font-settings.css'
import './interface-settings-panel.css'
import type { Dispatch, SetStateAction } from 'react'
import type { FileTermDesktopApi, ImportedFont, SavedTheme, TerminalAnsiColorName, ThemeConfig } from '@fileterm/core'
import { AppIcon } from '../../../common/app-icon'
import { ConfirmActionDialog } from '../../../common/confirm-action-dialog'
import { DropdownSelect } from '../../../common/dropdown-select'
import { StableButtonContent } from '../../../common/stable-button-content'
import { type LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
import { SettingsDisclosureSummary } from '../settings-disclosure-summary'
import { useSystemFontAvailability } from '../../../../app/use-system-font-availability'
import { AppIconPicker } from './app-icon-picker'
import { InterfaceDisplaySettingsSections } from './interface-display-settings'
import {
  ANSI_COLOR_LABELS,
  ANSI_COLOR_NAMES,
  THEME_PRESETS,
  ThemeColorField,
  type ThemePresetVariant
} from '../constants'

type InterfaceSettingsPanelContext = {
  t: LocaleMessages
  desktopApi: FileTermDesktopApi | undefined
  themeConfig: ThemeConfig
  followSystemTheme: boolean
  themeVariant: ThemePresetVariant
  normalizedThemeConfig: ThemeConfig
  customThemes: SavedTheme[]
  themeConfigMessage: { id: number; text: string; kind: 'success' | 'error' | 'warning' } | null
  themePresetValue: string
  themePresetLabel: string
  themePresetCode: string
  applyThemePreset(presetId: string, variant?: ThemePresetVariant): void
  switchThemeVariant(nextVariant: ThemePresetVariant | 'system'): void
  customThemeName: string
  setCustomThemeName: Dispatch<SetStateAction<string>>
  saveCustomTheme(): void
  selectedSavedTheme: SavedTheme | undefined
  editingSavedTheme: SavedTheme | undefined
  showDeleteThemeConfirm: boolean
  setShowDeleteThemeConfirm: Dispatch<SetStateAction<boolean>>
  deleteCustomTheme(): void
  importedFonts: ImportedFont[]
  isImportingFont: boolean
  importFont(): Promise<void>
  fontToDelete: ImportedFont | null
  setFontToDelete: Dispatch<SetStateAction<ImportedFont | null>>
  handleDeleteFont(font: ImportedFont): Promise<void>
  fontImportError: string | null
  fontImportLoadError: string | null
  updateThemeBody(patch: Partial<ThemeConfig['theme']>): void
  updateThemeSemanticColors(patch: Partial<ThemeConfig['theme']['semanticColors']>): void
  updateThemeFonts(patch: Partial<ThemeConfig['theme']['fonts']>): void
  updateTerminalTheme(patch: Partial<ThemeConfig['theme']['terminal']>): void
  updateTerminalAnsiColor(name: TerminalAnsiColorName, value: string): void
  updateTerminalSearchColors(patch: Partial<ThemeConfig['theme']['terminal']['search']>): void
}

function ThemePreview({ variant }: { variant: ThemePresetVariant }) {
  return (
    <span className={`theme-card-preview ${variant}`}>
      <span className="preview-header">
        <span className="dot dot-close" />
        <span className="dot dot-min" />
        <span className="dot dot-max" />
      </span>
      <span className="preview-body">
        <span className="preview-sidebar" />
        <span className="preview-content" />
      </span>
    </span>
  )
}

export function InterfaceSettingsPanel() {
  const systemFonts = useSystemFontAvailability()
  const {
    t,
    desktopApi,
    themeConfig,
    followSystemTheme,
    themeVariant,
    normalizedThemeConfig,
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
    importedFonts,
    isImportingFont,
    importFont,
    fontToDelete,
    setFontToDelete,
    handleDeleteFont,
    fontImportError,
    fontImportLoadError,
    updateThemeBody,
    updateThemeSemanticColors,
    updateThemeFonts,
    updateTerminalTheme,
    updateTerminalAnsiColor,
    updateTerminalSearchColors
  } = useSettingsModalContext<InterfaceSettingsPanelContext>()
  const platform = desktopApi?.platform
  const isMac = platform === 'darwin'
  const uiFont = themeConfig.theme.fonts.ui ?? ''
  const showSystemFont = platform === 'win32' || platform === 'linux' || uiFont === SYSTEM_UI_FONT
  const importedFontFamilies = Array.from(new Set(importedFonts.map((font) => font.family)))

  return (
    <div className="settings-panel">
      <section className="settings-section appearance-settings">
        <h3>{t.appearanceTheme}</h3>
        <div aria-label={t.themeSelection} className="theme-options-grid" role="group">
          {(
            [
              ['system', t.themeSystem],
              ['light', t.themeLight],
              ['dark', t.themeDark]
            ] as const
          ).map(([mode, label]) => {
            const selected = (followSystemTheme ? 'system' : themeVariant) === mode
            return (
              <button
                key={mode}
                aria-pressed={selected}
                className={`theme-card ${mode} ${selected ? 'active' : ''}`}
                onClick={() => switchThemeVariant(mode)}
                type="button"
              >
                <span className="theme-preview-stack" aria-hidden="true">
                  {mode !== 'dark' && <ThemePreview variant="light" />}
                  {mode !== 'light' && <ThemePreview variant="dark" />}
                </span>
                <span className="theme-card-label">{label}</span>
              </button>
            )
          })}
        </div>
        <AppIconPicker />
      </section>

      <section className="settings-section theme-config-section">
        <div className="theme-config-heading">
          <div>
            <h3>{t.themeCustomization}</h3>
            <p className="settings-tools-hint">{t.themeCustomizationHint}</p>
          </div>
        </div>

        <div className="theme-config-toolbar">
          <div className="theme-config-preset-control">
            <span className="theme-config-label">{t.themePreset}</span>
            <DropdownSelect
              diagnosticControl="theme"
              ariaLabel={t.themePreset}
              className="theme-config-select"
              onChange={(preset) => {
                window.fileterm?.reportRendererActivity?.('theme-apply')
                applyThemePreset(preset)
              }}
              options={[
                ...THEME_PRESETS.map((preset) => ({ value: preset.id, label: t[preset.labelKey] })),
                ...customThemes.map((savedTheme) => ({
                  value: `saved:${savedTheme.id}`,
                  label: savedTheme.name
                })),
                { value: 'custom', label: t.themePresetCustom }
              ]}
              value={themePresetValue}
            />
          </div>
          <div className="theme-config-name-control">
            <span className="theme-config-label">{t.themeCustomName}</span>
            <Input
              sizeVariant="embedded"
              aria-label={t.themeCustomName}
              className="theme-config-name-input"
              maxLength={128}
              onChange={(event) => setCustomThemeName(event.target.value)}
              placeholder={t.themeCustomNamePlaceholder}
              value={customThemeName}
            />
          </div>
          <div className="theme-config-actions-control">
            <FeedbackBubble
              eventId={themeConfigMessage?.id}
              message={themeConfigMessage?.text}
              sourceKey="settings.theme"
              tone={themeConfigMessage?.kind}
            />
            <button
              className="primary-button compact theme-config-save-button stable-icon-action"
              onClick={saveCustomTheme}
              type="button"
            >
              <StableButtonContent
                icon={<AppIcon name={editingSavedTheme ? 'check' : 'edit'} size={14} />}
                label={editingSavedTheme ? t.themeUpdate : t.themeSave}
                reserveLabel={editingSavedTheme ? t.themeSave : t.themeUpdate}
              />
            </button>
            {selectedSavedTheme ? (
              <button
                className="theme-config-danger-button"
                onClick={() => setShowDeleteThemeConfirm(true)}
                type="button"
              >
                <AppIcon name="trash" size={14} />
                <AlignedLabel alignTo="button">{t.themeDelete}</AlignedLabel>
              </button>
            ) : null}
          </div>
          <div
            className="theme-config-preview"
            style={{
              backgroundColor: themeConfig.theme.surface,
              borderColor: 'var(--border-light)',
              color: themeConfig.theme.ink
            }}
          >
            <div className="theme-config-preview-title">
              <span style={{ color: themeConfig.theme.accent }}>●</span>
              <span>{themePresetLabel}</span>
            </div>
            <code className="theme-config-preview-code">
              <span style={{ color: themeConfig.theme.semanticColors.keyword }}>const</span>{' '}
              <span style={{ color: themeConfig.theme.semanticColors.skill }}>theme</span>
              {' = '}
              <span style={{ color: themeConfig.theme.accent }}>{themePresetCode}</span>
            </code>
          </div>
        </div>

        <details className="theme-color-disclosure">
          <SettingsDisclosureSummary className="theme-color-disclosure-trigger">{t.advanced}</SettingsDisclosureSummary>
          <div className="theme-color-disclosure-body">
            <div className="theme-config-color-groups">
              <section className="theme-config-color-group">
                <div className="theme-config-section-heading">
                  <h4>{t.themeBaseColors}</h4>
                  <span>{t.themeBaseColorsHint}</span>
                </div>
                <div className="theme-config-fields">
                  <ThemeColorField
                    label={t.themePrimaryColor}
                    onChange={(value) => updateThemeBody({ accent: value })}
                    value={normalizedThemeConfig.theme.accent}
                  />
                  <ThemeColorField
                    label={t.themeSecondaryColor}
                    onChange={(value) => updateThemeSemanticColors({ secondary: value })}
                    value={normalizedThemeConfig.theme.semanticColors.secondary}
                  />
                  <ThemeColorField
                    label={t.themeSurfaceColor}
                    onChange={(value) => updateThemeBody({ surface: value })}
                    value={normalizedThemeConfig.theme.surface}
                  />
                  <ThemeColorField
                    label={t.themeSurfaceSecondaryColor}
                    onChange={(value) => updateThemeBody({ surfaceSecondary: value })}
                    value={normalizedThemeConfig.theme.surfaceSecondary}
                  />
                  <ThemeColorField
                    label={t.themeSurfaceSidebarColor}
                    onChange={(value) => updateThemeBody({ surfaceSidebar: value })}
                    value={getThemeControlSurfaces(normalizedThemeConfig).sidebar}
                  />
                  <ThemeColorField
                    label={t.themeSurfaceInputColor}
                    onChange={(value) => updateThemeBody({ surfaceInput: value })}
                    value={getThemeControlSurfaces(normalizedThemeConfig).input}
                  />
                  <ThemeColorField
                    label={t.themeSurfaceContextMenuColor}
                    onChange={(value) => updateThemeBody({ surfaceContextMenu: value })}
                    value={getThemeControlSurfaces(normalizedThemeConfig).menu}
                  />
                  <ThemeColorField
                    label={t.themeSurfaceElevatedColor}
                    onChange={(value) => updateThemeBody({ surfaceElevated: value })}
                    value={normalizedThemeConfig.theme.surfaceElevated}
                  />
                  <ThemeColorField
                    label={t.themeTextPrimaryColor}
                    onChange={(value) => updateThemeBody({ ink: value })}
                    value={normalizedThemeConfig.theme.ink}
                  />
                  <ThemeColorField
                    label={t.themeTextSecondaryColor}
                    onChange={(value) => updateThemeSemanticColors({ textSecondary: value })}
                    value={normalizedThemeConfig.theme.semanticColors.textSecondary}
                  />
                  <ThemeColorField
                    label={t.themeTotalColor}
                    onChange={(value) => updateThemeSemanticColors({ total: value })}
                    value={normalizedThemeConfig.theme.semanticColors.total}
                  />
                  <ThemeColorField
                    label={t.themeTelnetColor}
                    onChange={(value) => updateThemeSemanticColors({ telnet: value })}
                    value={normalizedThemeConfig.theme.semanticColors.telnet}
                  />
                  <ThemeColorField
                    label={t.themeFtpColor}
                    onChange={(value) => updateThemeSemanticColors({ ftp: value })}
                    value={normalizedThemeConfig.theme.semanticColors.ftp}
                  />
                  <ThemeColorField
                    label={t.themeNetworkRxColor}
                    onChange={(value) => updateThemeSemanticColors({ networkRx: value })}
                    value={normalizedThemeConfig.theme.semanticColors.networkRx}
                  />
                  <ThemeColorField
                    label={t.themeNetworkTxColor}
                    onChange={(value) => updateThemeSemanticColors({ networkTx: value })}
                    value={normalizedThemeConfig.theme.semanticColors.networkTx}
                  />
                </div>
              </section>

              <section className="theme-config-color-group">
                <div className="theme-config-section-heading">
                  <h4>{t.themeStatusColors}</h4>
                  <span>{t.themeStatusColorsHint}</span>
                </div>
                <div className="theme-config-fields">
                  <ThemeColorField
                    label={t.themeInfoColor}
                    onChange={(value) => updateThemeSemanticColors({ info: value })}
                    value={normalizedThemeConfig.theme.semanticColors.info}
                  />
                  <ThemeColorField
                    label={t.themeWarningColor}
                    onChange={(value) => updateThemeSemanticColors({ warning: value })}
                    value={normalizedThemeConfig.theme.semanticColors.warning}
                  />
                  <ThemeColorField
                    label={t.themeErrorColor}
                    onChange={(value) => updateThemeSemanticColors({ error: value })}
                    value={normalizedThemeConfig.theme.semanticColors.error}
                  />
                  <ThemeColorField
                    label={t.themeSuccessColor}
                    onChange={(value) => updateThemeSemanticColors({ success: value })}
                    value={normalizedThemeConfig.theme.semanticColors.success}
                  />
                  <ThemeColorField
                    label={t.themePrimaryActionColor}
                    onChange={(value) => updateThemeSemanticColors({ primaryAction: value })}
                    value={
                      normalizedThemeConfig.theme.semanticColors.primaryAction ?? normalizedThemeConfig.theme.accent
                    }
                  />
                  <ThemeColorField
                    label={t.themeDangerActionColor}
                    onChange={(value) => updateThemeSemanticColors({ dangerAction: value })}
                    value={
                      normalizedThemeConfig.theme.semanticColors.dangerAction ??
                      (normalizedThemeConfig.variant === 'light' ? '#d32f2f' : '#c93b3b')
                    }
                  />
                </div>
              </section>
            </div>

            <div className="theme-config-font-grid">
              <div className="theme-config-control">
                <span className="theme-config-label">{t.themeUiFont}</span>
                <div className="theme-config-font-control-row">
                  <DropdownSelect
                    ariaLabel={t.themeUiFont}
                    className="theme-config-select"
                    onChange={(value) => updateThemeFonts({ ui: value || null })}
                    options={[
                      { value: '', label: isMac ? t.themeSystemDefault : t.themeHarmonyDefault },
                      ...(showSystemFont ? [{ value: SYSTEM_UI_FONT, label: t.themeSystemFont }] : []),
                      ...(isMac ? [{ value: 'HarmonyOS Sans', label: t.themeHarmonyFont }] : []),
                      { value: 'Inter', label: 'Inter' },
                      ...(uiFont === 'SF Pro Text'
                        ? [{ value: 'SF Pro Text', label: 'SF Pro Text', disabled: true }]
                        : []),
                      { value: 'Noto Sans SC', label: 'Noto Sans SC' },
                      ...importedFontFamilies
                        .filter((family) => family !== 'HarmonyOS Sans')
                        .map((family) => ({ value: family, label: family }))
                    ]}
                    value={!isMac && uiFont === 'HarmonyOS Sans' ? '' : uiFont}
                  />
                </div>
              </div>
              <div className="theme-config-control">
                <span className="theme-config-label">{t.themeCodeFont}</span>
                <div className="theme-config-font-control-row">
                  <DropdownSelect
                    ariaLabel={t.themeCodeFont}
                    className="theme-config-select"
                    onChange={(value) => updateThemeFonts({ code: value || null })}
                    options={[
                      { value: '', label: t.themeSystemDefault },
                      { value: 'JetBrains Mono', label: 'JetBrains Mono' },
                      ...(systemFonts['SF Mono'] ? [{ value: 'SF Mono', label: 'SF Mono' }] : []),
                      { value: 'Cascadia Code', label: 'Cascadia Code' },
                      ...importedFontFamilies.map((family) => ({ value: family, label: family }))
                    ]}
                    value={themeConfig.theme.fonts.code ?? ''}
                  />
                </div>
              </div>
            </div>
            <div className="theme-font-import-toolbar">
              <button
                aria-busy={isImportingFont}
                className="flat-button compact theme-font-import-button"
                disabled={!desktopApi || isImportingFont}
                onClick={() => void importFont()}
                type="button"
              >
                <StableButtonContent
                  busy={isImportingFont}
                  busyLabel={t.themeImportingFont}
                  icon={<AppIcon name="upload" size={14} />}
                  label={t.themeImportFont}
                />
              </button>
              <p className="settings-tools-hint">{t.themeImportFontHint}</p>
            </div>
            {fontImportLoadError ? <p className="settings-tools-error">{fontImportLoadError}</p> : null}
            <FeedbackBubble message={fontImportError} sourceKey="settings.theme.font" tone="error" />

            {importedFonts.length > 0 ? (
              <div className="theme-config-imported-fonts">
                <div className="theme-config-imported-fonts-header">
                  <span className="theme-config-imported-fonts-title">{t.themeImportedFonts}</span>
                  <span className="theme-config-imported-fonts-count">{importedFonts.length}</span>
                </div>
                <div className="theme-config-imported-fonts-list">
                  {importedFonts.map((font) => (
                    <div key={font.id} className="theme-config-imported-font-item">
                      <span className="theme-config-imported-font-name" title={font.fileName}>
                        {font.family}
                        <span className="theme-config-imported-font-format">
                          {font.fontWeight} · {font.format.toUpperCase()}
                        </span>
                      </span>
                      <button
                        type="button"
                        className="flat-button danger theme-config-font-delete-btn"
                        title={`${t.themeDeleteFont}: ${font.family} ${font.fontWeight}`}
                        aria-label={`${t.themeDeleteFont}: ${font.family} ${font.fontWeight}`}
                        onClick={() => setFontToDelete(font)}
                      >
                        <AppIcon name="trash" size={13} />
                      </button>
                    </div>
                  ))}
                </div>
              </div>
            ) : null}

            <details className="theme-config-subsection theme-advanced-section">
              <SettingsDisclosureSummary className="theme-config-section-summary">
                <span className="theme-config-section-summary-copy">
                  <strong>{t.themeSemanticColors}</strong>
                  <span>{t.themeAdvancedHint}</span>
                </span>
              </SettingsDisclosureSummary>
              <div className="theme-config-fields">
                <ThemeColorField
                  label={t.themeDiffAdded}
                  onChange={(value) => updateThemeSemanticColors({ diffAdded: value })}
                  value={normalizedThemeConfig.theme.semanticColors.diffAdded}
                />
                <ThemeColorField
                  label={t.themeDiffRemoved}
                  onChange={(value) => updateThemeSemanticColors({ diffRemoved: value })}
                  value={normalizedThemeConfig.theme.semanticColors.diffRemoved}
                />
                <ThemeColorField
                  label={t.themeSkillColor}
                  onChange={(value) => updateThemeSemanticColors({ skill: value })}
                  value={normalizedThemeConfig.theme.semanticColors.skill}
                />
                <ThemeColorField
                  label={t.themeKeywordColor}
                  onChange={(value) => updateThemeSemanticColors({ keyword: value })}
                  value={normalizedThemeConfig.theme.semanticColors.keyword}
                />
              </div>
            </details>

            <div className="theme-config-subsection">
              <h4>{t.themeTerminalColors}</h4>
              <div className="theme-config-fields">
                <ThemeColorField
                  label={t.themeTerminalBackground}
                  onChange={(value) => updateTerminalTheme({ background: value })}
                  value={themeConfig.theme.terminal.background}
                />
                <ThemeColorField
                  label={t.themeTerminalForeground}
                  onChange={(value) => updateTerminalTheme({ foreground: value })}
                  value={themeConfig.theme.terminal.foreground}
                />
                <ThemeColorField
                  label={t.themeTerminalCursor}
                  onChange={(value) => updateTerminalTheme({ cursor: value })}
                  value={themeConfig.theme.terminal.cursor}
                />
                <ThemeColorField
                  label={t.themeTerminalCursorAccent}
                  onChange={(value) => updateTerminalTheme({ cursorAccent: value })}
                  value={themeConfig.theme.terminal.cursorAccent}
                />
                <ThemeColorField
                  label={t.themeTerminalSelection}
                  onChange={(value) => updateTerminalTheme({ selectionBackground: value })}
                  value={themeConfig.theme.terminal.selectionBackground}
                />
                <ThemeColorField
                  label={t.themeTerminalSelectionText}
                  onChange={(value) => updateTerminalTheme({ selectionForeground: value })}
                  value={themeConfig.theme.terminal.selectionForeground}
                />
              </div>
              <div className="theme-config-fields theme-config-search-fields">
                <ThemeColorField
                  label={t.themeSearchMatch}
                  onChange={(value) => updateTerminalSearchColors({ matchBackground: value })}
                  value={themeConfig.theme.terminal.search.matchBackground}
                />
                <ThemeColorField
                  label={t.themeSearchActiveMatch}
                  onChange={(value) => updateTerminalSearchColors({ activeMatchBackground: value })}
                  value={themeConfig.theme.terminal.search.activeMatchBackground}
                />
                <ThemeColorField
                  label={t.themeSearchActiveText}
                  onChange={(value) => updateTerminalSearchColors({ activeMatchText: value })}
                  value={themeConfig.theme.terminal.search.activeMatchText}
                />
                <ThemeColorField
                  label={t.themeSearchBorder}
                  onChange={(value) => updateTerminalSearchColors({ activeMatchBorder: value })}
                  value={themeConfig.theme.terminal.search.activeMatchBorder}
                />
              </div>
            </div>

            <details className="theme-advanced-section theme-terminal-ansi-details">
              <SettingsDisclosureSummary className="theme-config-section-summary">
                <span className="theme-config-section-summary-copy">
                  <strong>{t.themeAnsiColors}</strong>
                  <span>{t.themeAnsiHint}</span>
                </span>
                <span className="theme-config-section-summary-count">16</span>
              </SettingsDisclosureSummary>
              <div className="theme-terminal-ansi-groups">
                <section className="theme-terminal-ansi-group">
                  <h5>{t.themeAnsiNormal}</h5>
                  <div className="theme-config-fields">
                    {ANSI_COLOR_NAMES.slice(0, 8).map((name) => (
                      <ThemeColorField
                        key={name}
                        label={ANSI_COLOR_LABELS[name]}
                        onChange={(value) => updateTerminalAnsiColor(name, value)}
                        value={themeConfig.theme.terminal.ansi[name]}
                      />
                    ))}
                  </div>
                </section>
                <section className="theme-terminal-ansi-group">
                  <h5>{t.themeAnsiBright}</h5>
                  <div className="theme-config-fields">
                    {ANSI_COLOR_NAMES.slice(8).map((name) => (
                      <ThemeColorField
                        key={name}
                        label={ANSI_COLOR_LABELS[name]}
                        onChange={(value) => updateTerminalAnsiColor(name, value)}
                        value={themeConfig.theme.terminal.ansi[name]}
                      />
                    ))}
                  </div>
                </section>
              </div>
            </details>
          </div>
        </details>

        {showDeleteThemeConfirm && selectedSavedTheme ? (
          <ConfirmActionDialog
            confirmLabel={t.delete}
            confirmVariant="danger"
            description={t.themeDeleteConfirmDescription.replace('{name}', selectedSavedTheme.name)}
            onClose={() => setShowDeleteThemeConfirm(false)}
            onConfirm={deleteCustomTheme}
            title={t.themeDeleteConfirmTitle}
          />
        ) : null}

        {fontToDelete ? (
          <ConfirmActionDialog
            confirmLabel={t.delete}
            confirmVariant="danger"
            description={t.themeDeleteFontConfirm.replace('{name}', fontToDelete.family)}
            onClose={() => setFontToDelete(null)}
            onConfirm={() => void handleDeleteFont(fontToDelete)}
            title={t.themeDeleteFont}
          />
        ) : null}
      </section>

      <InterfaceDisplaySettingsSections />
    </div>
  )
}
