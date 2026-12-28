import { useState, useSyncExternalStore } from 'react'
import type { FileTermDesktopApi, TerminalInteractionPreferences } from '@fileterm/core'
import {
  getTerminalInteraction,
  setTerminalInteraction,
  subscribeTerminalInteraction
} from '../../../../app/terminal-interaction-preferences'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import { Input } from '../../../../components/common/input/input'
import type { LocaleMessages } from '../../../../i18n'
import { SelectionControl } from '../../../common/selection-control'
import { useSettingsModalContext } from '../context'
import './terminal-interaction-settings-section.css'

export function TerminalInteractionSettingsSection() {
  const { t, desktopApi } = useSettingsModalContext<{ t: LocaleMessages; desktopApi?: FileTermDesktopApi }>()
  const settings = useSyncExternalStore(subscribeTerminalInteraction, getTerminalInteraction)
  const [saving, setSaving] = useState(false)
  const [failed, setFailed] = useState(false)
  const [draft, setDraft] = useState<string | null>(null)

  const save = async (patch: Partial<TerminalInteractionPreferences>) => {
    if (!desktopApi || saving) return
    setSaving(true)
    setFailed(false)
    try {
      const preferences = await desktopApi.setUiPreferences({ terminalInteraction: { ...settings, ...patch } })
      setTerminalInteraction(preferences.terminalInteraction)
    } catch {
      setFailed(true)
    } finally {
      setDraft(null)
      setSaving(false)
    }
  }

  const toggles = [
    ['unlimitedScrollback', t.terminalUnlimitedScrollback, t.terminalUnlimitedScrollbackHint],
    ['copyOnSelect', t.terminalCopyOnSelect, t.terminalCopyOnSelectHint],
    ['rightClickPaste', t.terminalRightClickPaste, t.terminalRightClickPasteHint]
  ] as const

  return (
    <section className="settings-section" aria-busy={saving}>
      <h3>{t.terminalInteractionSettings}</h3>
      <div className="theme-config-control">
        <span className="theme-config-label">{t.terminalScrollbackLines}</span>
        <Input
          aria-label={t.terminalScrollbackLines}
          className="terminal-scrollback-input"
          type="number"
          min={0}
          max={0xffffffff}
          step={1}
          required
          disabled={!desktopApi || saving || settings.unlimitedScrollback}
          value={draft ?? settings.scrollbackLines}
          onChange={(event) => setDraft(event.currentTarget.value)}
          onKeyDown={(event) => {
            if (event.key === 'Enter') {
              event.preventDefault()
              if (event.currentTarget.reportValidity()) event.currentTarget.blur()
            }
          }}
          onBlur={(event) => {
            const { validity, valueAsNumber } = event.currentTarget
            if (!validity.valid || valueAsNumber === settings.scrollbackLines) {
              setDraft(null)
              return
            }
            void save({ scrollbackLines: valueAsNumber })
          }}
        />
      </div>
      <p className="settings-tools-hint">{t.terminalScrollbackHint}</p>
      <div className="overview-preference-list">
        {toggles.map(([key, label, hint]) => (
          <div className="overview-preference-row overview-preference-row--static" key={key}>
            <span className="overview-preference-copy">
              <strong>{label}</strong>
              <p>{hint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={label}
                checked={settings[key]}
                disabled={!desktopApi || saving}
                onChange={(event) => void save({ [key]: event.target.checked })}
                type="checkbox"
              />
            </label>
          </div>
        ))}
      </div>
      <FeedbackBubble
        message={failed ? t.terminalInteractionSaveFailed : null}
        sourceKey="settings.terminal.interaction"
        tone="error"
      />
    </section>
  )
}
