import { useEffect, useRef } from 'react'
import {
  DEFAULT_FILE_ICON_THEME,
  DEFAULT_VERSION_CONTROL_FILE_ICON_THEME,
  DEFAULT_LOCAL_TERMINAL_SHELLS,
  DEFAULT_MCP_AGENT_PREFERENCES,
  DEFAULT_SSH_CONNECTION_DEFAULTS,
  type UiPreferences
} from '@fileterm/core'
import { sameOverviewSectionOrder, SETTINGS_SIDEBAR_ITEMS, type SettingsTab } from '../constants'
import { registerImportedFonts } from '../../../../app/imported-fonts'
import { t } from '../../../../i18n'
import { readTransferPreferences, type SettingsModalState } from './state'

export function useSettingsModalEffects({
  state,
  initialTab,
  visibleSettingsTabs,
  uiPreferences
}: {
  state: SettingsModalState
  initialTab: SettingsTab
  visibleSettingsTabs: Set<SettingsTab>
  uiPreferences?: UiPreferences
}) {
  const {
    activeTab,
    setActiveTab,
    desktopApi,
    updatePreviewState,
    setUpdateStatus,
    setAutoCheckUpdates,
    setUpdateChannel,
    setUpdateRoutes,
    setTerminalZoomLocked,
    setTerminalRenderer,
    setUiZoomLocked,
    setLocalTerminalShells,
    setLocalTerminalShellDrafts,
    setFilePanelRememberRatio,
    setRememberWindowSize,
    setShowMacosMenuBarIcon,
    setAppIcon,
    setUiZoomPercent,
    setUiFontScalePercent,
    setFileIconTheme,
    setVersionControlFileIconTheme,
    setMaskConnectionAddresses,
    setTopologyServiceProbeIntervalSeconds,
    setMcpAgentPreferences,
    setMcpAgentMessage,
    mcpAgentReadRevision: agentRead,
    setConnectionDefaults,
    setTransferPreferences,
    setOverviewShowStats,
    setOverviewShowRecent,
    setOverviewShowAllConnections,
    setOverviewShowQuickActions,
    setOverviewSectionOrder,
    setUpdatePreferenceLoadError,
    setImportedFonts,
    setFontImportLoadError,
    localTerminalShellScanVersion,
    setLocalTerminalShellOptions,
    setIsLoadingLocalTerminalShellOptions,
    setLocalTerminalShellError
  } = state
  const agentSaving = useRef(false)
  const { shellBaseline } = state
  const agentRefreshPending = useRef(false)
  const refreshAgent = useRef<() => void>(() => {})
  agentSaving.current = state.mcpAgentOperation === 'save'

  useEffect(() => {
    if (state.mcpAgentOperation === 'save') {
      agentRead.current += 1
      agentRefreshPending.current = true
    } else if (agentRefreshPending.current) refreshAgent.current()
  }, [state.mcpAgentOperation])

  useEffect(() => {
    if (!desktopApi) return

    let canceled = false
    setFontImportLoadError(null)
    void desktopApi
      .listImportedFonts()
      .then(async (fonts) => {
        const entries = await Promise.all(
          fonts.map(async (font) => {
            const dataUrl = await desktopApi.getImportedFontData(font.id)
            return dataUrl ? { font, dataUrl } : null
          })
        )
        if (canceled) return
        setImportedFonts(fonts)
        setFontImportLoadError(null)
        registerImportedFonts(
          entries.filter((entry): entry is { font: (typeof fonts)[number]; dataUrl: string } => entry !== null)
        )
      })
      .catch((cause: unknown) => {
        console.error('[FileTerm] 加载导入字体', cause)
        if (!canceled) setFontImportLoadError(t.themeFontImportFailed)
      })

    return () => {
      canceled = true
    }
  }, [desktopApi])

  useEffect(() => {
    setActiveTab(initialTab)
  }, [initialTab])

  useEffect(() => {
    if (visibleSettingsTabs.has(activeTab) || visibleSettingsTabs.size === 0) {
      return
    }

    const nextTab = SETTINGS_SIDEBAR_ITEMS.find((item) => visibleSettingsTabs.has(item.tab))?.tab
    if (nextTab) {
      setActiveTab(nextTab)
    }
  }, [activeTab, visibleSettingsTabs])

  useEffect(() => {
    if (updatePreviewState) {
      setUpdateStatus({
        currentVersion: desktopApi?.appVersion ?? '1.0.0',
        state:
          updatePreviewState === 'downloading' || updatePreviewState === 'downloaded' || updatePreviewState === 'error'
            ? updatePreviewState
            : 'available',
        availableVersion: '1.1.0',
        progress: updatePreviewState === 'downloading' ? 62 : updatePreviewState === 'downloaded' ? 100 : undefined,
        message: updatePreviewState === 'error' ? t.updateServerUnavailable : undefined
      })
      return
    }
    if (!desktopApi) {
      return
    }
    void desktopApi.getUpdateStatus().then(setUpdateStatus)
    return desktopApi.onUpdateStatus(setUpdateStatus)
  }, [desktopApi, updatePreviewState])

  useEffect(() => {
    if (!desktopApi) {
      return
    }

    let canceled = false
    let readRevision = 0
    refreshAgent.current = () => {
      const current = ++agentRead.current
      agentRefreshPending.current = true
      void desktopApi
        .getUiPreferences()
        .then((preferences) => {
          if (canceled || current !== agentRead.current) return
          if (agentSaving.current) {
            agentRefreshPending.current = true
            return
          }
          agentRefreshPending.current = false
          setMcpAgentPreferences({ ...DEFAULT_MCP_AGENT_PREFERENCES, ...preferences.mcpAgent })
          setMcpAgentMessage((message) => (message === t.agentMcpPreferenceLoadFailed ? null : message))
        })
        .catch(() => {
          if (canceled || current !== agentRead.current) return
          agentRefreshPending.current = true
          if (!agentSaving.current) setMcpAgentMessage(t.agentMcpPreferenceLoadFailed)
        })
    }
    const applyUiPreferences = (preferences: UiPreferences, includeOverview = true) => {
      if (canceled) return
      setUpdatePreferenceLoadError(null)
      setAutoCheckUpdates(preferences.autoCheckUpdates)
      setUpdateChannel(preferences.updateChannel)
      setUpdateRoutes(preferences.updateRoutes)
      setTerminalZoomLocked(preferences.terminalZoomLocked)
      setTerminalRenderer(preferences.terminalRenderer)
      setUiZoomLocked(preferences.uiZoomLocked)
      const previousShells = shellBaseline.current
      const nextShells = { ...DEFAULT_LOCAL_TERMINAL_SHELLS, ...preferences.localTerminalShells }
      shellBaseline.current = nextShells
      setLocalTerminalShells(nextShells)
      setLocalTerminalShellDrafts((drafts) => ({
        darwin: drafts.darwin === previousShells.darwin ? nextShells.darwin : drafts.darwin,
        linux: drafts.linux === previousShells.linux ? nextShells.linux : drafts.linux,
        win32: drafts.win32 === previousShells.win32 ? nextShells.win32 : drafts.win32
      }))
      setFilePanelRememberRatio(preferences.filePanelRememberRatio)
      setRememberWindowSize(preferences.rememberWindowSize)
      setShowMacosMenuBarIcon(preferences.showMacosMenuBarIcon)
      setAppIcon(preferences.appIcon)
      setUiZoomPercent(preferences.uiZoomPercent)
      setUiFontScalePercent(preferences.uiFontScalePercent)
      setFileIconTheme(preferences.fileIconTheme ?? DEFAULT_FILE_ICON_THEME)
      setVersionControlFileIconTheme(preferences.versionControlFileIconTheme ?? DEFAULT_VERSION_CONTROL_FILE_ICON_THEME)
      setMaskConnectionAddresses(preferences.maskConnectionAddresses)
      setTopologyServiceProbeIntervalSeconds(preferences.topologyServiceProbeIntervalSeconds)
      if (includeOverview && !agentSaving.current)
        setMcpAgentPreferences({ ...DEFAULT_MCP_AGENT_PREFERENCES, ...preferences.mcpAgent })
      setConnectionDefaults({ ...DEFAULT_SSH_CONNECTION_DEFAULTS, ...preferences.connectionDefaults })
      setTransferPreferences(readTransferPreferences(preferences))
      if (includeOverview) {
        setOverviewShowStats(preferences.overviewShowStats)
        setOverviewShowRecent(preferences.overviewShowRecent)
        setOverviewShowAllConnections(preferences.overviewShowAllConnections)
        setOverviewShowQuickActions(preferences.overviewShowQuickActions)
        setOverviewSectionOrder((currentOrder) =>
          sameOverviewSectionOrder(currentOrder, preferences.overviewSectionOrder)
            ? currentOrder
            : preferences.overviewSectionOrder
        )
      }
    }

    const refresh = () => {
      const revision = ++readRevision
      state.preferenceSync.current.revision += 1
      if (state.preferenceSync.current.pending) return
      void desktopApi.getUiPreferences().then(
        (preferences) => {
          if (!canceled && revision === readRevision && !state.preferenceSync.current.pending) {
            applyUiPreferences(preferences, false)
          }
        },
        () => {
          if (!canceled && revision === readRevision) setUpdatePreferenceLoadError(t.updatePreferenceLoadFailed)
        }
      )
    }
    state.preferenceSync.current.refresh = refresh
    const unsubscribe = desktopApi.onUiPreferencesChanged(() => {
      refresh()
      refreshAgent.current()
    })
    if (agentRefreshPending.current && !agentSaving.current) refreshAgent.current()

    if (!uiPreferences) {
      refresh()
      if (!agentSaving.current) refreshAgent.current()
    }

    return () => {
      canceled = true
      state.preferenceSync.current.refresh = () => {}
      refreshAgent.current = () => {}
      unsubscribe()
    }
  }, [desktopApi, uiPreferences])

  useEffect(() => {
    if (activeTab !== 'local-terminal' || !desktopApi) {
      return
    }

    let canceled = false
    setIsLoadingLocalTerminalShellOptions(true)
    setLocalTerminalShellError(null)
    void desktopApi
      .listLocalTerminalShells()
      .then((options) => {
        if (!canceled) {
          setLocalTerminalShellOptions(options)
        }
      })
      .catch(() => {
        if (!canceled) {
          setLocalTerminalShellError(t.localTerminalShellDetectionFailed)
        }
      })
      .finally(() => {
        if (!canceled) {
          setIsLoadingLocalTerminalShellOptions(false)
        }
      })

    return () => {
      canceled = true
    }
  }, [activeTab, desktopApi, localTerminalShellScanVersion])
}
