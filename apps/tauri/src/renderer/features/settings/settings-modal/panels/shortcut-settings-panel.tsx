import { useState } from 'react'
import {
  splitPaneShortcutsForPlatform,
  terminalFindShortcutForPlatform
} from '../../../../components/terminal-view-utils'
import type { LocaleMessages } from '../../../../i18n'
import { DropdownSelect } from '../../../common/dropdown-select'
import { SelectionControl } from '../../../common/selection-control'
import {
  readTabShortcut,
  saveTabShortcut,
  type ShortcutChoice,
  type TabShortcut
} from '../../../layout/use-workspace-tab-shortcuts'
import { useSettingsModalContext } from '../context'
import './shortcut-settings-panel.css'

export function ShortcutSettingsPanel() {
  const { t } = useSettingsModalContext<{ t: LocaleMessages }>()
  const platform = window.fileterm?.platform
  const mac = platform === 'darwin'
  const desktop = mac || platform === 'win32' || platform === 'linux'
  const split = splitPaneShortcutsForPlatform(platform)
  const [choices, setChoices] = useState(() => ({
    newTab: readTabShortcut('newTab'),
    numbers: readTabShortcut('numbers'),
    cycle: readTabShortcut('cycle'),
    adjacent: readTabShortcut('adjacent'),
    angles: readTabShortcut('angles')
  }))
  const [failed, setFailed] = useState(false)

  function change(name: TabShortcut, value: ShortcutChoice) {
    try {
      saveTabShortcut(name, value)
      setChoices((current) => ({ ...current, [name]: value }))
      setFailed(false)
    } catch {
      setFailed(true)
    }
  }

  const toggle = (name: TabShortcut, label: string, keys: string) => (
    <label className="advanced-toggle-row shortcut-row">
      <SelectionControl
        type="checkbox"
        checked={choices[name] !== 'off'}
        onChange={(event) => change(name, event.target.checked ? 'default' : 'off')}
      />
      <span className="advanced-toggle-name">{label}</span>
      <kbd>{keys}</kbd>
    </label>
  )
  const reference = (label: string, keys: string) => (
    <div className="advanced-toggle-row shortcut-row">
      <span className="advanced-toggle-name">{label}</span>
      <kbd>{keys}</kbd>
    </div>
  )

  return (
    <div className="settings-panel">
      <section className="settings-section">
        <h3>{t.shortcutTabs}</h3>
        <p className="settings-tools-hint">{t.shortcutTabsHint}</p>
        <div className="advanced-toggle-list">
          {desktop && (
            <div className="advanced-toggle-row shortcut-row">
              <span className="advanced-toggle-name">{t.newTab}</span>
              <DropdownSelect
                ariaLabel={t.newTab}
                value={choices.newTab}
                options={[
                  { value: 'default', label: mac ? '⌘T' : 'Ctrl+Shift+T' },
                  ...(mac ? [{ value: 'shift', label: '⇧⌘T' }] : []),
                  { value: 'off', label: t.disabled }
                ]}
                onChange={(value) => change('newTab', value === 'off' || value === 'shift' ? value : 'default')}
              />
            </div>
          )}
          {toggle('numbers', t.shortcutNumbers, mac ? '⌘1–9' : platform === 'win32' ? 'Alt+1–9' : 'Ctrl+1–9')}
          {mac && toggle('angles', t.shortcutAngles, '⌘< / ⌘>')}
          {toggle('adjacent', t.shortcutAdjacent, mac ? '⌘⌥← / ⌘⌥→' : 'Ctrl+PageUp / Ctrl+PageDown')}
          {toggle('cycle', t.shortcutCycle, 'Ctrl+Tab / Ctrl+Shift+Tab')}
        </div>
        {failed && <p role="alert">{t.shortcutSaveError}</p>}
      </section>
      <section className="settings-section">
        <h3>{t.shortcutReference}</h3>
        <div className="advanced-toggle-list">
          {reference(t.shortcutClose, split.closePane)}
          {desktop && reference(t.shortcutQuit, mac ? '⌘Q' : 'Alt+F4')}
          {reference(t.copy, mac ? '⌘C' : 'Ctrl+Shift+C')}
          {reference(t.paste, mac ? '⌘V' : 'Ctrl+Shift+V')}
          {reference(t.find, terminalFindShortcutForPlatform(platform))}
          {reference(t.splitVertically, split.vertical)}
          {reference(t.splitHorizontally, split.horizontal)}
          {reference(t.terminalZoomIn, mac ? '⌘+' : 'Ctrl+Shift++')}
          {reference(t.terminalZoomOut, mac ? '⌘−' : 'Ctrl+Shift+−')}
          {reference(t.terminalZoomReset, mac ? '⌘0' : 'Ctrl+0')}
        </div>
      </section>
    </div>
  )
}
