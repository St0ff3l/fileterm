import { matchesSerialTransferScope } from '../features/serial/serial-transfer-scope'
import {
  refreshTerminalRender,
  TERMINAL_ACTIVATION_RECOVERY_ATTEMPTS
} from '../xterm-adapters/terminal-render-recovery'
import { useEffect, useLayoutEffect, useMemo, useRef, useState } from 'react'
import { TerminalTranscript } from '../xterm-adapters/terminal-transcript-replay'
import { Terminal } from '@xterm/xterm'
import { FitAddon } from '@xterm/addon-fit'
import { SearchAddon } from '@xterm/addon-search'
import { createTerminalScrollController } from './terminal-scroll-controller'
import { TerminalLogColorizer } from '../xterm-adapters/terminal-log-colorizer'
import {
  useTerminalCompletion,
  type CompletionController
} from '../features/terminal/autocomplete/use-terminal-completion'
import { t } from '../i18n'
import {
  getConfiguredMonoFontFamily,
  getTerminalFontBoldWeight,
  getTerminalFontWeight,
  getTerminalLineHeight
} from '../app/font-metrics'
import {
  getTerminalZoomLockedPreference,
  hasTerminalZoomLockPreferenceLoaded,
  setTerminalZoomLockedPreference
} from '../app/terminal-zoom-lock-preference'
import {
  getTerminalFontSize,
  hydrateTerminalFontSizes,
  subscribeTerminalFontSizes
} from '../app/terminal-font-size-store'
import type { SessionType } from '@fileterm/core'
import { normalizeLocalTerminalStartupTranscript, type SplitPaneDirection } from './terminal-view-utils'
import { useTerminalLifecycle } from './use-terminal-lifecycle'
import { useTerminalViewActions } from './terminal-view-actions'
import { useNetworkDevicePaste } from '../features/terminal/use-network-device-paste'

const FIND_MISS_DISPLAY_DELAY_MS = 350

export type TerminalViewProps = {
  profileId: string
  tabId: string
  bootText: string
  sessionType?: SessionType | 'local'
  deviceMode?: string
  sessionRevision?: string
  connected?: boolean
  connecting?: boolean
  isActive?: boolean
  onStatus?(message: string | null): void
  onReconnect?(): void | Promise<void>
  onActivate?(): void
  onSplitPane?(direction: SplitPaneDirection): void
  onClosePane?(): void
  onCloseTab?(): void
  canClosePane?: boolean
  closedMessage?: string
  reconnectHint?: string
}

