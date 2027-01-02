import { Input } from '../../../../components/common/input/input'
import { AlignedLabel } from '../../../../components/common/icon-label/icon-label'
import { useState, type Dispatch, type SetStateAction } from 'react'
import type {
  FileTermDesktopApi,
  LocalTerminalPlatform,
  LocalTerminalShellOption,
  LocalTerminalShellPreferences
} from '@fileterm/core'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import { AppIcon } from '../../../common/app-icon'
import { SelectionControl } from '../../../common/selection-control'
import { DropdownSelect } from '../../../common/dropdown-select'
import { StableButtonContent } from '../../../common/stable-button-content'
import { formatMessage, type LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
import { TerminalInteractionSettingsSection } from './terminal-interaction-settings-section'
import { TerminalDisplaySettingsSection } from './terminal-display-settings-section'

type LocalTerminalShellConfig = {
  platform: LocalTerminalPlatform
  labelKey: keyof LocaleMessages
  hintKey: keyof LocaleMessages
  placeholder: string
}

type LocalTerminalSettingsPanelContext = {
  t: LocaleMessages
  desktopApi: FileTermDesktopApi | undefined
  currentLocalTerminalPlatform: LocalTerminalPlatform | null
  isLoadingLocalTerminalShellOptions: boolean
  localTerminalShellOptions: LocalTerminalShellOption[]
  setLocalTerminalShellScanVersion: Dispatch<SetStateAction<number>>
  isSavingLocalTerminalShells: boolean
  currentLocalTerminalShellConfig: LocalTerminalShellConfig | null
  currentLocalTerminalShellOptions: Array<{ value: string; label: string }>
  localTerminalShellDrafts: LocalTerminalShellPreferences
  updateLocalTerminalShellDraft(platform: LocalTerminalPlatform, value: string): void
  localTerminalShellError: string | null
  localTerminalShellsDirty: boolean
  saveLocalTerminalShells(): void
  localTerminalShellMessage: string | null
}

export function LocalTerminalSettingsPanel({ showCommands = false }: { showCommands?: boolean }) {
  const {
    t,
    desktopApi,
    currentLocalTerminalPlatform,
    isLoadingLocalTerminalShellOptions,
    localTerminalShellOptions,
    setLocalTerminalShellScanVersion,
    isSavingLocalTerminalShells,
    currentLocalTerminalShellConfig,
    currentLocalTerminalShellOptions,
    localTerminalShellDrafts,
    updateLocalTerminalShellDraft,
    localTerminalShellError,
    localTerminalShellsDirty,
    saveLocalTerminalShells,
    localTerminalShellMessage
  } = useSettingsModalContext<LocalTerminalSettingsPanelContext>()

  const [savingCommands, setSavingCommands] = useState(false)
  const [commandsError, setCommandsError] = useState(false)

  const saveShowCommands = async (checked: boolean) => {
    if (!desktopApi || savingCommands) return
    setSavingCommands(true)
    setCommandsError(false)
    try {
      await desktopApi.setUiPreferences({ showLocalTerminalCommands: checked })
    } catch {
      setCommandsError(true)
    } finally {
      setSavingCommands(false)
    }
  }

  return (
    <div className="settings-panel">
      <TerminalDisplaySettingsSection />
      <TerminalInteractionSettingsSection />
      <section className="settings-section">
        <h3>{t.localTerminalSettings}</h3>
        <div className="overview-preference-list" aria-busy={savingCommands}>
          <div className="overview-preference-row overview-preference-row--static">
            <span className="overview-preference-copy">
              <strong>{t.showLocalTerminalCommands}</strong>
              <p>{t.showLocalTerminalCommandsHint}</p>
            </span>
            <label className="command-toggle overview-preference-toggle">
              <SelectionControl
                aria-label={t.showLocalTerminalCommands}
                checked={showCommands}
                disabled={!desktopApi || savingCommands}
                onChange={(event) => void saveShowCommands(event.currentTarget.checked)}
                type="checkbox"
              />
            </label>
          </div>
        </div>
        <FeedbackBubble
          message={commandsError ? t.showLocalTerminalCommandsSaveFailed : null}
          sourceKey="settings.local-terminal.commands"
          tone="error"
        />
        <p className="settings-tools-hint">{t.localTerminalSettingsHint}</p>

        <div
          aria-busy={isSavingLocalTerminalShells}
          className="local-terminal-shell-detection"
          inert={isSavingLocalTerminalShells}
        >
          <div className="local-terminal-shell-detection-copy">
            <strong>
              {currentLocalTerminalPlatform
                ? isLoadingLocalTerminalShellOptions
                  ? t.localTerminalShellDetecting
                  : formatMessage(t.localTerminalShellDetectionSummary, {
                      count: localTerminalShellOptions.length
                    })
                : t.localTerminalShellDetectionDesktopOnly}
            </strong>
            <p>{t.localTerminalShellDetectionHint}</p>
          </div>
          <button
            className="flat-button compact"
            disabled={!desktopApi || isLoadingLocalTerminalShellOptions}
            onClick={() => setLocalTerminalShellScanVersion((version) => version + 1)}
            type="button"
          >
            <AppIcon name="refresh" size={14} />
            <AlignedLabel alignTo="button">{t.localTerminalShellDetect}</AlignedLabel>
          </button>
        </div>

        <div
          aria-busy={isSavingLocalTerminalShells}
          className="local-terminal-shell-list"
          inert={isSavingLocalTerminalShells}
        >
          {currentLocalTerminalShellConfig ? (
            <div className="local-terminal-shell-card">
              <div className="local-terminal-shell-card-heading">
                <div>
                  <strong>{t[currentLocalTerminalShellConfig.labelKey]}</strong>
                  <p>{t[currentLocalTerminalShellConfig.hintKey]}</p>
                </div>
                <span className="local-terminal-shell-current-badge">{t.localTerminalShellCurrentPlatform}</span>
              </div>
              <div className="local-terminal-shell-control-row">
                <label className="local-terminal-shell-input-label">
                  <span>{t.localTerminalShellExecutable}</span>
                  <Input
                    sizeVariant="embedded"
                    aria-label={`${t[currentLocalTerminalShellConfig.labelKey]} · ${t.localTerminalShellExecutable}`}
                    disabled={!desktopApi}
                    onChange={(event) =>
                      updateLocalTerminalShellDraft(currentLocalTerminalShellConfig.platform, event.target.value)
                    }
                    placeholder={currentLocalTerminalShellConfig.placeholder}
                    spellCheck={false}
                    value={localTerminalShellDrafts[currentLocalTerminalShellConfig.platform]}
                  />
                </label>
                <DropdownSelect
                  ariaLabel={`${t[currentLocalTerminalShellConfig.labelKey]} ${t.localTerminalShellSelectPlaceholder}`}
                  className="local-terminal-shell-select"
                  disabled={!desktopApi || currentLocalTerminalShellOptions.length === 0}
                  onChange={(value) => updateLocalTerminalShellDraft(currentLocalTerminalShellConfig.platform, value)}
                  options={currentLocalTerminalShellOptions}
                  placeholder={t.localTerminalShellSelectPlaceholder}
                  value={localTerminalShellDrafts[currentLocalTerminalShellConfig.platform]}
                />
              </div>
              <p className="local-terminal-shell-input-hint">{t.localTerminalShellExecutableHint}</p>
              <button
                className="flat-button compact local-terminal-shell-reset"
                disabled={!desktopApi}
                onClick={() => updateLocalTerminalShellDraft(currentLocalTerminalShellConfig.platform, '')}
                type="button"
              >
                <AppIcon name="refresh" size={13} />
                <AlignedLabel alignTo="button">{t.localTerminalShellReset}</AlignedLabel>
              </button>
            </div>
          ) : (
            <p className="local-terminal-shell-empty">{t.localTerminalShellDetectionDesktopOnly}</p>
          )}
        </div>

        <FeedbackBubble message={localTerminalShellError} sourceKey="settings.local-terminal.error" tone="error" />
        <div className="local-terminal-shell-actions">
          <button
            aria-busy={isSavingLocalTerminalShells}
            className="primary-button compact"
            disabled={!desktopApi || isSavingLocalTerminalShells || !localTerminalShellsDirty}
            onClick={saveLocalTerminalShells}
            type="button"
          >
            <StableButtonContent
              busy={isSavingLocalTerminalShells}
              icon={<AppIcon name="save" size={14} />}
              label={t.localTerminalShellSave}
            />
          </button>
          <FeedbackBubble
            message={localTerminalShellMessage}
            sourceKey="settings.local-terminal.success"
            tone="success"
          />
        </div>
      </section>
    </div>
  )
}
