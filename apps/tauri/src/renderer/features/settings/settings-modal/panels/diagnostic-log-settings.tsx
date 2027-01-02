import { InlineNotice } from '../../../../components/common/inline-notice/inline-notice'
import { useEffect, useRef, useState } from 'react'
import {
  DIAGNOSTIC_LOG_CATEGORIES,
  type UiPreferences,
  type UiPreferencesInput,
  type FileTermDesktopApi
} from '@fileterm/core'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import type { LocaleMessages } from '../../../../i18n'
import { SelectionControl } from '../../../common/selection-control'

export function DiagnosticLogSettings({
  desktopApi,
  initialPreferences,
  t
}: {
  desktopApi: FileTermDesktopApi | undefined
  initialPreferences?: Pick<UiPreferences, 'basicLoggingEnabled' | 'diagnosticLogCategories'>
  t: LocaleMessages
}) {
  const [preferences, setPreferences] = useState<Pick<
    UiPreferences,
    'basicLoggingEnabled' | 'diagnosticLogCategories'
  > | null>(() => initialPreferences ?? null)
  const [saving, setSaving] = useState(false)
  const [loadError, setLoadError] = useState(false)
  const [saveError, setSaveError] = useState(false)
  const savingRef = useRef(false)
  const lifecycleRef = useRef(0)
  const revisionRef = useRef(0)
  const requestRef = useRef(0)
  const refreshRef = useRef<() => void>(() => {})

  useEffect(() => {
    if (!desktopApi) return
    lifecycleRef.current += 1
    setSaving(false)
    let active = true
    const refresh = () => {
      const current = ++requestRef.current
      if (savingRef.current) return
      void desktopApi.getUiPreferences().then(
        (next) => {
          if (active && current === requestRef.current) {
            setPreferences(next)
            setLoadError(false)
          }
        },
        () => {
          if (active && current === requestRef.current) setLoadError(true)
        }
      )
    }
    refreshRef.current = refresh
    const unsubscribe = desktopApi.onUiPreferencesChanged(() => {
      revisionRef.current += 1
      refresh()
    })
    refresh()
    return () => {
      active = false
      lifecycleRef.current += 1
      savingRef.current = false
      refreshRef.current = () => {}
      unsubscribe()
    }
  }, [desktopApi])

  const save = async (input: Pick<UiPreferencesInput, 'basicLoggingEnabled' | 'diagnosticLogCategories'>) => {
    if (!desktopApi || savingRef.current) return
    const lifecycle = lifecycleRef.current
    const revision = revisionRef.current
    savingRef.current = true
    requestRef.current += 1
    setSaving(true)
    setSaveError(false)
    try {
      const next = await desktopApi.setUiPreferences(input)
      if (lifecycleRef.current === lifecycle && revisionRef.current === revision) {
        requestRef.current += 1
        setPreferences(next)
      }
    } catch {
      if (lifecycleRef.current === lifecycle) setSaveError(true)
    } finally {
      if (lifecycleRef.current === lifecycle) {
        savingRef.current = false
        setSaving(false)
        refreshRef.current()
      }
    }
  }

  return (
    <div className="diagnostic-log-settings">
      <label className="diagnostic-log-card diagnostic-log-basic">
        <span className="diagnostic-log-basic-copy">
          <span className="diagnostic-log-card-label">{t.basicLogging}</span>
          <span className="diagnostic-log-basic-hint">{t.basicLoggingHint}</span>
        </span>
        <span className="command-toggle">
          <SelectionControl
            type="checkbox"
            aria-label={t.basicLogging}
            checked={preferences?.basicLoggingEnabled ?? true}
            disabled={!preferences || saving}
            onChange={(event) => void save({ basicLoggingEnabled: event.target.checked })}
          />
        </span>
      </label>
      <div className="diagnostic-log-intro">
        <p>{t.diagnosticLogCategoriesHint}</p>
        <p>{t.diagnosticLogRetentionHint}</p>
      </div>
      <div className="diagnostic-log-grid" aria-busy={saving}>
        {DIAGNOSTIC_LOG_CATEGORIES.map((category) => (
          <label className="diagnostic-log-card" key={category} title={t[`diagnosticLogCategory_${category}`]}>
            <span className="diagnostic-log-card-label">{t[`diagnosticLogCategory_${category}`]}</span>
            <span className="command-toggle">
              <SelectionControl
                type="checkbox"
                checked={preferences?.diagnosticLogCategories[category] ?? false}
                disabled={!preferences || saving}
                onChange={(event) => void save({ diagnosticLogCategories: { [category]: event.target.checked } })}
              />
            </span>
          </label>
        ))}
      </div>
      <p className="diagnostic-log-help">{t.diagnosticLogTroubleshootingHint}</p>
      {loadError ? (
        <InlineNotice as="p" tone="error" className="modal-error" role="alert">
          {t.diagnosticLogSettingsFailed}
        </InlineNotice>
      ) : null}
      <FeedbackBubble
        message={saveError ? t.diagnosticLogSettingsFailed : null}
        sourceKey="settings.logs.save"
        tone="error"
      />
    </div>
  )
}
