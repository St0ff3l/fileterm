import { Input } from '../../components/common/input/input'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { useCallback, useEffect, useMemo, useRef, useState, type KeyboardEvent } from 'react'
import type { CommandExecutionOptions, TerminalCommandHistoryEntry, WorkspaceTab } from '@fileterm/core'
import { APP_EVENT, dispatchAppEvent } from '../../lib/app-events'
import { t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { SelectionControl } from '../common/selection-control'
import { SessionSendTargetPicker } from '../common/session-send-target-picker'
import type { SendScope, SessionSendTarget } from '../common/session-send-targets'
import { summarizeSendTarget } from '../common/session-send-targets'
import { createTerminalModifierTapTracker } from './terminal-modifier-tap'
import { CommandHistoryWriter } from './command-history-writer'

type DockPanel = 'history' | 'options' | null

type DockPreferences = {
  clearAfterSend: boolean
  rememberSendTarget: boolean
}

const HISTORY_LIMIT = 40
const DEFAULT_PREFERENCES: DockPreferences = {
  clearAfterSend: true,
  rememberSendTarget: false
}

function preferencesStorageKey(profileId: string) {
  return `terminal-dock.preferences:${profileId}`
}

function normalizePreferences(value: Partial<DockPreferences> | null | undefined): DockPreferences {
  return {
    clearAfterSend: value?.clearAfterSend ?? DEFAULT_PREFERENCES.clearAfterSend,
    rememberSendTarget: value?.rememberSendTarget ?? DEFAULT_PREFERENCES.rememberSendTarget
  }
}

function formatHistoryTime(timestamp: number) {
  const date = new Date(timestamp)
  return date.toLocaleTimeString([], { hour: '2-digit', minute: '2-digit' })
}

export function TerminalDock({
  activeTab,
  connected,
  sendScope,
  selectedTabIds,
  sendTargets,
  onSendCommand,
  onSendScopeChange,
  onSelectedTabIdsChange,
  onReconnect
}: {
  activeTab: WorkspaceTab
  connected: boolean
  sendScope: SendScope
  selectedTabIds: string[]
  sendTargets: SessionSendTarget[]
  onSendCommand(
    command: string,
    options?: CommandExecutionOptions,
    scope?: SendScope,
    selectedTabIds?: string[]
  ): Promise<void>
  onSendScopeChange(scope: SendScope, rememberSelection: boolean): void
  onSelectedTabIdsChange(tabIds: string[], rememberSelection: boolean): void
  onReconnect?(): void | Promise<void>
}) {
  const [command, setCommand] = useState('')
  const [panel, setPanel] = useState<DockPanel>(null)
  const [history, setHistory] = useState<TerminalCommandHistoryEntry[]>([])
  const historyRef = useRef<TerminalCommandHistoryEntry[]>([])
  const historyWriter = useRef(new CommandHistoryWriter())
  const historyVersion = useRef(0)
  const historyTab = useRef(activeTab.id)
  historyTab.current = activeTab.id
  const historyProfile = useRef(activeTab.profileId)
  if (historyProfile.current !== activeTab.profileId) {
    historyProfile.current = activeTab.profileId
    historyVersion.current += 1
    historyRef.current = []
  }
  const publishHistory = (next: TerminalCommandHistoryEntry[]) => {
    historyRef.current = next
    setHistory(next)
  }
  const [preferences, setPreferences] = useState<DockPreferences>(DEFAULT_PREFERENCES)
  const inputRef = useRef<HTMLTextAreaElement | null>(null)
  const rootRef = useRef<HTMLElement | null>(null)
  useEffect(() => {
    const dock = rootRef.current
    const terminal = dock?.parentElement
    if (!dock || !terminal) return
    const update = () => {
      const reserved = Math.ceil(terminal.getBoundingClientRect().bottom - dock.getBoundingClientRect().top) + 4
      terminal.style.setProperty('--terminal-dock-reserved-height', `${reserved}px`)
    }
    update()
    const observer = new ResizeObserver(update)
    observer.observe(dock)
    return () => {
      observer.disconnect()
      terminal.style.removeProperty('--terminal-dock-reserved-height')
    }
  }, [])

  const isReconnectingRef = useRef(false)
  const reconnectFeedbackTimerRef = useRef<number | null>(null)
  const [reconnectFeedbackVisible, setReconnectFeedbackVisible] = useState(false)
  const focusTerminal = useCallback(() => {
    dispatchAppEvent(APP_EVENT.focusTerminal, activeTab.id)
  }, [activeTab.id])

  useEffect(() => {
    return () => {
      if (reconnectFeedbackTimerRef.current !== null) {
        window.clearTimeout(reconnectFeedbackTimerRef.current)
      }
    }
  }, [])

  const persistHistory = (
    profile: string,
    expected: TerminalCommandHistoryEntry[],
    next: TerminalCommandHistoryEntry[],
    afterSend: boolean
  ) => {
    const api = window.fileterm
    const current = historyProfile.current === profile
    const version = current ? ++historyVersion.current : -1
    if (current) publishHistory(next)
    const report = (message: string) => dispatchAppEvent(APP_EVENT.commandHistoryError, message)
    if (!api?.compareAndSetTerminalCommandHistory || !api.getTerminalCommandHistory) {
      report(afterSend ? t.commandHistorySentNotSaved : t.commandHistorySaveFailed)
      if (current) publishHistory(expected)
      return
    }
    void historyWriter.current
      .save(api, profile, expected, next)
      .then(async (result) => {
        if (result.saved) return
        if (historyProfile.current === profile && historyVersion.current === version) publishHistory(result.current)
        report(afterSend ? t.commandHistorySentNotSaved : t.commandHistoryChanged)
      })
      .catch(async () => {
        report(afterSend ? t.commandHistorySentNotSaved : t.commandHistorySaveFailed)
        if (historyProfile.current !== profile || historyVersion.current !== version) return
        try {
          const restored = await api.getTerminalCommandHistory(profile)
          if (historyProfile.current === profile && historyVersion.current === version) publishHistory(restored)
        } catch {
          if (historyProfile.current === profile && historyVersion.current === version) publishHistory(expected)
        }
      })
  }

  useEffect(() => {
    let canceled = false
    const version = historyVersion.current
    publishHistory([])

    async function loadHistory() {
      const desktopApi = window.fileterm
      if (!desktopApi?.getTerminalCommandHistory) {
        return
      }

      const storedHistory = await desktopApi.getTerminalCommandHistory(activeTab.profileId)
      if (!canceled && version === historyVersion.current) {
        publishHistory(storedHistory)
      }
    }

    void loadHistory().catch(() => {
      if (!canceled && version === historyVersion.current)
        dispatchAppEvent(APP_EVENT.commandHistoryError, t.commandHistorySaveFailed)
    })

    return () => {
      canceled = true
    }
  }, [activeTab.profileId])

  useEffect(() => {
    if (!panel) return

    function handleClickOutside(event: MouseEvent) {
      const target = event.target as Node
      const clickedInsideDock = rootRef.current && rootRef.current.contains(target)
      const clickedInsideDropdown =
        (target as HTMLElement).closest && (target as HTMLElement).closest('.custom-select-dropdown')

      if (!clickedInsideDock && !clickedInsideDropdown) {
        setPanel(null)
      }
    }

    document.addEventListener('mousedown', handleClickOutside)
    return () => {
      document.removeEventListener('mousedown', handleClickOutside)
    }
  }, [panel])

  const handleToggleConnection = async () => {
    if (!window.fileterm || activeTab.status === 'connecting' || isReconnectingRef.current) return
    if (connected) {
      await window.fileterm.disconnectTab(activeTab.id)
    } else {
      isReconnectingRef.current = true
      try {
        await window.fileterm.reconnectTab(activeTab.id)
      } finally {
        isReconnectingRef.current = false
      }
    }
  }

  const [historySearch, setHistorySearch] = useState('')
  const [activeHistoryIndex, setActiveHistoryIndex] = useState(0)
  const [activeTokenIndex, setActiveTokenIndex] = useState(0)
  const historySearchInputRef = useRef<HTMLInputElement | null>(null)

  const filteredHistory = useMemo(() => {
    if (!historySearch.trim()) {
      return history
    }
    const q = historySearch.toLowerCase()
    return history.filter((entry) => entry.command.toLowerCase().includes(q))
  }, [history, historySearch])

  useEffect(() => {
    setActiveHistoryIndex((prev) => {
      if (filteredHistory.length === 0) return 0
      return Math.min(prev, filteredHistory.length - 1)
    })
  }, [filteredHistory.length])

  useEffect(() => {
    setActiveTokenIndex(0)
  }, [activeHistoryIndex])

  useEffect(() => {
    if (panel === 'history') {
      setHistorySearch('')
      setActiveHistoryIndex(0)
      setActiveTokenIndex(0)
      historySearchInputRef.current?.focus()
      document.body.setAttribute('data-history-open', 'true')
    } else {
      document.body.removeAttribute('data-history-open')
    }
    return () => {
      document.body.removeAttribute('data-history-open')
    }
  }, [panel])

  useEffect(() => {
    const modifierTap = createTerminalModifierTapTracker()
    const isEventInTerminalZone = (target: EventTarget | null) => {
      if (!(target instanceof Node)) {
        return false
      }

      const terminalArea = rootRef.current?.parentElement
      return Boolean(terminalArea && terminalArea.contains(target))
    }

    const handleModifierKeyDown = (event: globalThis.KeyboardEvent) => {
      if (isEventInTerminalZone(event.target) || panel === 'history') modifierTap.keyDown(event)
      else modifierTap.reset()
    }
    const handleModifierKeyUp = (event: globalThis.KeyboardEvent) => {
      if (!isEventInTerminalZone(event.target) && panel !== 'history') {
        modifierTap.reset()
        return
      }
      if (!modifierTap.keyUp(event)) return
      event.preventDefault()
      if (document.activeElement === inputRef.current || document.activeElement === historySearchInputRef.current) {
        inputRef.current?.blur()
        historySearchInputRef.current?.blur()
        focusTerminal()
      } else if (panel === 'history') {
        historySearchInputRef.current?.focus()
      } else {
        inputRef.current?.focus()
      }
    }

    const handleGlobalKeyDown = (event: globalThis.KeyboardEvent) => {
      const eventInTerminalZone = isEventInTerminalZone(event.target)
      if (!eventInTerminalZone && panel !== 'history') {
        return
      }

      if (panel === 'history') {
        if (event.key === 'Escape') {
          event.preventDefault()
          setPanel(null)
          focusTerminal()
          return
        }

        if (event.key === 'ArrowUp') {
          event.preventDefault()
          if (filteredHistory.length > 0) {
            setActiveHistoryIndex((prev) => (prev - 1 + filteredHistory.length) % filteredHistory.length)
          }
          return
        }

        if (event.key === 'ArrowDown') {
          event.preventDefault()
          if (filteredHistory.length > 0) {
            setActiveHistoryIndex((prev) => (prev + 1) % filteredHistory.length)
          }
          return
        }

        if (event.key === 'ArrowLeft') {
          event.preventDefault()
          const targetItem = filteredHistory[activeHistoryIndex]
          if (targetItem) {
            const tokens = targetItem.command.split(/\s+/).filter(Boolean)
            if (tokens.length > 0) {
              setActiveTokenIndex((prev) => (prev - 1 + tokens.length) % tokens.length)
            }
          }
          return
        }

        if (event.key === 'ArrowRight') {
          event.preventDefault()
          const targetItem = filteredHistory[activeHistoryIndex]
          if (targetItem) {
            const tokens = targetItem.command.split(/\s+/).filter(Boolean)
            if (tokens.length > 0) {
              setActiveTokenIndex((prev) => (prev + 1) % tokens.length)
            }
          }
          return
        }

        if (event.key === 'Enter') {
          if (event.isComposing) {
            return
          }
          event.preventDefault()
          const targetItem = filteredHistory[activeHistoryIndex]
          if (targetItem) {
            const tokens = targetItem.command.split(/\s+/).filter(Boolean)
            const selectedToken = tokens[activeTokenIndex]
            if (selectedToken) {
              setCommand((prev) => {
                const trimmed = prev.trim()
                return trimmed ? `${trimmed} ${selectedToken}` : selectedToken
              })
              setPanel(null)
              focusTerminal()
            }
          }
          return
        }
      }
    }
    window.addEventListener('keydown', handleModifierKeyDown, true)
    window.addEventListener('keyup', handleModifierKeyUp, true)
    window.addEventListener('blur', modifierTap.reset)
    window.addEventListener('keydown', handleGlobalKeyDown)
    return () => {
      window.removeEventListener('keydown', handleModifierKeyDown, true)
      window.removeEventListener('keyup', handleModifierKeyUp, true)
      window.removeEventListener('blur', modifierTap.reset)
      window.removeEventListener('keydown', handleGlobalKeyDown)
    }
  }, [panel, filteredHistory, activeHistoryIndex, activeTokenIndex, focusTerminal])

  useEffect(() => {
    let canceled = false

    async function loadPreferences() {
      const raw = await window.fileterm?.getUiStateItem?.(preferencesStorageKey(activeTab.profileId))
      if (!raw || canceled) {
        if (!canceled) {
          setPreferences(DEFAULT_PREFERENCES)
        }
        return
      }

      try {
        const parsed = JSON.parse(raw) as Partial<DockPreferences>
        if (!canceled) {
          setPreferences(normalizePreferences(parsed))
        }
      } catch {
        if (!canceled) {
          setPreferences(DEFAULT_PREFERENCES)
        }
      }
    }

    void loadPreferences()

    return () => {
      canceled = true
    }
  }, [activeTab.profileId])

  const updatePreferences = (updater: (prev: DockPreferences) => DockPreferences) => {
    setPreferences((prev) => {
      const next = updater(prev)
      void window.fileterm?.setUiStateItem?.(preferencesStorageKey(activeTab.profileId), JSON.stringify(next))
      return next
    })
  }

  const canSend = connected && activeTab.sessionType === 'ssh' && command.trim().length > 0
  const activeTargetSummary = summarizeSendTarget(sendScope, selectedTabIds, sendTargets, t.commandSendCurrent)

  const sendCommand = async (nextCommand: string, scopeOverride?: SendScope): Promise<boolean> => {
    const trimmed = nextCommand.trim()
    if (!trimmed || activeTab.sessionType !== 'ssh' || !connected) {
      return false
    }

    const profile = activeTab.profileId
    const tabId = activeTab.id
    const initialHistory = historyRef.current
    try {
      if (scopeOverride) {
        await onSendCommand(trimmed, undefined, scopeOverride, [])
      } else {
        await onSendCommand(trimmed)
      }
    } catch {
      // The workspace reports the failure. Keep the draft and history unchanged.
      return false
    }

    const now = Date.now()
    const expected = historyProfile.current === profile ? historyRef.current : initialHistory
    const next = [{ command: trimmed, createdAt: now }, ...expected.filter((entry) => entry.command !== trimmed)].slice(
      0,
      HISTORY_LIMIT
    )
    persistHistory(profile, expected, next, true)

    if (historyProfile.current === profile && historyTab.current === tabId) {
      if (preferences.clearAfterSend) setCommand((current) => (current === command ? '' : current))
      setPanel(null)
      window.requestAnimationFrame(() => inputRef.current?.focus())
    }
    return true
  }

  const handleInputKeyDown = (event: KeyboardEvent<HTMLTextAreaElement>) => {
    if (event.key === 'Escape') {
      if (panel) {
        event.preventDefault()
        setPanel(null)
        return
      }
      if (command) {
        event.preventDefault()
        setCommand('')
      }
      return
    }

    if (event.key === 'Enter' && !event.shiftKey) {
      if (event.nativeEvent.isComposing) {
        return
      }
      event.preventDefault()
      if (!connected && activeTab.status !== 'connecting' && onReconnect && !isReconnectingRef.current) {
        isReconnectingRef.current = true
        setReconnectFeedbackVisible(true)
        if (reconnectFeedbackTimerRef.current !== null) {
          window.clearTimeout(reconnectFeedbackTimerRef.current)
        }
        reconnectFeedbackTimerRef.current = window.setTimeout(() => {
          reconnectFeedbackTimerRef.current = null
          setReconnectFeedbackVisible(false)
        }, 1200)
        void Promise.resolve(onReconnect()).finally(() => {
          isReconnectingRef.current = false
        })
        return
      }
      if (canSend) {
        void sendCommand(command)
      }
    }
  }

  const handleHistoryAction = async (cmd: string, actionIndex: number) => {
    if (actionIndex === 0) {
      setPanel(null)
      await sendCommand(cmd)
    } else if (actionIndex === 1) {
      setCommand(cmd)
      setPanel(null)
      window.requestAnimationFrame(() => inputRef.current?.focus())
    } else if (actionIndex === 2) {
      const expected = historyRef.current
      const next = expected.filter((entry) => entry.command !== cmd)
      persistHistory(activeTab.profileId, expected, next, false)
    }
  }

  const activeItemRef = useRef<HTMLDivElement | null>(null)

  useEffect(() => {
    if (panel === 'history' && activeItemRef.current) {
      activeItemRef.current.scrollIntoView({ block: 'nearest' })
    }
  }, [activeHistoryIndex, panel])

  const renderHistoryPanel = () => (
    <div className="terminal-dock-panel terminal-dock-history">
      <div className="terminal-dock-history-list">
        {filteredHistory.length ? (
          filteredHistory.map((entry, index) => {
            const isActive = activeHistoryIndex === index
            const tokens = entry.command.split(/\s+/).filter(Boolean)
            return (
              <div
                key={`${entry.createdAt}-${entry.command}`}
                ref={isActive ? activeItemRef : undefined}
                className={`terminal-dock-history-wrapper ${isActive ? 'is-active' : ''}`}
                onClick={() => {
                  setActiveHistoryIndex(index)
                  setActiveTokenIndex(0)
                }}
                onDoubleClick={() => {
                  void handleHistoryAction(entry.command, 0)
                }}
              >
                <div className="terminal-dock-history-left">
                  <code>
                    {isActive
                      ? tokens.map((token, tokenIdx) => (
                          <span
                            key={tokenIdx}
                            className={`history-token ${activeTokenIndex === tokenIdx ? 'is-selected' : ''}`}
                            onClick={(e) => {
                              e.stopPropagation()
                              setCommand((prev) => {
                                const trimmed = prev.trim()
                                return trimmed ? `${trimmed} ${token}` : token
                              })
                              setPanel(null)
                              focusTerminal()
                            }}
                          >
                            {token}
                          </span>
                        ))
                      : entry.command}
                  </code>
                </div>
                <div className="terminal-dock-history-right">
                  <span className="terminal-dock-history-time">{formatHistoryTime(entry.createdAt)}</span>
                  <div className="terminal-dock-history-actions">
                    <button
                      className="terminal-dock-action-btn btn-play"
                      type="button"
                      title={t.send}
                      onClick={(e) => {
                        e.stopPropagation()
                        void handleHistoryAction(entry.command, 0)
                      }}
                    >
                      <AppIcon name="play" />
                    </button>
                    <button
                      className="terminal-dock-action-btn terminal-dock-copy-btn btn-copy"
                      type="button"
                      title={t.copy}
                      onClick={(e) => {
                        e.stopPropagation()
                        void handleHistoryAction(entry.command, 1)
                      }}
                    >
                      <AppIcon name="copy" size={15} strokeWidth={2.1} />
                    </button>
                    <button
                      className="terminal-dock-action-btn btn-delete"
                      type="button"
                      title={t.clear}
                      onClick={(e) => {
                        e.stopPropagation()
                        void handleHistoryAction(entry.command, 2)
                      }}
                    >
                      <AppIcon name="trash" />
                    </button>
                  </div>
                </div>
              </div>
            )
          })
        ) : (
          <div className="terminal-dock-empty">{t.terminalDockHistoryEmpty}</div>
        )}
      </div>
      <div className="terminal-dock-history-footer">
        <span className="terminal-dock-history-hint">{t.terminalDockHistoryInsertHint}</span>
        <button
          className="terminal-dock-clear-btn"
          type="button"
          onClick={() => {
            persistHistory(activeTab.profileId, historyRef.current, [], false)
          }}
        >
          <AlignedLabel alignTo="button">{t.terminalDockClearList}</AlignedLabel>
        </button>
      </div>
      <div className="terminal-dock-history-search-wrapper">
        <Input
          sizeVariant="embedded"
          ref={historySearchInputRef}
          className="terminal-dock-history-search"
          placeholder={t.terminalDockHistorySearchPlaceholder}
          type="text"
          value={historySearch}
          onChange={(e) => setHistorySearch(e.target.value)}
        />
      </div>
    </div>
  )

  const renderOptionsPanel = () => (
    <div className="terminal-dock-panel terminal-dock-options">
      <label className="terminal-dock-option-row">
        <SelectionControl
          className="selection-control--target"
          checked={preferences.clearAfterSend}
          type="checkbox"
          onChange={(event) => updatePreferences((prev) => ({ ...prev, clearAfterSend: event.currentTarget.checked }))}
        />
        <span>{t.terminalDockClearAfterSend}</span>
      </label>
      <SessionSendTargetPicker
        allLabel={t.commandSendAllWithCount.replace('{count}', String(sendTargets.length))}
        currentLabel={t.commandSendCurrentWithIndex.replace(
          '{index}',
          String(sendTargets.find((target) => target.tabId === activeTab.id)?.index ?? '-')
        )}
        onRememberSelectionChange={(nextValue) =>
          updatePreferences((prev) => ({ ...prev, rememberSendTarget: nextValue }))
        }
        onScopeChange={(nextScope) => onSendScopeChange(nextScope, preferences.rememberSendTarget)}
        onSelectedTabIdsChange={(tabIds) => onSelectedTabIdsChange(tabIds, preferences.rememberSendTarget)}
        rememberSelection={preferences.rememberSendTarget}
        scope={sendScope}
        selectedTabIds={selectedTabIds}
        showRememberSelection
        targets={sendTargets}
      />
    </div>
  )

  const isMac = window.fileterm?.platform === 'darwin'
  const placeholderText = isMac ? t.terminalDockPlaceholderMac : t.terminalDockPlaceholderWin
  const isConnecting = activeTab.status === 'connecting'
  const connectionStateClass = isConnecting ? 'is-connecting' : connected ? 'is-connected' : 'is-disconnected'

  return (
    <section ref={rootRef} className="terminal-dock">
      {panel === 'history' ? renderHistoryPanel() : null}
      {panel === 'options' ? renderOptionsPanel() : null}
      <div className="terminal-dock-bar">
        <label className="terminal-dock-input-shell">
          <textarea
            ref={inputRef}
            disabled={activeTab.sessionType !== 'ssh' || isConnecting}
            rows={1}
            aria-label={placeholderText}
            title={placeholderText}
            wrap="off"
            value={command}
            onChange={(event) => setCommand(event.currentTarget.value)}
            onKeyDown={handleInputKeyDown}
          />
          {!command && (
            <span className="terminal-dock-placeholder" title={placeholderText}>
              {reconnectFeedbackVisible || isConnecting ? t.terminalReconnecting : placeholderText}
            </span>
          )}
        </label>
        <div className="terminal-dock-actions">
          <button
            aria-pressed={panel === 'history'}
            className={panel === 'history' ? 'is-active' : undefined}
            type="button"
            onClick={() => setPanel((prev) => (prev === 'history' ? null : 'history'))}
          >
            <AlignedLabel alignTo="button">{t.history}</AlignedLabel>
          </button>
          <button
            aria-pressed={panel === 'options'}
            className={panel === 'options' ? 'is-active' : undefined}
            type="button"
            onClick={() => setPanel((prev) => (prev === 'options' ? null : 'options'))}
          >
            <AlignedLabel alignTo="button">{`${t.options} · ${activeTargetSummary}`}</AlignedLabel>
          </button>
          <button
            className={`terminal-dock-icon-btn terminal-dock-connection ${connectionStateClass}`}
            disabled={isConnecting}
            type="button"
            title={connected ? t.terminalDockDisconnect : t.terminalDockReconnect}
            onClick={handleToggleConnection}
          >
            <AppIcon name="flash" size={16} strokeWidth={2} />
          </button>
          <button
            className="terminal-dock-icon-btn terminal-dock-copy-btn"
            type="button"
            title={t.copy}
            onClick={() => {
              focusTerminal()
              dispatchAppEvent(APP_EVENT.terminalCopy)
            }}
          >
            <AppIcon name="copy" size={15} strokeWidth={2} />
          </button>
          <button
            className="terminal-dock-icon-btn"
            type="button"
            title={t.paste}
            onClick={() => {
              focusTerminal()
              dispatchAppEvent(APP_EVENT.terminalPaste)
            }}
          >
            <AppIcon name="paste" size={15} strokeWidth={2} />
          </button>
          <button
            className="terminal-dock-icon-btn"
            type="button"
            title={t.find}
            onClick={() => dispatchAppEvent(APP_EVENT.terminalFind)}
          >
            <AppIcon name="search" size={16} strokeWidth={2} />
          </button>
        </div>
      </div>
    </section>
  )
}
