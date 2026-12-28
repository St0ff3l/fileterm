import { useState, type KeyboardEvent } from 'react'
import {
  defaultShortcuts,
  formatShortcut,
  isNativeShortcut,
  saveShortcut,
  shortcutFromEvent,
  shortcutLabel,
  type ShortcutAction
} from '../../../../app/keyboard-shortcuts'
import { Button } from '../../../../components/common/button/button'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import { AlignedLabel } from '../../../../components/common/icon-label/icon-label'
import type { LocaleMessages } from '../../../../i18n'
import { AppIcon } from '../../../common/app-icon'
import { useSettingsModalContext } from '../context'
import './shortcut-settings-panel.css'

export function ShortcutSettingsPanel() {
  const { t } = useSettingsModalContext<{ t: LocaleMessages }>()
  const platform = window.fileterm?.platform
  const defaults = defaultShortcuts(platform)
  const [{ recording, feedback }, setEditor] = useState<{
    recording?: ShortcutAction
    feedback?: { id: number; message: string; tone: 'warning' | 'error' }
  }>({})
  const labels: Record<ShortcutAction, string> = {
    newTab: t.newTab,
    numbers: t.shortcutNumbers,
    anglePrevious: t.shortcutAngles + ' · ' + t.shortcutPrevious,
    angleNext: t.shortcutAngles + ' · ' + t.shortcutNext,
    previous: t.shortcutPrevious,
    next: t.shortcutNext,
    cycleNext: t.shortcutCycle + ' · ' + t.shortcutNext,
    cyclePrevious: t.shortcutCycle + ' · ' + t.shortcutPrevious,
    close: t.shortcutClose,
    quit: t.shortcutQuit,
    copy: t.copy,
    paste: t.paste,
    find: t.find,
    splitVertical: t.splitVertically,
    splitHorizontal: t.splitHorizontally,
    zoomIn: t.terminalZoomIn,
    zoomOut: t.terminalZoomOut,
    zoomReset: t.terminalZoomReset
  }

  function notify(message: string, tone: 'warning' | 'error' = 'warning') {
    setEditor((current) => ({ ...current, feedback: { id: (current.feedback?.id ?? 0) + 1, message, tone } }))
  }

  function change(action: ShortcutAction, binding: string) {
    try {
      const conflict = saveShortcut(action, binding, platform)
      if (conflict)
        return notify(
          conflict === 'invalid' ? t.shortcutInvalid : t.shortcutConflict.replace('{action}', labels[conflict])
        )
      setEditor({})
    } catch {
      notify(t.shortcutSaveError, 'error')
    }
  }

  function record(action: ShortcutAction, event: KeyboardEvent<HTMLButtonElement>) {
    if (recording !== action) return
    if (event.key === 'Tab' && !event.ctrlKey && !event.metaKey && !event.altKey) return
    event.preventDefault()
    event.stopPropagation()
    if (
      event.repeat ||
      event.nativeEvent.isComposing ||
      ['Meta', 'Control', 'Alt', 'Shift', 'AltGraph'].includes(event.key)
    )
      return
    if (event.key === 'Escape') return setEditor({})
    if (event.key === 'Backspace') return change(action, isNativeShortcut(action, platform) ? defaults[action] : '')
    const chord = shortcutFromEvent(event.nativeEvent, action === 'numbers')
    if (!chord) return notify(t.shortcutInvalid)
    change(action, chord)
  }

  function keyButton(action: ShortcutAction) {
    const active = recording === action
    const value = shortcutLabel(action, platform)
    const text = active ? (action === 'numbers' ? t.shortcutRecordNumber : t.shortcutRecord) : value || t.disabled
    const reset = t.shortcutReset + ' · ' + labels[action]
    return (
      <div key={action} className="shortcut-binding">
        <Button
          aria-label={labels[action] + ' · ' + text}
          aria-pressed={active}
          className="shortcut-key"
          data-shortcut={action}
          title={labels[action]}
          variant="secondary"
          onClick={(event) => {
            event.currentTarget.focus()
            setEditor(active ? {} : { recording: action })
          }}
          onBlur={() => {
            if (active) setEditor({})
          }}
          onKeyDown={(event) => record(action, event)}
        >
          {!active && value ? (
            <AlignedLabel as="kbd" alignTo="button">
              {value}
            </AlignedLabel>
          ) : (
            text
          )}
        </Button>
        {value !== formatShortcut(defaults[action]) && (
          <Button
            aria-label={reset}
            title={reset}
            data-shortcut-reset={action}
            size="compact"
            variant="ghost"
            icon={<AppIcon name="rotate-ccw" size={14} />}
            onClick={() => change(action, defaults[action])}
          />
        )}
      </div>
    )
  }

  function row(action: ShortcutAction, label = labels[action], second?: ShortcutAction) {
    if (!defaults[action]) return null
    return (
      <div className="advanced-toggle-row shortcut-row">
        <span className="advanced-toggle-name">{label}</span>
        {keyButton(action)}
        {second && keyButton(second)}
      </div>
    )
  }

  return (
    <div className="settings-panel">
      <FeedbackBubble
        eventId={feedback?.id}
        message={feedback?.message}
        sourceKey="settings.shortcuts"
        tone={feedback?.tone}
      />
      <section className="settings-section">
        <h3>{t.shortcutTabs}</h3>
        <p className="settings-tools-hint">
          {t.shortcutRecordHint} {t.shortcutTabsHint}
        </p>
        <div className="advanced-toggle-list">
          {row('newTab')}
          {row('numbers')}
          {row('anglePrevious', t.shortcutAngles, 'angleNext')}
          {row('previous', t.shortcutAdjacent, 'next')}
          {row('cycleNext', t.shortcutCycle, 'cyclePrevious')}
        </div>
      </section>
      <section className="settings-section">
        <h3>{t.shortcutReference}</h3>
        {defaults.quit && (
          <p className="settings-tools-hint">
            {t.shortcutNative.replace('{keys}', platform === 'darwin' ? '⌘Q / ⌘W / ⌘C / ⌘V' : 'Alt+F4')}
          </p>
        )}
        <div className="advanced-toggle-list">
          {row('close')}
          {row('quit')}
          {row('copy')}
          {row('paste')}
          {row('find')}
          {row('splitVertical')}
          {row('splitHorizontal')}
          {row('zoomIn')}
          {row('zoomOut')}
          {row('zoomReset')}
        </div>
      </section>
    </div>
  )
}
