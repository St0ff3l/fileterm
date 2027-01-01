import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { useEffect, useMemo, useState, useRef } from 'react'
import type {
  CommandExecutionOptions,
  CommandFolder,
  CommandTemplate,
  CommandTemplateInput,
  WorkspaceTab
} from '@fileterm/core'
import { t } from '../../i18n'
import { APP_EVENT, dispatchAppEvent } from '../../lib/app-events'
import { CommandHistoryWriter } from '../terminal/command-history-writer'
import { CloseButton } from '../common/close-button'
import type { SendScope, SessionSendTarget } from '../common/session-send-targets'
import { WorkspaceLoadingState } from '../common/workspace-loading-state'
import { CommandPreviewPane } from './command-preview-pane'
import { CommandTemplateLibrary } from './command-template-library'
import { commandTemplatesForFolder, extractCommandParams, renderCommandPreview, sortByOrder } from './command-utils'
import {
  TEMPORARY_EDITOR_ID,
  TEMPORARY_HISTORY_LIMIT,
  formatTemporaryHistoryTime,
  temporaryHistoryKey,
  type TemporaryHistoryEntry
} from './command-center-utils'

const NO_SEND_TARGETS: SessionSendTarget[] = []

export function CommandCenter({
  activeTab,
  commandFolders,
  commandTemplates,
  isBusy,
  sendTargets = NO_SEND_TARGETS,
  localConnected = false,
  onExecute,
  onSendTerminalCommand,
  onSaveTemporaryCommand,
  onUpdateCommand,
  paneWidth,
  onPaneWidthChange
}: {
  activeTab: WorkspaceTab | null
  commandFolders: CommandFolder[]
  commandTemplates: CommandTemplate[]
  isBusy: boolean
  sendTargets?: SessionSendTarget[]
  localConnected?: boolean
  onExecute?(
    commandId: string,
    args: string[],
    options: CommandExecutionOptions,
    scope: SendScope,
    selectedTabIds: string[]
  ): void
  onSendTerminalCommand(
    command: string,
    options: CommandExecutionOptions,
    scope: SendScope,
    selectedTabIds: string[]
  ): Promise<void>
  onSaveTemporaryCommand(command: string, appendCarriageReturn: boolean): Promise<boolean> | boolean | void
  onUpdateCommand(
    commandId: string,
    input: CommandTemplateInput,
    expected?: CommandTemplate
  ): Promise<boolean> | boolean | void
  paneWidth: number
  onPaneWidthChange(width: number): void
}) {
  const [activeFolderId, setActiveFolderId] = useState<string>('all')
  const [selectedCommandId, setSelectedCommandId] = useState<string | null>(() => {
    const initialSorted = sortByOrder(commandTemplates)
    return initialSorted[0]?.id ?? null
  })
  const [temporaryCommand, setTemporaryCommand] = useState('')
  const [isSending, setIsSending] = useState(false)
  const [temporaryHistory, setTemporaryHistory] = useState<TemporaryHistoryEntry[]>([])
  const [isSavingToCommandManager, setIsSavingToCommandManager] = useState(false)
  const [selectedTemporaryHistoryKey, setSelectedTemporaryHistoryKey] = useState<string | null>(null)
  const [isEditingTemporary, setIsEditingTemporary] = useState(true)
  const [temporaryEditorVersion, setTemporaryEditorVersion] = useState(0)
  const [paramValues, setParamValues] = useState<Record<number, string>>({})
  const [isEditingTemplate, setIsEditingTemplate] = useState(false)
  const [isSavingTemplate, setIsSavingTemplate] = useState(false)
  const [templateSaveError, setTemplateSaveError] = useState<string | null>(null)
  const [templateDraftCommand, setTemplateDraftCommand] = useState('')
  const [appendCarriageReturn, setAppendCarriageReturn] = useState(true)
  const [preferencesLoaded, setPreferencesLoaded] = useState(false)
  const [rememberSelection, setRememberSelection] = useState(false)
  const [preferredSendScope, setSendScope] = useState<SendScope>('current')
  const [selectedTabIds, setSelectedTabIds] = useState<string[]>([])
  const isTemporaryEditor = activeFolderId === TEMPORARY_EDITOR_ID
  const isLocal = activeTab?.sessionType === 'local'
  const sendScope = isLocal ? 'current' : preferredSendScope

  const splitRef = useRef<HTMLDivElement | null>(null)
  const editSource = useRef<CommandTemplate | null>(null)
  const templateSaveInFlight = useRef(false)
  const isResizingCommandSplit = useRef(false)
  const temporaryHistoryRef = useRef<TemporaryHistoryEntry[]>([])
  const historyWriter = useRef(new CommandHistoryWriter())
  const historyVersion = useRef(0)
  const historyBinding = useRef(0)
  const latestHistorySelection = useRef(selectedTemporaryHistoryKey)
  const latestTemporaryCommand = useRef(temporaryCommand)
  const latestAppend = useRef(appendCarriageReturn)
  const latestHistoryEditing = useRef(isEditingTemporary)
  latestHistorySelection.current = selectedTemporaryHistoryKey
  latestTemporaryCommand.current = temporaryCommand
  latestAppend.current = appendCarriageReturn
  latestHistoryEditing.current = isEditingTemporary
  const historyTab = useRef(activeTab?.id)
  if (historyTab.current !== activeTab?.id) {
    historyTab.current = activeTab?.id
    historyBinding.current += 1
  }
  const historyProfile = useRef(activeTab?.profileId)
  if (historyProfile.current !== activeTab?.profileId) {
    historyProfile.current = activeTab?.profileId
    historyVersion.current += 1
    historyBinding.current += 1
    temporaryHistoryRef.current = []
  }
  const publishHistory = (next: TemporaryHistoryEntry[]) => {
    temporaryHistoryRef.current = next
    setTemporaryHistory(next)
  }

  const visibleTemplates = useMemo(
    () => (isTemporaryEditor ? [] : commandTemplatesForFolder(commandTemplates, activeFolderId)),
    [activeFolderId, commandTemplates, isTemporaryEditor]
  )

  const selectedTemplate = useMemo(() => {
    if (isTemporaryEditor) {
      return null
    }
    return (
      visibleTemplates.find((template) => template.id === selectedCommandId) ??
      commandTemplates.find((template) => template.id === selectedCommandId) ??
      (isEditingTemplate && editSource.current?.id === selectedCommandId ? editSource.current : null) ??
      visibleTemplates[0] ??
      null
    )
  }, [commandTemplates, isEditingTemplate, isTemporaryEditor, selectedCommandId, visibleTemplates])
  const paramIndexes = selectedTemplate ? extractCommandParams(selectedTemplate.command) : []
  const previewCommand = isEditingTemplate
    ? templateDraftCommand
    : renderCommandPreview(selectedTemplate?.command ?? '', paramValues, !isLocal)
  const selectedTemporaryHistory = useMemo(
    () => temporaryHistory.find((entry) => temporaryHistoryKey(entry) === selectedTemporaryHistoryKey) ?? null,
    [selectedTemporaryHistoryKey, temporaryHistory]
  )
  const isTemporaryPreview = Boolean(selectedTemporaryHistory && !isEditingTemporary)
  const canSendToScope = isLocal
    ? localConnected
    : sendScope === 'current'
      ? activeTab && sendTargets.some((target) => target.tabId === activeTab.id)
      : sendScope === 'all-ssh'
        ? sendTargets.length > 0
        : selectedTabIds.some((tabId) => sendTargets.some((target) => target.tabId === tabId))
  const canSendTemporary = Boolean(temporaryCommand.trim() && canSendToScope)
  const canRun = Boolean(
    !isBusy &&
    !isSending &&
    selectedTemplate &&
    canSendToScope &&
    !isEditingTemplate &&
    renderCommandPreview(selectedTemplate.command, paramValues, false).trim()
  )

  useEffect(() => {
    if (isTemporaryEditor || isEditingTemplate) return
    if (!visibleTemplates.length) {
      setSelectedCommandId(null)
      return
    }
    if (!selectedCommandId || !visibleTemplates.some((template) => template.id === selectedCommandId)) {
      setSelectedCommandId(visibleTemplates[0].id)
    }
  }, [isEditingTemplate, isTemporaryEditor, visibleTemplates, selectedCommandId])

  useEffect(() => {
    if (isEditingTemplate) return
    if (isTemporaryEditor) {
      setAppendCarriageReturn(true)
      return
    }
    setParamValues({})
    setAppendCarriageReturn(selectedTemplate?.appendCarriageReturn ?? true)
    setTemplateDraftCommand(selectedTemplate?.command ?? '')
    setIsEditingTemplate(false)
  }, [
    isEditingTemplate,
    isTemporaryEditor,
    selectedTemplate?.appendCarriageReturn,
    selectedTemplate?.command,
    selectedTemplate?.id
  ])

  useEffect(() => {
    setSelectedTabIds((prev) => prev.filter((tabId) => sendTargets.some((target) => target.tabId === tabId)))
  }, [sendTargets])

  useEffect(() => {
    setIsSending(false)
  }, [activeTab?.id])

  useEffect(() => {
    let canceled = false
    const version = historyVersion.current
    publishHistory([])
    setIsSending(false)
    setSelectedTemporaryHistoryKey(null)
    setTemporaryCommand('')
    setIsEditingTemporary(true)

    if (!activeTab?.profileId || !window.fileterm?.getTerminalCommandHistory) {
      return
    }

    void window.fileterm
      .getTerminalCommandHistory(activeTab.profileId)
      .then((entries) => {
        if (canceled || version !== historyVersion.current) {
          return
        }

        const hydratedEntries = entries.map((entry) => ({
          ...entry,
          appendCarriageReturn: true
        }))
        publishHistory(hydratedEntries)
      })
      .catch(() => {
        if (!canceled && version === historyVersion.current)
          dispatchAppEvent(APP_EVENT.commandHistoryError, t.commandHistorySaveFailed)
      })

    return () => {
      canceled = true
    }
  }, [activeTab?.profileId])

  useEffect(() => {
    if (isLocal) return
    let canceled = false

    async function loadPreferences() {
      const desktopApi = window.fileterm
      if (!desktopApi?.getCommandSendPreferences) {
        setPreferencesLoaded(true)
        return
      }

      try {
        const storedPreferences = await desktopApi.getCommandSendPreferences()
        if (!canceled) {
          setRememberSelection(storedPreferences.rememberSelection)
          setSendScope(storedPreferences.rememberSelection ? storedPreferences.sendScope : 'current')
          setSelectedTabIds(storedPreferences.rememberSelection ? storedPreferences.selectedTabIds : [])
        }
      } catch {
        // Command execution remains usable when preference hydration fails.
      } finally {
        if (!canceled) {
          setPreferencesLoaded(true)
        }
      }
    }

    void loadPreferences()

    return () => {
      canceled = true
    }
  }, [isLocal])

  useEffect(() => {
    if (isLocal || !preferencesLoaded || !window.fileterm?.setCommandSendPreferences) {
      return
    }

    void window.fileterm.setCommandSendPreferences({
      rememberSelection,
      sendScope: rememberSelection ? sendScope : 'current',
      selectedTabIds: rememberSelection ? selectedTabIds : []
    })
  }, [isLocal, preferencesLoaded, rememberSelection, sendScope, selectedTabIds])

  const persistTemporaryHistory = async (
    profile: string | undefined,
    expected: TemporaryHistoryEntry[],
    next: TemporaryHistoryEntry[],
    afterSend: boolean,
    updateView = true
  ): Promise<boolean> => {
    const current = updateView && historyProfile.current === profile
    const version = current ? ++historyVersion.current : -1
    if (current) publishHistory(next)
    if (!profile) return true
    const report = (message: string) => dispatchAppEvent(APP_EVENT.commandHistoryError, message)
    const api = window.fileterm
    if (!api?.compareAndSetTerminalCommandHistory || !api.getTerminalCommandHistory) {
      if (current) publishHistory(expected)
      report(afterSend ? t.commandHistorySentNotSaved : t.commandHistorySaveFailed)
      return false
    }
    const plain = (items: TemporaryHistoryEntry[]) => items.map(({ command, createdAt }) => ({ command, createdAt }))
    const selection = latestHistorySelection.current
    const draft = latestTemporaryCommand.current
    const editing = latestHistoryEditing.current
    const restore = (entries: { command: string; createdAt: number }[]) => {
      if (!updateView || historyProfile.current !== profile || historyVersion.current !== version) return
      const known = [...next, ...expected]
      publishHistory(
        entries.map((entry) => ({
          ...entry,
          appendCarriageReturn:
            known.find((item) => item.command === entry.command && item.createdAt === entry.createdAt)
              ?.appendCarriageReturn ?? true
        }))
      )
      if (
        selection &&
        latestHistorySelection.current === selection &&
        latestTemporaryCommand.current === draft &&
        latestHistoryEditing.current === editing &&
        !entries.some((item) => `${item.createdAt}-${item.command}` === selection)
      ) {
        setSelectedTemporaryHistoryKey(null)
        setIsEditingTemporary(true)
      }
    }
    try {
      const result = await historyWriter.current.save(api, profile, plain(expected), plain(next))
      if (result.saved) {
        if (
          !updateView &&
          historyProfile.current === profile &&
          JSON.stringify(plain(temporaryHistoryRef.current)) === JSON.stringify(plain(expected))
        ) {
          historyVersion.current += 1
          publishHistory(next)
        }
        return true
      }
      restore(result.current)
      report(afterSend ? t.commandHistorySentNotSaved : t.commandHistoryChanged)
    } catch {
      report(afterSend ? t.commandHistorySentNotSaved : t.commandHistorySaveFailed)
      try {
        restore(await api.getTerminalCommandHistory(profile))
      } catch {
        restore(plain(expected))
      }
    }
    return false
  }

  const addTemporaryHistoryEntry = (
    command: string,
    nextAppendCarriageReturn: boolean,
    replacedEntryKey?: string,
    afterSend = false,
    source?: { profile: string | undefined; history: TemporaryHistoryEntry[] }
  ) => {
    const entry = { command, createdAt: Date.now(), appendCarriageReturn: nextAppendCarriageReturn }
    const expected = source?.history ?? temporaryHistoryRef.current
    const next = [
      entry,
      ...expected.filter((item) => item.command !== command && temporaryHistoryKey(item) !== replacedEntryKey)
    ].slice(0, TEMPORARY_HISTORY_LIMIT)
    const saved = persistTemporaryHistory(source?.profile ?? activeTab?.profileId, expected, next, afterSend, !source)
    return { entry, saved }
  }

  const handleTemporaryHistoryDelete = (entry: TemporaryHistoryEntry) => {
    const key = temporaryHistoryKey(entry)
    const expected = temporaryHistoryRef.current
    const next = expected.filter((item) => temporaryHistoryKey(item) !== key)
    const binding = historyBinding.current
    const command = temporaryCommand
    const append = appendCarriageReturn
    const editing = isEditingTemporary
    const pending = persistTemporaryHistory(activeTab?.profileId, expected, next, false)
    const version = historyVersion.current
    void pending.then((saved) => {
      if (
        !saved ||
        historyBinding.current !== binding ||
        historyVersion.current !== version ||
        latestHistorySelection.current !== key ||
        latestTemporaryCommand.current !== command ||
        latestAppend.current !== append ||
        latestHistoryEditing.current !== editing
      )
        return
      setSelectedTemporaryHistoryKey(null)
      setTemporaryCommand('')
      setAppendCarriageReturn(true)
      setIsEditingTemporary(true)
      setTemporaryEditorVersion((version) => version + 1)
    })
  }

  const handleTemporaryHistoryClear = () => {
    const expected = temporaryHistoryRef.current
    const binding = historyBinding.current
    const selection = selectedTemporaryHistoryKey
    const command = temporaryCommand
    const append = appendCarriageReturn
    const editing = isEditingTemporary
    const pending = persistTemporaryHistory(activeTab?.profileId, expected, [], false)
    const version = historyVersion.current
    void pending.then((saved) => {
      if (
        !saved ||
        historyBinding.current !== binding ||
        historyVersion.current !== version ||
        latestHistorySelection.current !== selection ||
        latestTemporaryCommand.current !== command ||
        latestAppend.current !== append ||
        latestHistoryEditing.current !== editing
      )
        return
      setSelectedTemporaryHistoryKey(null)
      setTemporaryCommand('')
      setAppendCarriageReturn(true)
      setIsEditingTemporary(true)
      setTemporaryEditorVersion((version) => version + 1)
    })
  }

  const handleRun = () => {
    if (!canRun || !selectedTemplate) {
      return
    }
    if (isLocal) {
      const binding = historyBinding.current
      setIsSending(true)
      void onSendTerminalCommand(previewCommand, { appendCarriageReturn }, 'current', [])
        .catch(() => undefined)
        .finally(() => {
          if (historyBinding.current === binding) setIsSending(false)
        })
      return
    }
    const parameterValues = Object.fromEntries(
      paramIndexes.filter((index) => index > 0).map((index) => [index, paramValues[index] ?? ''])
    )
    onExecute?.(
      selectedTemplate.id,
      paramIndexes.map((index) => paramValues[index] ?? ''),
      { appendCarriageReturn, parameterValues, expectedTemplate: selectedTemplate.command },
      sendScope,
      selectedTabIds
    )
  }

  const handleTemplateEdit = () => {
    if (!selectedTemplate) return
    editSource.current = JSON.parse(JSON.stringify(selectedTemplate)) as CommandTemplate
    setTemplateSaveError(null)
    setTemplateDraftCommand(selectedTemplate.command)
    setIsEditingTemplate(true)
  }

  const handleTemplateSave = () => {
    const source = editSource.current
    if (!source || !isEditingTemplate || isBusy || templateSaveInFlight.current || !templateDraftCommand.trim()) return
    const input: CommandTemplateInput = {
      name: source.name,
      command: templateDraftCommand,
      description: source.description,
      parentId: source.parentId,
      order: source.order,
      appendCarriageReturn
    }
    templateSaveInFlight.current = true
    setIsSavingTemplate(true)
    setTemplateSaveError(null)
    void Promise.resolve()
      .then(() => onUpdateCommand(source.id, input, source))
      .then((saved) => {
        if (saved !== false && editSource.current === source) {
          editSource.current = null
          setIsEditingTemplate(false)
        } else if (saved === false) {
          setTemplateSaveError(t.commandTemplateSaveFailed)
        }
      })
      .catch(() => setTemplateSaveError(t.commandTemplateSaveFailed))
      .finally(() => {
        templateSaveInFlight.current = false
        setIsSavingTemplate(false)
      })
  }

  const handleTemporaryRun = () => {
    if (isBusy || isSending || !canSendTemporary) {
      return
    }
    const command = temporaryCommand.trim()
    const binding = historyBinding.current
    const source = { profile: activeTab?.profileId, history: temporaryHistoryRef.current }
    setIsSending(true)
    void onSendTerminalCommand(command, { appendCarriageReturn }, sendScope, selectedTabIds)
      .then(() => {
        addTemporaryHistoryEntry(
          command,
          appendCarriageReturn,
          undefined,
          true,
          historyBinding.current === binding ? undefined : source
        )
      })
      .catch(() => undefined)
      .finally(() => {
        if (historyBinding.current === binding) setIsSending(false)
      })
  }

  const handleTemporaryHistorySelect = (entry: TemporaryHistoryEntry) => {
    setSelectedTemporaryHistoryKey(temporaryHistoryKey(entry))
    setTemporaryCommand(entry.command)
    setAppendCarriageReturn(entry.appendCarriageReturn)
    setIsEditingTemporary(false)
  }

  const handleTemporaryEdit = () => {
    if (!selectedTemporaryHistory) {
      return
    }
    setIsEditingTemporary(true)
    setTemporaryEditorVersion((version) => version + 1)
  }

  const handleTemporarySave = () => {
    const command = temporaryCommand.trim()
    if (!command) {
      return
    }

    const binding = historyBinding.current
    const draft = temporaryCommand
    const append = appendCarriageReturn
    const selection = selectedTemporaryHistoryKey
    const editing = isEditingTemporary
    const { entry, saved } = addTemporaryHistoryEntry(command, append, selectedTemporaryHistoryKey ?? undefined)
    const version = historyVersion.current
    void saved.then((ok) => {
      if (
        !ok ||
        historyBinding.current !== binding ||
        historyVersion.current !== version ||
        latestTemporaryCommand.current !== draft ||
        latestAppend.current !== append ||
        latestHistorySelection.current !== selection ||
        latestHistoryEditing.current !== editing
      )
        return
      setSelectedTemporaryHistoryKey(temporaryHistoryKey(entry))
      setIsEditingTemporary(false)
    })
  }

  const handleSaveTemporaryToCommandManager = () => {
    const command = temporaryCommand.trim()
    if (!command || isSavingToCommandManager) {
      return
    }

    setIsSavingToCommandManager(true)
    void Promise.resolve(onSaveTemporaryCommand(command, appendCarriageReturn))
      .then(() => undefined)
      .catch(() => undefined)
      .finally(() => setIsSavingToCommandManager(false))
  }

  const handleTemporaryHistoryNew = () => {
    setTemporaryCommand('')
    setAppendCarriageReturn(true)
    setSelectedTemporaryHistoryKey(null)
    setIsEditingTemporary(true)
    setTemporaryEditorVersion((version) => version + 1)
  }

  useEffect(() => {
    let dragFrame: number | null = null

    const handleMouseMove = (event: globalThis.MouseEvent) => {
      if (!isResizingCommandSplit.current || !splitRef.current) return

      const rect = splitRef.current.getBoundingClientRect()
      const minListWidth = 180
      const minPreviewWidth = 320
      const maxListWidth = Math.max(minListWidth, rect.width - minPreviewWidth - 6)
      const nextWidth = Math.min(maxListWidth, Math.max(minListWidth, event.clientX - rect.left))

      if (dragFrame) {
        window.cancelAnimationFrame(dragFrame)
      }

      dragFrame = window.requestAnimationFrame(() => {
        onPaneWidthChange(nextWidth)
      })
    }

    const handleMouseUp = () => {
      if (!isResizingCommandSplit.current) return
      isResizingCommandSplit.current = false
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }

    window.addEventListener('mousemove', handleMouseMove)
    window.addEventListener('mouseup', handleMouseUp)
    return () => {
      window.removeEventListener('mousemove', handleMouseMove)
      window.removeEventListener('mouseup', handleMouseUp)
      if (dragFrame) {
        window.cancelAnimationFrame(dragFrame)
      }
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }
  }, [onPaneWidthChange])

  const isReady = isLocal || preferencesLoaded

  return (
    <section className="command-center">
      {!isReady ? <WorkspaceLoadingState label={t.loadingWorkspace} /> : null}
      {isReady ? (
        <div
          className="command-center-body"
          ref={splitRef}
          style={{ '--list-pane-width': `${paneWidth}px` } as React.CSSProperties}
        >
          <CommandTemplateLibrary
            folderId={activeFolderId}
            folders={commandFolders}
            leadingTab={
              <button
                className={`command-folder-tab-temporary ${isTemporaryEditor ? 'active' : ''}`}
                type="button"
                disabled={isSavingTemplate}
                onClick={() => {
                  editSource.current = null
                  setIsEditingTemplate(false)
                  setTemplateSaveError(null)
                  setActiveFolderId(TEMPORARY_EDITOR_ID)
                }}
              >
                <MaterialIcon name="edit_note" className="material-symbols-outlined" aria-hidden="true" />
                <AlignedLabel alignTo="button">{t.commandTemporaryEditor}</AlignedLabel>
              </button>
            }
            onFolderChange={(id) => {
              if (id !== activeFolderId) {
                editSource.current = null
                setIsEditingTemplate(false)
                setTemplateSaveError(null)
              }
              setActiveFolderId(id)
            }}
            onSelect={(id) => {
              if (id !== selectedCommandId) {
                editSource.current = null
                setIsEditingTemplate(false)
                setTemplateSaveError(null)
              }
              setSelectedCommandId(id)
            }}
            disabled={isSavingTemplate}
            selectedId={selectedTemplate?.id}
            templates={commandTemplates}
            visibleTemplates={visibleTemplates}
          >
            {isTemporaryEditor ? (
              <div className="command-temporary-history">
                <div className="command-temporary-history-head">
                  <div className="command-temporary-history-title">
                    <MaterialIcon name="history" className="material-symbols-outlined" aria-hidden="true" />
                    <strong>{t.history}</strong>
                    <small>{temporaryHistory.length}</small>
                  </div>
                  <div className="command-temporary-history-actions">
                    <button
                      className="flat-button compact command-temporary-history-clear"
                      disabled={!temporaryHistory.length}
                      type="button"
                      title={t.clear}
                      onClick={handleTemporaryHistoryClear}
                    >
                      <MaterialIcon name="delete_sweep" className="material-symbols-outlined" aria-hidden="true" />
                      <AlignedLabel alignTo="button">{t.clear}</AlignedLabel>
                    </button>
                    <button
                      className="flat-button compact command-temporary-history-new"
                      type="button"
                      aria-label={t.commandTemporaryHistoryNew}
                      title={t.commandTemporaryHistoryNew}
                      onClick={handleTemporaryHistoryNew}
                    >
                      <MaterialIcon name="add" className="material-symbols-outlined" aria-hidden="true" />
                      <AlignedLabel alignTo="button">{t.commandTemporaryHistoryNew}</AlignedLabel>
                    </button>
                  </div>
                </div>
                <div className="command-temporary-history-list scrollbar-scroll">
                  {temporaryHistory.length ? (
                    temporaryHistory.map((entry) => {
                      const key = temporaryHistoryKey(entry)
                      return (
                        <article
                          aria-pressed={selectedTemporaryHistoryKey === key}
                          className={`command-temporary-history-item ${selectedTemporaryHistoryKey === key ? 'is-selected' : ''}`}
                          key={key}
                          role="button"
                          tabIndex={0}
                          onClick={() => handleTemporaryHistorySelect(entry)}
                          onKeyDown={(event) => {
                            if (event.key === 'Enter' || event.key === ' ') {
                              event.preventDefault()
                              handleTemporaryHistorySelect(entry)
                            }
                          }}
                        >
                          <time dateTime={new Date(entry.createdAt).toISOString()}>
                            {formatTemporaryHistoryTime(entry.createdAt)}
                          </time>
                          <code title={entry.command}>{entry.command}</code>
                          <CloseButton
                            aria-label={t.delete}
                            className="command-temporary-history-delete"
                            onClick={(event) => {
                              event.stopPropagation()
                              handleTemporaryHistoryDelete(entry)
                            }}
                            size="tab"
                            title={t.delete}
                          />
                        </article>
                      )
                    })
                  ) : (
                    <div className="command-temporary-history-empty">
                      <MaterialIcon name="history" className="material-symbols-outlined" aria-hidden="true" />
                      <span>{t.commandTemporaryHistoryEmpty}</span>
                    </div>
                  )}
                </div>
              </div>
            ) : null}
          </CommandTemplateLibrary>

          <div
            className="file-split-resizer"
            onMouseDown={(event) => {
              event.preventDefault()
              window.getSelection()?.removeAllRanges()
              isResizingCommandSplit.current = true
              document.body.style.cursor = 'col-resize'
              document.body.style.userSelect = 'none'
            }}
            role="separator"
          />

          <CommandPreviewPane
            isTemporaryEditor={isTemporaryEditor}
            hasSelectedTemporaryHistory={Boolean(selectedTemporaryHistory)}
            isEditingTemporary={isEditingTemporary}
            temporaryCommand={temporaryCommand}
            isSavingToCommandManager={isSavingToCommandManager}
            isSendingTemporary={isSending}
            canSendTemporary={canSendTemporary}
            appendCarriageReturn={appendCarriageReturn}
            activeTab={activeTab}
            sendTargets={sendTargets}
            sendScope={sendScope}
            selectedTabIds={selectedTabIds}
            rememberSelection={rememberSelection}
            selectedTemplate={selectedTemplate}
            isEditingTemplate={isEditingTemplate}
            templateSaveError={templateSaveError}
            isBusy={isBusy || isSavingTemplate}
            previewCommand={previewCommand}
            paramIndexes={paramIndexes}
            paramValues={paramValues}
            temporaryEditorVersion={temporaryEditorVersion}
            isTemporaryPreview={isTemporaryPreview}
            canRun={canRun}
            onTemporaryEdit={handleTemporaryEdit}
            onTemporarySave={handleTemporarySave}
            onSaveTemporaryToCommandManager={handleSaveTemporaryToCommandManager}
            onAppendCarriageReturnChange={setAppendCarriageReturn}
            onTemporaryClear={() => {
              setTemporaryCommand('')
              setSelectedTemporaryHistoryKey(null)
              setIsEditingTemporary(true)
              setTemporaryEditorVersion((version) => version + 1)
            }}
            onTemporaryRun={handleTemporaryRun}
            onScopeChange={setSendScope}
            onSelectedTabIdsChange={setSelectedTabIds}
            onRememberSelectionChange={setRememberSelection}
            onTemplateEdit={handleTemplateEdit}
            onTemplateSave={handleTemplateSave}
            onRun={handleRun}
            onTemporaryCommandChange={setTemporaryCommand}
            onTemplateDraftCommandChange={setTemplateDraftCommand}
            onParamValueChange={(index, value) => setParamValues((prev) => ({ ...prev, [index]: value }))}
            onClearParamValue={(index) => setParamValues((prev) => ({ ...prev, [index]: '' }))}
          />
        </div>
      ) : null}
    </section>
  )
}
