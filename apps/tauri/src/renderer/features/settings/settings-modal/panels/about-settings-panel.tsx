import type { FileTermDesktopApi } from '@fileterm/core'
import harmonyLicense from '../../../../../../../../assets/ui/fonts/text/harmonyos-sans/LICENSE.txt?raw'
import type { LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
import { SettingsDisclosureSummary } from '../settings-disclosure-summary'
import { OpenSourceNotices } from './open-source-notices'
import './about-settings-panel.css'

export function AboutSettingsPanel() {
  const { t, desktopApi, platformLabel } = useSettingsModalContext<{
    t: LocaleMessages
    desktopApi: FileTermDesktopApi | undefined
    platformLabel: string
  }>()

  return (
    <div className="settings-panel about-settings-panel">
      <section className="settings-section">
        <h3>{t.aboutAppInfo}</h3>
        <dl className="about-info-list">
          <div>
            <dt>{t.versionLabel}</dt>
            <dd>{desktopApi?.appVersion ? `v${desktopApi.appVersion}` : '—'}</dd>
          </div>
          <div>
            <dt>{desktopApi?.runtimeName ?? 'Tauri'}</dt>
            <dd>{desktopApi?.runtimeVersion ? `v${desktopApi.runtimeVersion}` : '—'}</dd>
          </div>
          <div>
            <dt>{t.environmentInfo}</dt>
            <dd>{platformLabel}</dd>
          </div>
        </dl>
      </section>

      <section className="settings-section">
        <h3>{t.themeUiFont}</h3>
        <div className="about-project-card">
          <div className="about-font-notice">
            {t.harmonyFontNotice}
            <br />
            Copyright 2021 Huawei Device Co., Ltd.
          </div>
          <details className="third-party-license">
            <SettingsDisclosureSummary>HarmonyOS Sans Fonts License Agreement</SettingsDisclosureSummary>
            <pre>{harmonyLicense}</pre>
          </details>
        </div>
      </section>

      <section className="settings-section">
        <h3>{t.thirdPartySoftware}</h3>
        <OpenSourceNotices desktopApi={desktopApi} t={t} />
      </section>
    </div>
  )
}
