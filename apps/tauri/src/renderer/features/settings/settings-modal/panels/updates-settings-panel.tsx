import { InlineNotice } from '../../../../components/common/inline-notice/inline-notice'
import { AlignedLabel } from '../../../../components/common/icon-label/icon-label'
import './updates-settings-panel.css'
import { UpdateRouteSettings } from './update-route-settings'
import { routeLabel } from './update-routes'
import type { AppUpdateStatus, FileTermDesktopApi, UiPreferences } from '@fileterm/core'
import { useState } from 'react'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import { useExternalUrl } from '../../../../hooks/use-external-url'
import { AppIcon } from '../../../common/app-icon'
import { DropdownSelect } from '../../../common/dropdown-select'
import { PortableUpdateDialog } from '../../../common/portable-update-dialog'
import { StableButtonContent, StableButtonLabel } from '../../../common/stable-button-content'
import { type LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'

type UpdatesSettingsPanelContext = {
  t: LocaleMessages
  desktopApi: FileTermDesktopApi | undefined
  updateStatus: AppUpdateStatus | null
  autoCheckUpdates: boolean
  isSavingUpdatePreference: boolean
  updatePreferenceError: string | null
  updatePreferenceLoadError: string | null
  setUpdateCheckPreference(nextValue: boolean): void
  updateChannel: UiPreferences['updateChannel']
  setUpdateChannelPreference(nextValue: UiPreferences['updateChannel']): void
}

export function UpdatesSettingsPanel() {
  const {
    t,
    desktopApi,
    updateStatus,
    autoCheckUpdates,
    isSavingUpdatePreference,
    updatePreferenceError,
    updatePreferenceLoadError,
    setUpdateCheckPreference,
    updateChannel,
    setUpdateChannelPreference
  } = useSettingsModalContext<UpdatesSettingsPanelContext>()
  const [isInstalling, setInstalling] = useState(false)
  const [installError, setInstallError] = useState<string | null>(null)
  const [isPortableUpdateDialogOpen, setPortableUpdateDialogOpen] = useState(false)
  const { openExternalUrl, externalUrlError } = useExternalUrl(desktopApi, t.openExternalUrlFailed)

  return (
    <div className="settings-panel">
      <section className="settings-section">
        <h3>{t.appUpdates}</h3>
        <div aria-busy={isSavingUpdatePreference} className="update-check-preference" inert={isSavingUpdatePreference}>
          <div>
            <strong>{t.updateCheckPreference}</strong>
            <p>{t.updateCheckPreferenceHint}</p>
          </div>
          <DropdownSelect
            className="update-check-preference-select"
            disabled={!desktopApi}
            onChange={(value) => setUpdateCheckPreference(value === 'auto')}
            value={autoCheckUpdates ? 'auto' : 'manual'}
            options={[
              { value: 'auto', label: t.autoCheckUpdates },
              { value: 'manual', label: t.doNotAutoUpdate }
            ]}
          />
        </div>
        <div aria-busy={isSavingUpdatePreference} className="update-check-preference" inert={isSavingUpdatePreference}>
          <div>
            <strong>{t.updateChannel}</strong>
            <p>{t.updateChannelHint}</p>
          </div>
          <DropdownSelect
            className="update-check-preference-select"
            disabled={!desktopApi}
            onChange={(value) => setUpdateChannelPreference(value === 'beta' ? 'beta' : 'stable')}
            value={updateChannel}
            options={[
              { value: 'stable', label: t.stableChannel },
              { value: 'beta', label: t.betaChannel }
            ]}
          />
        </div>
        {updatePreferenceLoadError ? (
          <InlineNotice as="p" tone="error" className="modal-error">
            {updatePreferenceLoadError}
          </InlineNotice>
        ) : null}
        <FeedbackBubble message={updatePreferenceError} sourceKey="settings.updates.preferences" tone="error" />
        {desktopApi?.isDesktop && (updateStatus?.updateMode === 'in-app' || updateStatus?.routeReport) ? (
          <UpdateRouteSettings />
        ) : null}
        <div className="update-status-card" aria-live="polite">
          <div>
            <strong>{t.updateStatus}</strong>
            <p>{getUpdateStatusLabel(updateStatus, t, autoCheckUpdates)}</p>
            {updateStatus?.updateRoute &&
            (updateStatus.state === 'downloading' ||
              updateStatus.state === 'downloaded' ||
              updateStatus.state === 'error') ? (
              <p className="update-route-active">
                {updateStatus.switchedRoute ? t.routeSwitched : t.routeActive} · {routeLabel(updateStatus.updateRoute)}
              </p>
            ) : null}
          </div>
          <span className={`update-status-indicator ${updateStatus?.state ?? 'idle'}`} />
        </div>
        {updateStatus?.state === 'downloading' ? (
          <div className="update-progress" aria-label={t.updateDownloading}>
            <span style={{ width: `${updateStatus.progress ?? 0}%` }} />
          </div>
        ) : null}
        {desktopApi?.platform === 'darwin' ? <p className="settings-tools-hint">{t.macosUpdateHint}</p> : null}
        {desktopApi?.platform === 'linux' && updateStatus?.updateMode === 'in-app' ? (
          <p className="settings-tools-hint">{t.linuxUpdateHint}</p>
        ) : null}
        <div className="settings-update-actions">
          {updateStatus?.state === 'available' ? (
            <button
              className="primary-button compact"
              disabled={isSavingUpdatePreference}
              onClick={() => {
                if (updateStatus.updateMode === 'release-page') {
                  if (updateStatus.isPortable) {
                    setPortableUpdateDialogOpen(true)
                  } else {
                    void openExternalUrl(updateStatus.releaseUrl ?? 'https://github.com/St0ff3l/fileterm/releases')
                  }
                } else {
                  void desktopApi?.downloadUpdate()
                }
              }}
              type="button"
            >
              <StableButtonLabel
                label={updateStatus.updateMode === 'release-page' ? t.openReleasePage : t.downloadUpdate}
                reserveLabel={updateStatus.updateMode === 'release-page' ? t.downloadUpdate : t.openReleasePage}
              />
            </button>
          ) : null}
          {updateStatus?.state === 'downloaded' ? (
            <button
              className="primary-button compact"
              aria-busy={isInstalling}
              disabled={isInstalling}
              onClick={async () => {
                setInstalling(true)
                setInstallError(null)
                try {
                  await desktopApi?.installUpdate()
                } catch (error) {
                  setInstallError(error instanceof Error ? error.message : String(error))
                } finally {
                  setInstalling(false)
                }
              }}
              type="button"
            >
              <AlignedLabel alignTo="button">{t.restartToUpdate}</AlignedLabel>
            </button>
          ) : null}
          {updateStatus?.state !== 'downloading' && updateStatus?.state !== 'downloaded' ? (
            <button
              aria-busy={updateStatus?.state === 'checking'}
              className="flat-button compact"
              disabled={
                isSavingUpdatePreference || updateStatus?.state === 'checking' || updateStatus?.state === 'unsupported'
              }
              onClick={() => void desktopApi?.checkForUpdates()}
              type="button"
            >
              <StableButtonContent
                busy={updateStatus?.state === 'checking'}
                icon={<AppIcon name="refresh" size={14} />}
                label={updateStatus?.state === 'checking' ? t.checkingForUpdates : t.checkForUpdates}
              />
            </button>
          ) : null}
        </div>
        <FeedbackBubble message={installError} sourceKey="settings.updates.install" tone="error" />
        <FeedbackBubble message={externalUrlError} sourceKey="settings.updates.external-url" tone="error" />
      </section>
      {isPortableUpdateDialogOpen ? (
        <PortableUpdateDialog
          onClose={() => setPortableUpdateDialogOpen(false)}
          onOpenReleasePage={() =>
            void openExternalUrl(updateStatus?.releaseUrl ?? 'https://github.com/St0ff3l/fileterm/releases')
          }
        />
      ) : null}
    </div>
  )
}

function getUpdateStatusLabel(status: AppUpdateStatus | null, labels: LocaleMessages, autoCheckUpdates: boolean) {
  if (!status) return autoCheckUpdates ? labels.updateStatusIdle : labels.updateStatusManual
  if (status.state === 'available') {
    const label = status.updateMode === 'release-page' ? labels.updateAvailableManual : labels.updateAvailable
    return label.replace('{version}', status.availableVersion ?? '—')
  }
  if (status.state === 'downloaded') return labels.updateDownloaded.replace('{version}', status.availableVersion ?? '—')
  if (status.state === 'downloading')
    return labels.updateDownloading.replace('{progress}', String(status.progress ?? 0))
  if (status.state === 'not-available') return labels.updateNotAvailable
  if (status.state === 'checking') return labels.checkingForUpdates
  if (status.state === 'error') return `${labels.updateFailed}: ${status.message ?? '—'}`
  if (status.state === 'unsupported') return labels.updateUnsupported
  return labels.updateStatusIdle
}