export function useTerminalView({
  profileId,
  tabId,
  bootText,
  sessionType = 'ssh',
  deviceMode,
  sessionRevision,
  connected = false,
  connecting = false,
  isActive = true,
  onStatus,
  onReconnect,
  onSplitPane,
  onClosePane,
  onCloseTab,
  canClosePane = false,
  closedMessage = t.terminalConnectionClosed,
  reconnectHint = t.pressEnterToReconnect
}: TerminalViewProps) {
  const hydratedBootText =
    sessionType === 'local' ? normalizeLocalTerminalStartupTranscript(bootText, window.fileterm?.platform) : bootText
  const hostRef = useRef<HTMLDivElement | null>(null)
  const [terminalScrollableElement, setTerminalScrollableElement] = useState<HTMLElement | null>(null)
  const completionControllerRef = useRef<CompletionController | null>(null)
  const terminalRef = useRef<Terminal | null>(null)
  const fitAddonRef = useRef<FitAddon | null>(null)
  const terminalLogColorizerRef = useRef<TerminalLogColorizer | null>(null)
  const resetSearchRef = useRef<(() => void) | null>(null)
  const searchAddonRef = useRef<SearchAddon | null>(null)
  const findInputRef = useRef<HTMLInputElement | null>(null)
  const bootTextRef = useRef(hydratedBootText)
  const renderedTranscriptRef = useMemo(() => new TerminalTranscript(), [])
  const pendingWriteRef = useRef('')
  const pendingWriteCompletionsRef = useRef<
    Array<{ remaining: number; resolve(): void; reject(error: unknown): void }>
  >([])
  const resizeTimerRef = useRef<number | null>(null)
  const resizeSettleTimerRef = useRef<number | null>(null)
  const pendingResizeForceRef = useRef(false)
  const pendingResizeFreezeColsRef = useRef(false)
  const isWritingRef = useRef(false)
  const suppressHydratedChunksUntilRef = useRef(0)
  const preserveVisibleBufferRef = useRef(false)
  const bootedTabs = useRef(new Set<string>())
  const wasConnectedRef = useRef(false)
  // 后端 worker 异常退出时 writeTerminal 会 reject；记录一次避免每个按键
  // 都刷一行提示，直到 terminal:state 重新同步后复位。
  const inputSendFailedRef = useRef(false)
  // xterm owns composition events internally, but a few native IMEs can still
  // produce a second `onData` event while switching input languages. Track
  // only the current composition transaction so normal repeated input and
  // paste are unaffected.
  const imeCompositionActiveRef = useRef(false)
  const imeCompositionTextRef = useRef('')
  const imeCompositionEndedAtRef = useRef(0)
  const imeCompositionDataForwardedRef = useRef(false)
  const replayingTranscriptRef = useRef(false)
  const transcriptReplayGenerationRef = useRef(0)
  // `onData` is registered once for the xterm instance.  Reading the prop
  // through a ref prevents a stale terminal-state event from a background
  // tab from swallowing keystrokes after this tab is brought back.
  const connectedRef = useRef(Boolean(connected))
  const connectingRef = useRef(Boolean(connecting))
  const isActiveRef = useRef(Boolean(isActive))
  const sessionRevisionRef = useRef(sessionRevision)
  const serialTransferBusyRef = useRef(false)
  const lastSyncedSizeRef = useRef<{ cols: number; rows: number; width: number; height: number } | null>(null)
  const lastObservedHostRectRef = useRef<{
    left: number
    top: number
    right: number
    bottom: number
    width: number
    height: number
  } | null>(null)
  const isHorizontalResizeActiveRef = useRef(false)
  const profileIdRef = useRef(profileId)
  const tabIdRef = useRef(tabId)
  const onStatusRef = useRef(onStatus)
  const onReconnectRef = useRef(onReconnect)
  const closedMessageRef = useRef(closedMessage)
  const reconnectHintRef = useRef(reconnectHint)
  const onSplitPaneRef = useRef(onSplitPane)
  const onClosePaneRef = useRef(onClosePane)
  const onCloseTabRef = useRef(onCloseTab)
  const canClosePaneRef = useRef(canClosePane)
  const isReconnectingRef = useRef(false)
  const reconnectHintShownRef = useRef(false)
  const activeTerminalTabIdRef = useRef<string | null>(null)
  profileIdRef.current = profileId
  tabIdRef.current = tabId
  connectedRef.current = Boolean(connected)
  connectingRef.current = Boolean(connecting)
  isActiveRef.current = Boolean(isActive)
  sessionRevisionRef.current = sessionRevision
  onStatusRef.current = onStatus
  onReconnectRef.current = onReconnect
  closedMessageRef.current = closedMessage
  reconnectHintRef.current = reconnectHint
  onSplitPaneRef.current = onSplitPane
  onClosePaneRef.current = onClosePane
  onCloseTabRef.current = onCloseTab
  canClosePaneRef.current = canClosePane
  const { pendingPaste, pasteError, interceptPaste, resolvePaste, stopPaste } = useNetworkDevicePaste({
    protocol: sessionType === 'serial' ? 'serial' : 'ssh',
    enabled:
      (sessionType === 'serial' || (sessionType === 'ssh' && deviceMode === 'network-device')) &&
      connected &&
      isActive &&
      !connecting,
    tabId,
    revision: sessionRevision,
    hostRef,
    terminalRef,
    canSend: () =>
      connectedRef.current && isActiveRef.current && !connectingRef.current && !serialTransferBusyRef.current
  })

  useEffect(() => {
    serialTransferBusyRef.current = false
    if (sessionType !== 'serial' || !window.fileterm?.onSerialTransferProgress) {
      return
    }
    return window.fileterm.onSerialTransferProgress((progress) => {
      if (matchesSerialTransferScope(progress, tabIdRef.current, sessionRevisionRef.current)) {
        serialTransferBusyRef.current = progress.status === 'running'
        if (serialTransferBusyRef.current) stopPaste()
      }
    })
  }, [sessionType, tabId, sessionRevision, stopPaste])
  const [hasSelection, setHasSelection] = useState(false)
  const [contextMenu, setContextMenu] = useState<{ x: number; y: number; selectedText?: string } | null>(null)
  const pasteGenerationRef = useRef(0)
  // A clipboard read can outlive a reconnect or a switch away and back to the same pane.
  useLayoutEffect(() => {
    if (!isActive) return
    return () => {
      pasteGenerationRef.current++
      setContextMenu(null)
    }
  }, [isActive, tabId, sessionRevision, connected, connecting])
  const [findOpen, setFindOpen] = useState(false)
  const findOpenRef = useRef(findOpen)
  useEffect(() => {
    findOpenRef.current = findOpen
  }, [findOpen])
  const [findQuery, setFindQuery] = useState('')
  const [findMiss, setFindMiss] = useState(false)
  const [findMatchCount, setFindMatchCount] = useState(0)
  const [activeFindIndex, setActiveFindIndex] = useState(-1)
  const [findCaseSensitive, setFindCaseSensitive] = useState(false)
  const [findRegex, setFindRegex] = useState(false)
  const [terminalZoomLocked, setTerminalZoomLocked] = useState(getTerminalZoomLockedPreference)
  const terminalZoomLockedRef = useRef(false)
  const isMac = window.fileterm?.platform === 'darwin'
  const isWindowsPty = sessionType === 'local' && window.fileterm?.platform === 'win32'

  const terminalScrollController = useMemo(
    () => (terminalScrollableElement ? createTerminalScrollController(terminalRef, terminalScrollableElement) : null),
    [terminalScrollableElement]
  )

  terminalZoomLockedRef.current = terminalZoomLocked

  useEffect(() => {
    const desktopApi = window.fileterm
    if (!desktopApi) {
      return
    }

    let canceled = false
    let receivedPreferenceChange = false
    const unsubscribe = desktopApi.onUiPreferencesChanged((preferences) => {
      if (!canceled) {
        receivedPreferenceChange = true
        setTerminalZoomLockedPreference(preferences.terminalZoomLocked)
        terminalZoomLockedRef.current = preferences.terminalZoomLocked
        setTerminalZoomLocked(preferences.terminalZoomLocked)
      }
    })

    if (!hasTerminalZoomLockPreferenceLoaded()) {
      void desktopApi
        .getUiPreferences()
        .then((preferences) => {
          if (!canceled && !receivedPreferenceChange) {
            setTerminalZoomLockedPreference(preferences.terminalZoomLocked)
            terminalZoomLockedRef.current = preferences.terminalZoomLocked
            setTerminalZoomLocked(preferences.terminalZoomLocked)
          }
        })
        .catch(() => {
          // Keep the safe default (unlocked) when the preference cannot be read.
        })
    }

    return () => {
      canceled = true
      unsubscribe()
    }
  }, [])

  useEffect(() => {
    void hydrateTerminalFontSizes()
  }, [])

  const {
    buildTerminalTheme,
    applyTerminalTheme,
    buildSearchOptions,
    clearFindSelection,
    clearSearchDecorations,
    clearEphemeralHighlight,
    applyTerminalFontSize,
    syncTerminalSize,
    recoverTerminalRender,
    replaceTerminalWithTranscript,
    shouldHydrateTranscript,
    formatTerminalChunk,
    appendRenderedTranscript,
    scheduleTerminalWrite,
    buildExitAlternateScreenSequence,
    snapshotTerminalBuffer,
    runCopy,
    runPaste,
    runPasteSelection,
    runSaveSessionLog,
    openFind,
    closeFind,
    runFind,
    runClear,
    runSplitPane,
    runClosePane,
    runCloseTab,
    searchTerminal
  } = useTerminalViewActions({
    findOpen,
    findQuery,
    findCaseSensitive,
    findRegex,
    isActiveRef,
    hostRef,
    terminalRef,
    pasteGenerationRef,
    interceptPaste,
    fitAddonRef,
    terminalLogColorizerRef,
    searchAddonRef,
    resetSearchRef,
    findOpenRef,
    renderedTranscriptRef,
    pendingWriteRef,
    pendingWriteCompletionsRef,
    isWritingRef,
    suppressHydratedChunksUntilRef,
    preserveVisibleBufferRef,
    transcriptReplayGenerationRef,
    replayingTranscriptRef,
    lastSyncedSizeRef,
    tabIdRef,
    onStatusRef,
    onSplitPaneRef,
    onClosePaneRef,
    onCloseTabRef,
    setHasSelection,
    setContextMenu,
    setFindOpen,
    setFindQuery,
    setFindMatchCount,
    setActiveFindIndex,
    setFindMiss
  })

  useTerminalLifecycle({
    completionControllerRef,
    isMac,
    isWindowsPty,
    isActive,
    bootText: hydratedBootText,
    hostRef,
    setTerminalScrollableElement,
    terminalRef,
    fitAddonRef,
    terminalLogColorizerRef,
    searchAddonRef,
    resetSearchRef,
    bootTextRef,
    renderedTranscriptRef,
    pendingWriteRef,
    pendingWriteCompletionsRef,
    resizeTimerRef,
    resizeSettleTimerRef,
    pendingResizeForceRef,
    pendingResizeFreezeColsRef,
    isWritingRef,
    suppressHydratedChunksUntilRef,
    preserveVisibleBufferRef,
    bootedTabs,
    wasConnectedRef,
    inputSendFailedRef,
    imeCompositionActiveRef,
    imeCompositionTextRef,
    imeCompositionEndedAtRef,
    imeCompositionDataForwardedRef,
    replayingTranscriptRef,
    transcriptReplayGenerationRef,
    connectedRef,
    connectingRef,
    isActiveRef,
    serialTransferBusyRef,
    lastSyncedSizeRef,
    lastObservedHostRectRef,
    isHorizontalResizeActiveRef,
    profileIdRef,
    tabIdRef,
    onStatusRef,
    onReconnectRef,
    closedMessageRef,
    reconnectHintRef,
    canClosePaneRef,
    isReconnectingRef,
    reconnectHintShownRef,
    activeTerminalTabIdRef,
    findOpenRef,
    terminalZoomLockedRef,
    setHasSelection,
    setContextMenu,
    setFindMatchCount,
    setActiveFindIndex,
    setFindMiss,
    buildTerminalTheme,
    applyTerminalFontSize,
    syncTerminalSize,
    replaceTerminalWithTranscript,
    shouldHydrateTranscript,
    formatTerminalChunk,
    appendRenderedTranscript,
    scheduleTerminalWrite,
    buildExitAlternateScreenSequence,
    snapshotTerminalBuffer,
    clearSearchDecorations,
    clearEphemeralHighlight,
    runCopy,
    runPaste,
    openFind,
    closeFind,
    runSplitPane,
    runClosePane,
    runCloseTab
  })

  const {
    popup: completionPopup,
    acceptCompletion,
    selectCompletion
  } = useTerminalCompletion({
    terminalRef,
    controllerRef: completionControllerRef,
    tabId,
    profileId,
    sessionType,
    active: isActive,
    available: connected,
    blocked: findOpen || Boolean(contextMenu),
    composing: imeCompositionActiveRef,
    replaying: replayingTranscriptRef
  })

  useLayoutEffect(() => {
    if (!isActive) {
      return
    }

    let disposed = false
    let recoveryAttempts = 0
    let recoveryFrame: number | null = null
    const attemptRecovery = () => {
      if (disposed || !isActiveRef.current) {
        return
      }

      recoveryAttempts += 1
      const shouldRetry = recoverTerminalRender('activation')
      if (shouldRetry && recoveryAttempts < TERMINAL_ACTIVATION_RECOVERY_ATTEMPTS) {
        recoveryFrame = window.requestAnimationFrame(attemptRecovery)
      }
    }

    attemptRecovery()

    return () => {
      disposed = true
      if (recoveryFrame !== null) {
        window.cancelAnimationFrame(recoveryFrame)
      }
    }
  }, [isActive, recoverTerminalRender])

  useEffect(() => {
    bootTextRef.current = hydratedBootText

    // connected 提升必须放在提前 return 之前。
    //
    // 切 tab 流程：tab A(connected) → tab B(未连接) → 切回 tab A。
    //   1. 切到 B 时 onTerminalState 的 connected=false 会把 wasConnectedRef 写成 false
    //   2. 切回 A 时，React 中间态 connected 可能短暂为 false，第 1017 行不触发
    //   3. snapshot apply 完成后 connected 变 true，effect 因 connected dep 再次触发
    //   4. 但 activeTerminalTabIdRef.current === tabId（都是 A），提前 return，
    //      wasConnectedRef.current = true 永远不执行
    //   5. A 已连接，main 不再发 terminal:state，wasConnectedRef 永久卡 false
    //   6. onData 走 !wasConnectedRef 分支吞掉所有输入——"切回来无法输入"
    //
    // 把提升逻辑提到 return 之前：只要 connected 为 true，无论是否切换 tab，
    // 都把 wasConnectedRef 从 false 提升到 true。真正的断开仍由 onTerminalState
    // (line 823) 权威设置，这里只做单向提升，不会反向覆盖。
    if (connected) {
      wasConnectedRef.current = true
    }

    if (activeTerminalTabIdRef.current === tabId) {
      return
    }

    activeTerminalTabIdRef.current = tabId
    const terminal = terminalRef.current
    const host = hostRef.current
    if (!terminal || !host) {
      return
    }

    preserveVisibleBufferRef.current = false
    replaceTerminalWithTranscript(terminal, hydratedBootText)
    lastSyncedSizeRef.current = null

    const { width, height } = host.getBoundingClientRect()
    if (width > 0 && height > 0) {
      void window.fileterm?.resizeTerminal(tabId, terminal.cols, terminal.rows, Math.floor(width), Math.floor(height))
    }
  }, [connected, hydratedBootText, tabId])

  useEffect(() => {
    const applyCurrentProfileFontSize = () => {
      if (profileIdRef.current !== profileId) {
        return
      }

      applyTerminalFontSize(getTerminalFontSize(profileId))
    }

    applyCurrentProfileFontSize()
    return subscribeTerminalFontSizes(applyCurrentProfileFontSize)
  }, [profileId])

  useEffect(() => {
    bootTextRef.current = hydratedBootText
    const terminal = terminalRef.current
    if (
      !terminal ||
      connected ||
      !shouldHydrateTranscript(renderedTranscriptRef.current, hydratedBootText, wasConnectedRef.current)
    ) {
      return
    }

    replaceTerminalWithTranscript(terminal, hydratedBootText)
  }, [connected, hydratedBootText])

  useEffect(() => {
    if (!terminalRef.current) {
      return
    }

    applyTerminalTheme()
  }, [findOpen, findQuery])

  useEffect(() => {
    const root = document.documentElement
    const observer = new MutationObserver(() => {
      applyTerminalTheme()
      const terminal = terminalRef.current
      const configuredFontFamily = getConfiguredMonoFontFamily()
      if (terminal && terminal.options.fontFamily !== configuredFontFamily) {
        terminal.options.fontFamily = configuredFontFamily
        refreshTerminalRender(terminal)
      }
      if (terminal && terminal.options.fontWeight !== getTerminalFontWeight()) {
        terminal.options.fontWeight = getTerminalFontWeight()
        refreshTerminalRender(terminal)
        lastSyncedSizeRef.current = null
        if (fitAddonRef.current) syncTerminalSize(fitAddonRef.current, terminal, { force: true })
      }
      if (terminal && terminal.options.fontWeightBold !== getTerminalFontBoldWeight()) {
        terminal.options.fontWeightBold = getTerminalFontBoldWeight()
        refreshTerminalRender(terminal)
      }
      if (terminal && terminal.options.lineHeight !== getTerminalLineHeight()) {
        terminal.options.lineHeight = getTerminalLineHeight()
        refreshTerminalRender(terminal)
        lastSyncedSizeRef.current = null
        if (fitAddonRef.current) syncTerminalSize(fitAddonRef.current, terminal, { force: true })
      }
      if (terminal) {
        applyTerminalFontSize(getTerminalFontSize(profileIdRef.current))
      }
    })

    observer.observe(root, {
      attributes: true,
      attributeFilter: ['data-theme', 'style', 'class']
    })

    return () => observer.disconnect()
  }, [findOpen, findQuery])

  useEffect(() => {
    if (!findOpen) {
      return
    }

    const frame = window.requestAnimationFrame(() => {
      findInputRef.current?.focus()
      findInputRef.current?.select()
    })

    return () => window.cancelAnimationFrame(frame)
  }, [findOpen])

  useEffect(() => {
    if (!findOpen) {
      return
    }

    if (!findQuery) {
      setFindMiss(false)
      setFindMatchCount(0)
      setActiveFindIndex(-1)
      clearFindSelection()
      return
    }

    const searchAddon = searchAddonRef.current
    if (!searchAddon) {
      setFindMatchCount(0)
      setActiveFindIndex(-1)
      clearFindSelection()
      const timeout = window.setTimeout(() => setFindMiss(true), FIND_MISS_DISPLAY_DELAY_MS)
      return () => window.clearTimeout(timeout)
    }

    let found = false
    try {
      found = searchAddon.findNext(findQuery, buildSearchOptions(true))
    } catch {
      found = false
    }

    if (found) {
      setFindMiss(false)
      return
    }

    setFindMatchCount(0)
    setActiveFindIndex(-1)
    clearFindSelection()
    const timeout = window.setTimeout(() => setFindMiss(true), FIND_MISS_DISPLAY_DELAY_MS)
    return () => window.clearTimeout(timeout)
  }, [findCaseSensitive, findOpen, findQuery, findRegex])

  return {
    pendingPaste,
    pasteError,
    resolvePaste,
    completionPopup,
    acceptCompletion,
    selectCompletion,
    hostRef,
    terminalScrollController,
    findInputRef,
    hasSelection,
    contextMenu,
    findOpen,
    findQuery,
    findMiss,
    findMatchCount,
    activeFindIndex,
    findCaseSensitive,
    findRegex,
    setContextMenu,
    setFindQuery,
    setFindMiss,
    setActiveFindIndex,
    setFindCaseSensitive,
    setFindRegex,
    closeFind,
    searchTerminal,
    runCopy,
    runPaste,
    runPasteSelection,
    runFind,
    runSaveSessionLog,
    runClear,
    runSplitPane,
    runClosePane
  }
}
