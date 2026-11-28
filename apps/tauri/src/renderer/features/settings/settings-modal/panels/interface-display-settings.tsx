import type { AppIconVariant, FileTermDesktopApi } from '@fileterm/core'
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
import { RadioCardGroup } from '../../../common/radio-card-group'
import { SelectionControl } from '../../../common/selection-control'
import { type LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
import dockClassic from '../../../../assets/app-icons/dock-classic.png'
import dockMaterial from '../../../../assets/app-icons/dock-material.png'
import dockClean from '../../../../assets/app-icons/dock-clean.png'
import platformClassic from '../../../../../../src-tauri/icons/app/shared/classic-512.png'
import platformMaterial from '../../../../../../src-tauri/icons/app/shared/material-512.png'
import platformClean from '../../../../../../src-tauri/icons/app/shared/clean-512.png'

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
  appIcon: AppIconVariant
  isSavingAppIcon: boolean
  appIconPreferenceError: string | null
  setAppIconPreference(nextValue: AppIconVariant): void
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
  maskConnectionAddresses: boolean
  isSavingMaskConnectionAddresses: boolean
  maskConnectionAddressesError: string | null
  setMaskConnectionAddressesPreference(nextValue: boolean): void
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
    appIcon,
    isSavingAppIcon,
    appIconPreferenceError,
    setAppIconPreference,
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
    maskConnectionAddresses,
    isSavingMaskConnectionAddresses,
    maskConnectionAddressesError,
    setMaskConnectionAddressesPreference
  } = useSettingsModalContext<InterfaceDisplaySettingsContext>()
  const appIconHint =
    desktopApi?.platform === 'win32'
      ? t.appIconHintWindows
      : desktopApi?.platform === 'linux'
        ? t.appIconHintLinux
        : t.appIconHintMac
  const appIconPreviews =
    desktopApi?.platform === 'darwin'
      ? { classic: dockClassic, material: dockMaterial, clean: dockClean }
      : { classic: platformClassic, material: platformMaterial, clean: platformClean }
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

      <section className="settings-section">
        <h3>{t.windowAppSettings}</h3>
        {desktopApi && ['darwin', 'win32', 'linux'].includes(desktopApi.platform) ? (
          <div className="theme-config-subsection">
            <h4>{t.appIcon}</h4>
            <p className="settings-tools-hint">{appIconHint}</p>
            <RadioCardGroup
              ariaLabel={t.appIcon}
              className="app-icon-picker"
              disabled={isSavingAppIcon}
              name="app-icon-variant"
              onChange={(value) => setAppIconPreference(value)}
              options={[
                {
                  value: 'classic',
                  label: (
                    <>
                      <img alt="" src={appIconPreviews.classic} />
                      <span>{t.appIconClassic}</span>
                    </>
                  ),
                  description: t.appIconClassicHint
                },
                {
                  value: 'material',
                  label: (
                    <>
                      <img alt="" src={appIconPreviews.material} />
                      <span>{t.appIconMaterial}</span>
                    </>
                  ),
                  description: t.appIconMaterialHint
                },
                {
                  value: 'clean',
                  label: (
                    <>
                      <img alt="" src={appIconPreviews.clean} />
                      <span>{t.appIconClean}</span>
                    </>
                  ),
                  description: t.appIconCleanHint
                }
              ]}
              value={appIcon}
            />
            <FeedbackBubble message={appIconPreferenceError} sourceKey="settings.interface.app-icon" tone="error" />
          </div>
        ) : null}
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
