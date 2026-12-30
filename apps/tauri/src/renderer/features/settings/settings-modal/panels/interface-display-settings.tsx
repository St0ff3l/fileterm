import { useEffect, useState } from 'react'
import type { FileIconTheme, FileTermDesktopApi, LinuxRenderingMode } from '@fileterm/core'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import {
  MAX_EFFECTIVE_UI_TEXT_SCALE_PERCENT,
  MAX_UI_FONT_SCALE_PERCENT,
  MAX_UI_ZOOM_PERCENT,
  MIN_UI_FONT_SCALE_PERCENT,
  MIN_UI_ZOOM_PERCENT,
  UI_FONT_SCALE_PERCENT_STEP,
  UI_ZOOM_PERCENT_STEP
} from '@fileterm/core'
import { DropdownSelect } from '../../../common/dropdown-select'
import { SelectionControl } from '../../../common/selection-control'
import { type LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
type InterfaceDisplaySettingsContext = {
  t: LocaleMessages
  desktopApi: FileTermDesktopApi | undefined
  compactTabBar: boolean
  isSavingCompactTabBar: boolean
  compactTabBarError: string | null
  setCompactTabBarPreference(nextValue: boolean): void
  pillButtons: boolean
  isSavingPillButtons: boolean
  pillButtonsError: string | null
  setPillButtonsPreference(nextValue: boolean): void
  filePanelRememberRatio: boolean
  isSavingFilePanelPreference: boolean
  filePanelPreferenceError: string | null
  setFilePanelRememberRatioPreference(nextValue: boolean): void
  rememberWindowSize: boolean
  isSavingWindowSizePreference: boolean
  windowSizePreferenceError: string | null
  setRememberWindowSizePreference(nextValue: boolean): void
  showMacosMenuBarIcon: boolean
  isSavingMacosMenuBarIcon: boolean
  macosMenuBarIconPreferenceError: string | null
  setMacosMenuBarIconPreference(nextValue: boolean): void
  uiZoomLocked: boolean
  isSavingUiZoomPreference: boolean
  uiZoomPreferenceError: string | null
  setUiZoomLockPreference(nextValue: boolean): void
  uiZoomPercent: number
  isSavingUiZoomPercent: boolean
  uiZoomPercentError: string | null
  setUiZoomPercentPreference(nextValue: number): void
  uiFontScalePercent: number
  isSavingUiFontScalePercent: boolean
  uiFontScalePercentError: string | null
  setUiFontScalePercentPreference(nextValue: number): void
  fileIconTheme: FileIconTheme
  isSavingFileIconTheme: boolean
  fileIconThemeError: string | null
  setFileIconThemePreference(nextValue: FileIconTheme): Promise<void>
  versionControlFileIconTheme: FileIconTheme
  isSavingVersionControlFileIconTheme: boolean
  versionControlFileIconThemeError: string | null
  setVersionControlFileIconThemePreference(nextValue: FileIconTheme): Promise<void>
  maskConnectionAddresses: boolean
  isSavingMaskConnectionAddresses: boolean
  maskConnectionAddressesError: string | null
  setMaskConnectionAddressesPreference(nextValue: boolean): void
}

function LinuxRenderingPreference({
  configure,
  t
}: {
  configure: NonNullable<FileTermDesktopApi['linuxRenderingMode']>
  t: LocaleMessages
}) {
  const [mode, setMode] = useState<LinuxRenderingMode>()
  const [saving, setSaving] = useState(false)
  const [failed, setFailed] = useState(false)
  useEffect(() => {
    let active = true
    void configure()
      .then((value) => {
        if (active) setMode(value)
      })
      .catch(() => {
        if (active) setFailed(true)
      })
    return () => {
      active = false
    }
  }, [configure])
  const change = async (next: LinuxRenderingMode) => {
    if (saving || mode === undefined) return
    setSaving(true)
    setFailed(false)
    try {
      setMode(await configure(next))
    } catch {
      setFailed(true)
    } finally {
      setSaving(false)
    }
  }
  return (
    <section className="settings-section" aria-busy={saving}>
      <h3>{t.linuxRenderingMode}</h3>
      <p className="settings-tools-hint">{t.linuxRenderingHint}</p>
      <div className="advanced-toggle-list" role="radiogroup" aria-label={t.linuxRenderingMode}>
        {(['auto', 'shm', 'compatibility'] as const).map((value) => (
          <div className="advanced-toggle-row" key={value}>
            <label className="ssh-checkbox advanced-toggle-label">
              <SelectionControl
                type="radio"
                name="linux-rendering-mode"
                value={value}
                checked={mode === value}
                disabled={saving || mode === undefined}
                onChange={() => void change(value)}
              />
              <span className="advanced-toggle-name">{t[`linuxMode_${value}`]}</span>
            </label>
            <p className="advanced-toggle-hint">{t[`linuxHint_${value}`]}</p>
          </div>
        ))}
      </div>
      {failed && <p role="alert">{t.linuxRenderingError}</p>}
    </section>
  )
}

/** Interface layout and window preferences. */
export function InterfaceDisplaySettingsSections() {
  const {
    t,
    desktopApi,
    compactTabBar,
    isSavingCompactTabBar,
    compactTabBarError,
    setCompactTabBarPreference,
    pillButtons,
    isSavingPillButtons,
    pillButtonsError,
    setPillButtonsPreference,
    filePanelRememberRatio,
    isSavingFilePanelPreference,
    filePanelPreferenceError,
    setFilePanelRememberRatioPreference,
    rememberWindowSize,
    isSavingWindowSizePreference,
    windowSizePreferenceError,
    setRememberWindowSizePreference,
    showMacosMenuBarIcon,
    isSavingMacosMenuBarIcon,
    macosMenuBarIconPreferenceError,
    setMacosMenuBarIconPreference,
    uiZoomLocked,
    isSavingUiZoomPreference,
    uiZoomPreferenceError,
    setUiZoomLockPreference,
    uiZoomPercent,
    isSavingUiZoomPercent,
    uiZoomPercentError,
    setUiZoomPercentPreference,
    uiFontScalePercent,
    isSavingUiFontScalePercent,
    uiFontScalePercentError,
    setUiFontScalePercentPreference,
    fileIconTheme,
    isSavingFileIconTheme,
    fileIconThemeError,
    setFileIconThemePreference,
    versionControlFileIconTheme,
    isSavingVersionControlFileIconTheme,
    versionControlFileIconThemeError,
    setVersionControlFileIconThemePreference,
    maskConnectionAddresses,
    isSavingMaskConnectionAddresses,
    maskConnectionAddressesError,
    setMaskConnectionAddressesPreference
  } = useSettingsModalContext<InterfaceDisplaySettingsContext>()
  const effectiveUiTextScalePercent = Math.min(
    MAX_EFFECTIVE_UI_TEXT_SCALE_PERCENT,
    Math.round((uiZoomPercent * uiFontScalePercent) / 100)
  )
  const uiTextScaleWasCapped = (uiZoomPercent * uiFontScalePercent) / 100 > MAX_EFFECTIVE_UI_TEXT_SCALE_PERCENT

  return (
    <>
      <section className="settings-section">
        <h3>{t.displayAndFilePanelSettings}</h3>
        <p className="settings-tools-hint">{t.displayAndFilePanelSettingsHint}</p>
        <div aria-busy={isSavingUiZoomPercent} className="theme-config-control" inert={isSavingUiZoomPercent}>
          <span className="theme-config-label">{t.uiZoomPercent}</span>
          <DropdownSelect
            ariaLabel={t.uiZoomPercent}
            className="theme-config-select"
            disabled={!desktopApi}
            onChange={(value) => setUiZoomPercentPreference(Number(value))}
            options={Array.from(
              { length: (MAX_UI_ZOOM_PERCENT - MIN_UI_ZOOM_PERCENT) / UI_ZOOM_PERCENT_STEP + 1 },
              (_, index) => {
                const percent = MIN_UI_ZOOM_PERCENT + index * UI_ZOOM_PERCENT_STEP
                return { value: String(percent), label: `${percent}%` }
              }
            )}
            value={String(uiZoomPercent)}
          />
        </div>
        <FeedbackBubble message={uiZoomPercentError} sourceKey="settings.interface.zoom-percent" tone="error" />
        <div aria-busy={isSavingUiFontScalePercent} className="theme-config-control" inert={isSavingUiFontScalePercent}>
          <span className="theme-config-label">{t.uiFontScalePercent}</span>
          <DropdownSelect
            ariaLabel={t.uiFontScalePercent}
            className="theme-config-select"
            disabled={!desktopApi}
            onChange={(value) => setUiFontScalePercentPreference(Number(value))}
            options={Array.from(
              { length: (MAX_UI_FONT_SCALE_PERCENT - MIN_UI_FONT_SCALE_PERCENT) / UI_FONT_SCALE_PERCENT_STEP + 1 },
              (_, index) => {
                const percent = MIN_UI_FONT_SCALE_PERCENT + index * UI_FONT_SCALE_PERCENT_STEP
                return { value: String(percent), label: `${percent}%` }
              }
            )}
            value={String(uiFontScalePercent)}
          />
          <p className="settings-tools-hint">
            {t.effectiveUiTextScaleLabel}: {effectiveUiTextScalePercent}%
            {uiTextScaleWasCapped ? ` ${t.effectiveUiTextScaleCappedLabel}` : ''}
          </p>
        </div>
        <FeedbackBubble
          message={uiFontScalePercentError}
          sourceKey="settings.interface.font-scale-percent"
          tone="error"
        />
        <div className="interface-display-select-grid">
          <div className="interface-display-select-cell">
            <div aria-busy={isSavingFileIconTheme} className="theme-config-control" inert={isSavingFileIconTheme}>
              <span className="theme-config-label">{t.fileIconTheme}</span>
              <DropdownSelect
                ariaLabel={t.fileIconTheme}
                className="theme-config-select"
                disabled={!desktopApi || isSavingFileIconTheme}
                onChange={(value) => {
                  if (value === 'fileterm' || value === 'jetbrains') void setFileIconThemePreference(value)
                }}
                options={[
                  { value: 'fileterm', label: t.fileIconThemeFileTerm },
                  { value: 'jetbrains', label: t.fileIconThemeJetBrains }
                ]}
                value={fileIconTheme}
              />
            </div>
            <FeedbackBubble message={fileIconThemeError} sourceKey="settings.interface.file-icon-theme" tone="error" />
          </div>
          <div className="interface-display-select-cell">
            <div
              aria-busy={isSavingVersionControlFileIconTheme}
              className="theme-config-control"
              inert={isSavingVersionControlFileIconTheme}
            >
              <span className="theme-config-label">{t.versionControlFileIconTheme}</span>
              <DropdownSelect
                ariaLabel={t.versionControlFileIconTheme}
                className="theme-config-select"
                disabled={!desktopApi || isSavingVersionControlFileIconTheme}
                onChange={(value) => {
                  if (value === 'fileterm' || value === 'jetbrains')
                    void setVersionControlFileIconThemePreference(value)
                }}
                options={[
                  { value: 'fileterm', label: t.fileIconThemeFileTerm },
                  { value: 'jetbrains', label: t.fileIconThemeJetBrains }
                ]}
                value={versionControlFileIconTheme}
              />
            </div>
            <FeedbackBubble
              message={versionControlFileIconThemeError}
              sourceKey="settings.interface.vc-file-icon-theme"
              tone="error"
            />
          </div>
        </div>
        <div className="overview-preference-list">
          <div
            aria-busy={isSavingUiZoomPreference}
            className="overview-preference-row overview-preference-row--static"
            inert={isSavingUiZoomPreference}
          >
            <span className="overview-preference-copy">
              <strong>{t.lockUiZoom}</strong>
              <p>{t.lockUiZoomHint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={t.lockUiZoom}
                checked={uiZoomLocked}
                disabled={!desktopApi}
                onChange={(event) => setUiZoomLockPreference(event.target.checked)}
                type="checkbox"
              />
            </label>
          </div>
          <div
            aria-busy={isSavingCompactTabBar}
            className="overview-preference-row overview-preference-row--static"
            inert={isSavingCompactTabBar}
          >
            <span className="overview-preference-copy">
              <strong>{t.compactTabBar}</strong>
              <p>{t.compactTabBarHint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={t.compactTabBar}
                checked={compactTabBar}
                disabled={!desktopApi}
                onChange={(event) => setCompactTabBarPreference(event.target.checked)}
                type="checkbox"
              />
            </label>
          </div>
          <div
            aria-busy={isSavingPillButtons}
            className="overview-preference-row overview-preference-row--static"
            inert={isSavingPillButtons}
          >
            <span className="overview-preference-copy">
              <strong>{t.pillButtons}</strong>
              <p>{t.pillButtonsHint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={t.pillButtons}
                checked={pillButtons}
                disabled={!desktopApi}
                onChange={(event) => setPillButtonsPreference(event.target.checked)}
                type="checkbox"
              />
            </label>
          </div>
          <div
            aria-busy={isSavingFilePanelPreference}
            className="overview-preference-row overview-preference-row--static"
            inert={isSavingFilePanelPreference}
          >
            <span className="overview-preference-copy">
              <strong>{t.rememberFilePanelRatio}</strong>
              <p>{t.rememberFilePanelRatioHint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={t.rememberFilePanelRatio}
                checked={filePanelRememberRatio}
                disabled={!desktopApi}
                onChange={(event) => setFilePanelRememberRatioPreference(event.target.checked)}
                type="checkbox"
              />
            </label>
          </div>
          <div
            aria-busy={isSavingMaskConnectionAddresses}
            className="overview-preference-row overview-preference-row--static"
            inert={isSavingMaskConnectionAddresses}
          >
            <span className="overview-preference-copy">
              <strong>{t.maskConnectionAddresses}</strong>
              <p>{t.maskConnectionAddressesHint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={t.maskConnectionAddresses}
                checked={maskConnectionAddresses}
                disabled={!desktopApi}
                onChange={(event) => setMaskConnectionAddressesPreference(event.target.checked)}
                type="checkbox"
              />
            </label>
          </div>
        </div>
        <FeedbackBubble message={compactTabBarError} sourceKey="settings.interface.compact-tab-bar" tone="error" />
        <FeedbackBubble message={pillButtonsError} sourceKey="settings.interface.pill-buttons" tone="error" />
        <FeedbackBubble message={uiZoomPreferenceError} sourceKey="settings.interface.zoom-lock" tone="error" />
        <FeedbackBubble message={filePanelPreferenceError} sourceKey="settings.interface.file-panel" tone="error" />
        <FeedbackBubble
          message={maskConnectionAddressesError}
          sourceKey="settings.interface.mask-addresses"
          tone="error"
        />
      </section>
      {desktopApi?.linuxRenderingMode && <LinuxRenderingPreference configure={desktopApi.linuxRenderingMode} t={t} />}

      <section className="settings-section">
        <h3>{t.windowAppSettings}</h3>
        {desktopApi?.platform === 'darwin' ? (
          <div className="overview-preference-list">
            <div
              aria-busy={isSavingMacosMenuBarIcon}
              className="overview-preference-row overview-preference-row--static"
              inert={isSavingMacosMenuBarIcon}
            >
              <span className="overview-preference-copy">
                <strong>{t.showMacosMenuBarIcon}</strong>
                <p>{t.showMacosMenuBarIconHint}</p>
              </span>
              <label className="command-toggle overview-preference-toggle">
                <SelectionControl
                  aria-label={t.showMacosMenuBarIcon}
                  checked={showMacosMenuBarIcon}
                  disabled={!desktopApi}
                  onChange={(event) => setMacosMenuBarIconPreference(event.target.checked)}
                  type="checkbox"
                />
              </label>
            </div>
          </div>
        ) : null}
        <FeedbackBubble
          message={macosMenuBarIconPreferenceError}
          sourceKey="settings.interface.macos-menu-bar-icon"
          tone="error"
        />
        <div className="overview-preference-list">
          <div
            aria-busy={isSavingWindowSizePreference}
            className="overview-preference-row overview-preference-row--static"
            inert={isSavingWindowSizePreference}
          >
            <span className="overview-preference-copy">
              <strong>{t.rememberWindowSize}</strong>
              <p>{t.rememberWindowSizeHint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={t.rememberWindowSize}
                checked={rememberWindowSize}
                disabled={!desktopApi}
                onChange={(event) => setRememberWindowSizePreference(event.target.checked)}
                type="checkbox"
              />
            </label>
          </div>
        </div>
        <FeedbackBubble message={windowSizePreferenceError} sourceKey="settings.interface.window-size" tone="error" />
      </section>
    </>
  )
}
