import { useRef, useState } from 'react'
import {
  DEFAULT_LOCAL_TERMINAL_SHELLS,
  DEFAULT_SSH_CONNECTION_DEFAULTS,
  type FileIconTheme,
  type LocalTerminalPlatform,
  type LocalTerminalShellPreferences,
  type SshConnectionDefaults,
  type UiPreferences,
  type UiPreferencesInput
} from '@fileterm/core'
import { t } from '../../../../i18n'
import { setTerminalRendererPreference as setActiveTerminalRendererPreference } from '../../../../app/terminal-renderer-preference'
import { LOCAL_TERMINAL_SHELL_CONFIGS, localTerminalShellOptionsFor } from '../constants'
import type { SettingsModalState } from './state'

class PreferenceChangedWhileSaving extends Error {}

export function useSettingsPreferencesController({ state }: { state: SettingsModalState }) {
  const {
    desktopApi,
    updateStatus,
    setAutoCheckUpdates,
    autoCheckUpdates,
    updateChannel,
    setUpdateChannel,
    isSavingUpdatePreference,
    setIsSavingUpdatePreference,
    updatePreferenceError,
    updatePreferenceLoadError,
    setUpdatePreferenceError,
    terminalZoomLocked,
    setTerminalZoomLocked,
    terminalRenderer,
    setTerminalRenderer,
    isSavingTerminalRendererPreference,
    setIsSavingTerminalRendererPreference,
    terminalRendererPreferenceError,
    setTerminalRendererPreferenceError,
    isSavingTerminalZoomPreference,
    setIsSavingTerminalZoomPreference,
    terminalZoomPreferenceError,
    setTerminalZoomPreferenceError,
    uiZoomLocked,
    setUiZoomLocked,
    isSavingUiZoomPreference,
    setIsSavingUiZoomPreference,
    uiZoomPreferenceError,
    setUiZoomPreferenceError,
    localTerminalShells,
    setLocalTerminalShells,
    localTerminalShellDrafts,
    setLocalTerminalShellDrafts,
    localTerminalShellOptions,
    isLoadingLocalTerminalShellOptions,
    setLocalTerminalShellScanVersion,
    isSavingLocalTerminalShells,
    setIsSavingLocalTerminalShells,
    localTerminalShellMessage,
    setLocalTerminalShellMessage,
    localTerminalShellError,
    setLocalTerminalShellError,
    filePanelRememberRatio,
    setFilePanelRememberRatio,
    isSavingFilePanelPreference,
    setIsSavingFilePanelPreference,
    filePanelPreferenceError,
    setFilePanelPreferenceError,
    rememberWindowSize,
    setRememberWindowSize,
    isSavingWindowSizePreference,
    setIsSavingWindowSizePreference,
    windowSizePreferenceError,
    setWindowSizePreferenceError,
    showMacosMenuBarIcon,
    setShowMacosMenuBarIcon,
    isSavingMacosMenuBarIcon,
    setIsSavingMacosMenuBarIcon,
    macosMenuBarIconPreferenceError,
    setMacosMenuBarIconPreferenceError,
    maskConnectionAddresses,
    setMaskConnectionAddresses,
    topologyServiceProbeIntervalSeconds,
    setTopologyServiceProbeIntervalSeconds,
    isSavingTopologyServiceProbeInterval,
    setIsSavingTopologyServiceProbeInterval,
    topologyServiceProbeIntervalError,
    setTopologyServiceProbeIntervalError,
    isSavingMaskConnectionAddresses,
    setIsSavingMaskConnectionAddresses,
    maskConnectionAddressesError,
    setMaskConnectionAddressesError,
    appIcon,
    setAppIcon,
    appIconPreferenceError,
    setAppIconPreferenceError,
    uiZoomPercent,
    setUiZoomPercent,
    isSavingUiZoomPercent,
    setIsSavingUiZoomPercent,
    uiZoomPercentError,
    setUiZoomPercentError,
    uiFontScalePercent,
    setUiFontScalePercent,
    isSavingUiFontScalePercent,
    setIsSavingUiFontScalePercent,
    uiFontScalePercentError,
    setUiFontScalePercentError,
    fileIconTheme,
    setFileIconTheme,
    fileIconThemeError,
    setFileIconThemeError,
    versionControlFileIconTheme,
    setVersionControlFileIconTheme,
    versionControlFileIconThemeError,
    setVersionControlFileIconThemeError,
    connectionDefaults,
    setConnectionDefaults,
    isSavingConnectionDefaults,
    setIsSavingConnectionDefaults,
    connectionDefaultsError,
    setConnectionDefaultsError,
    transferPreferences,
    setTransferPreferences,
    isSavingTransferPreference,
    setIsSavingTransferPreference,
    transferPreferenceError,
    setTransferPreferenceError
  } = state
  const savePreferences = (input: UiPreferencesInput) => {
    const sync = state.preferenceSync.current
    sync.pending += 1
    sync.refresh()
    const startedAt = sync.revision
    return desktopApi!
      .setUiPreferences(input)
      .then(async () => {
        let revision: number
        let preferences: UiPreferences
        do {
          revision = sync.revision
          preferences = await desktopApi!.getUiPreferences()
        } while (revision !== sync.revision)
        return preferences
      })
      .catch((error: unknown) => {
        if (startedAt !== sync.revision) throw new PreferenceChangedWhileSaving()
        throw error
      })
      .finally(() => {
        sync.pending -= 1
        window.setTimeout(() => sync.refresh(), 0)
      })
  }

  const platformLabel = (() => {
    const platform = desktopApi?.platform ?? 'unknown'
    const arch = desktopApi?.arch ?? 'unknown'
    if (platform === 'darwin') {
      if (arch === 'arm64') return 'macOS (Apple Silicon)'
      if (arch === 'x64' || arch === 'x86_64') return 'macOS (Intel)'
      return `macOS (${arch})`
    }
    if (platform === 'win32') {
      return arch === 'arm64' ? 'Windows (ARM)' : `Windows (${arch})`
    }
    if (platform === 'linux') {
      return `Linux (${arch})`
    }
    if (platform === 'web') {
      return `Web (${arch})`
    }
    return `${platform} / ${arch}`
  })()

  const currentLocalTerminalPlatform: LocalTerminalPlatform | null =
    desktopApi?.platform === 'win32' || desktopApi?.platform === 'darwin' || desktopApi?.platform === 'linux'
      ? desktopApi.platform
      : null
  const currentLocalTerminalShellConfig = currentLocalTerminalPlatform
    ? (LOCAL_TERMINAL_SHELL_CONFIGS.find((config) => config.platform === currentLocalTerminalPlatform) ?? null)
    : null
  const currentLocalTerminalShellOptions = currentLocalTerminalShellConfig
    ? localTerminalShellOptionsFor(localTerminalShellOptions)
    : []

  const setUpdateCheckPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingUpdatePreference || nextValue === autoCheckUpdates) {
      return
    }

    const previousValue = autoCheckUpdates
    setAutoCheckUpdates(nextValue)
    setUpdatePreferenceError(null)
    setIsSavingUpdatePreference(true)
    void savePreferences({ autoCheckUpdates: nextValue })
      .then((preferences) => setAutoCheckUpdates(preferences.autoCheckUpdates))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setAutoCheckUpdates(previousValue)
        setUpdatePreferenceError(t.updatePreferenceSaveFailed)
      })
      .finally(() => setIsSavingUpdatePreference(false))
  }

  const setTopologyServiceProbeIntervalPreference = (
    nextValue: UiPreferences['topologyServiceProbeIntervalSeconds']
  ) => {
    if (!desktopApi || isSavingTopologyServiceProbeInterval || nextValue === topologyServiceProbeIntervalSeconds) {
      return
    }

    const previousValue = topologyServiceProbeIntervalSeconds
    setTopologyServiceProbeIntervalSeconds(nextValue)
    setTopologyServiceProbeIntervalError(null)
    setIsSavingTopologyServiceProbeInterval(true)
    void savePreferences({ topologyServiceProbeIntervalSeconds: nextValue })
      .then((preferences) => setTopologyServiceProbeIntervalSeconds(preferences.topologyServiceProbeIntervalSeconds))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setTopologyServiceProbeIntervalSeconds(previousValue)
        setTopologyServiceProbeIntervalError(t.topologyServiceProbeIntervalSaveFailed)
      })
      .finally(() => setIsSavingTopologyServiceProbeInterval(false))
  }

  const setUpdateChannelPreference = (nextValue: UiPreferences['updateChannel']) => {
    if (!desktopApi || isSavingUpdatePreference || nextValue === updateChannel) {
      return
    }

    const previousValue = updateChannel
    setUpdateChannel(nextValue)
    setUpdatePreferenceError(null)
    setIsSavingUpdatePreference(true)
    void savePreferences({ updateChannel: nextValue })
      .then((preferences) => {
        setUpdateChannel(preferences.updateChannel)
        void desktopApi.checkForUpdates().catch(() => undefined)
      })
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setUpdateChannel(previousValue)
        setUpdatePreferenceError(t.updatePreferenceSaveFailed)
      })
      .finally(() => setIsSavingUpdatePreference(false))
  }

  const setConnectionDefault = <K extends keyof SshConnectionDefaults>(key: K, value: SshConnectionDefaults[K]) => {
    if (!desktopApi || isSavingConnectionDefaults || connectionDefaults[key] === value) {
      return
    }

    const previousDefaults = connectionDefaults
    const nextDefaults = { ...connectionDefaults, [key]: value }
    setConnectionDefaults(nextDefaults)
    setConnectionDefaultsError(null)
    setIsSavingConnectionDefaults(true)
    void savePreferences({ connectionDefaults: { [key]: value } })
      .then((preferences) =>
        setConnectionDefaults({ ...DEFAULT_SSH_CONNECTION_DEFAULTS, ...preferences.connectionDefaults })
      )
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setConnectionDefaults(previousDefaults)
        setConnectionDefaultsError(t.connectionDefaultsSaveFailed)
      })
      .finally(() => setIsSavingConnectionDefaults(false))
  }

  const setTerminalZoomLockPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingTerminalZoomPreference || nextValue === terminalZoomLocked) {
      return
    }

    const previousValue = terminalZoomLocked
    setTerminalZoomLocked(nextValue)
    setTerminalZoomPreferenceError(null)
    setIsSavingTerminalZoomPreference(true)
    void savePreferences({ terminalZoomLocked: nextValue })
      .then((preferences) => setTerminalZoomLocked(preferences.terminalZoomLocked))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setTerminalZoomLocked(previousValue)
        setTerminalZoomPreferenceError(t.terminalZoomPreferenceSaveFailed)
      })
      .finally(() => setIsSavingTerminalZoomPreference(false))
  }

  const saveTerminalRendererPreference = (nextValue: UiPreferences['terminalRenderer']) => {
    if (!desktopApi || isSavingTerminalRendererPreference || nextValue === terminalRenderer) return

    const previousValue = terminalRenderer
    setTerminalRenderer(nextValue)
    setActiveTerminalRendererPreference(nextValue)
    setTerminalRendererPreferenceError(null)
    setIsSavingTerminalRendererPreference(true)
    void savePreferences({ terminalRenderer: nextValue })
      .then((preferences) => {
        setTerminalRenderer(preferences.terminalRenderer)
        setActiveTerminalRendererPreference(preferences.terminalRenderer)
      })
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setTerminalRenderer(previousValue)
        if (!(error instanceof PreferenceChangedWhileSaving)) setActiveTerminalRendererPreference(previousValue)
        setTerminalRendererPreferenceError(t.terminalRendererPreferenceSaveFailed)
      })
      .finally(() => setIsSavingTerminalRendererPreference(false))
  }

  const setUiZoomLockPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingUiZoomPreference || nextValue === uiZoomLocked) {
      return
    }

    const previousValue = uiZoomLocked
    setUiZoomLocked(nextValue)
    setUiZoomPreferenceError(null)
    setIsSavingUiZoomPreference(true)
    void savePreferences({ uiZoomLocked: nextValue })
      .then((preferences) => setUiZoomLocked(preferences.uiZoomLocked))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setUiZoomLocked(previousValue)
        setUiZoomPreferenceError(t.uiZoomPreferenceSaveFailed)
      })
      .finally(() => setIsSavingUiZoomPreference(false))
  }

  const updateLocalTerminalShellDraft = (platform: LocalTerminalPlatform, value: string) => {
    setLocalTerminalShellDrafts((current) => ({ ...current, [platform]: value }))
    setLocalTerminalShellMessage(null)
    setLocalTerminalShellError(null)
  }

  const localTerminalShellsDirty = currentLocalTerminalShellConfig
    ? localTerminalShellDrafts[currentLocalTerminalShellConfig.platform] !==
      localTerminalShells[currentLocalTerminalShellConfig.platform]
    : false

  const saveLocalTerminalShells = () => {
    if (!desktopApi || !currentLocalTerminalShellConfig || isSavingLocalTerminalShells || !localTerminalShellsDirty) {
      return
    }

    const previousShells = localTerminalShells
    const platform = currentLocalTerminalShellConfig.platform
    const nextShells: Partial<LocalTerminalShellPreferences> = {
      [platform]: localTerminalShellDrafts[platform]
    }
    setLocalTerminalShellError(null)
    setLocalTerminalShellMessage(null)
    setIsSavingLocalTerminalShells(true)
    void savePreferences({ localTerminalShells: nextShells })
      .then((preferences) => {
        const savedShells = { ...DEFAULT_LOCAL_TERMINAL_SHELLS, ...preferences.localTerminalShells }
        state.shellBaseline.current = savedShells
        setLocalTerminalShells(savedShells)
        setLocalTerminalShellDrafts(savedShells)
        setLocalTerminalShellMessage(t.localTerminalShellSaved)
      })
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setLocalTerminalShells(previousShells)
        setLocalTerminalShellError(t.localTerminalShellSaveFailed)
      })
      .finally(() => setIsSavingLocalTerminalShells(false))
  }

  const setFilePanelRememberRatioPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingFilePanelPreference || nextValue === filePanelRememberRatio) {
      return
    }

    const previousValue = filePanelRememberRatio
    setFilePanelRememberRatio(nextValue)
    setFilePanelPreferenceError(null)
    setIsSavingFilePanelPreference(true)
    void savePreferences({ filePanelRememberRatio: nextValue })
      .then((preferences) => setFilePanelRememberRatio(preferences.filePanelRememberRatio))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setFilePanelRememberRatio(previousValue)
        setFilePanelPreferenceError(t.filePanelPreferenceSaveFailed)
      })
      .finally(() => setIsSavingFilePanelPreference(false))
  }

  const setTransferPreference = (key: keyof typeof transferPreferences, nextValue: boolean) => {
    const previousValue = transferPreferences[key]
    if (!desktopApi || isSavingTransferPreference || nextValue === previousValue) return

    const apply = (value: boolean) => setTransferPreferences((current) => ({ ...current, [key]: value }))
    apply(nextValue)
    setTransferPreferenceError(null)
    setIsSavingTransferPreference(true)
    void savePreferences({ [key]: nextValue })
      .then((preferences) => apply(preferences[key]))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) apply(previousValue)
        setTransferPreferenceError(
          key === 'sftpConcurrentReads' ? t.sftpConcurrentReadsSaveFailed : t.transferSidebarPreferenceSaveFailed
        )
      })
      .finally(() => setIsSavingTransferPreference(false))
  }

  const setRememberWindowSizePreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingWindowSizePreference || nextValue === rememberWindowSize) {
      return
    }

    const previousValue = rememberWindowSize
    setRememberWindowSize(nextValue)
    setWindowSizePreferenceError(null)
    setIsSavingWindowSizePreference(true)
    void savePreferences({ rememberWindowSize: nextValue })
      .then((preferences) => setRememberWindowSize(preferences.rememberWindowSize))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setRememberWindowSize(previousValue)
        setWindowSizePreferenceError(t.windowSizePreferenceSaveFailed)
      })
      .finally(() => setIsSavingWindowSizePreference(false))
  }

  const setUiZoomPercentPreference = (nextValue: number) => {
    if (!desktopApi || isSavingUiZoomPercent || nextValue === uiZoomPercent) {
      return
    }

    const previousValue = uiZoomPercent
    setUiZoomPercent(nextValue)
    setUiZoomPercentError(null)
    setIsSavingUiZoomPercent(true)
    void savePreferences({ uiZoomPercent: nextValue })
      .then((preferences) => setUiZoomPercent(preferences.uiZoomPercent))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setUiZoomPercent(previousValue)
        setUiZoomPercentError(t.uiZoomPercentSaveFailed)
      })
      .finally(() => setIsSavingUiZoomPercent(false))
  }

  const setUiFontScalePercentPreference = (nextValue: number) => {
    if (!desktopApi || isSavingUiFontScalePercent || nextValue === uiFontScalePercent) {
      return
    }

    const previousValue = uiFontScalePercent
    setUiFontScalePercent(nextValue)
    setUiFontScalePercentError(null)
    setIsSavingUiFontScalePercent(true)
    void savePreferences({ uiFontScalePercent: nextValue })
      .then((preferences) => setUiFontScalePercent(preferences.uiFontScalePercent))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setUiFontScalePercent(previousValue)
        setUiFontScalePercentError(t.uiFontScalePercentSaveFailed)
      })
      .finally(() => setIsSavingUiFontScalePercent(false))
  }

  const [pendingFileIconTheme, setPendingFileIconTheme] = useState<FileIconTheme | null>(null)
  const setFileIconThemePreference = async (nextValue: FileIconTheme) => {
    if (!desktopApi || pendingFileIconTheme !== null || nextValue === fileIconTheme) return
    setPendingFileIconTheme(nextValue)
    setFileIconThemeError(null)
    try {
      const saved = await savePreferences({ fileIconTheme: nextValue })
      setFileIconTheme(saved.fileIconTheme)
    } catch {
      setFileIconThemeError(t.fileIconThemeSaveFailed)
    } finally {
      setPendingFileIconTheme(null)
    }
  }

  const [pendingVersionControlFileIconTheme, setPendingVersionControlFileIconTheme] = useState<FileIconTheme | null>(
    null
  )
  const setVersionControlFileIconThemePreference = async (nextValue: FileIconTheme) => {
    if (!desktopApi || pendingVersionControlFileIconTheme !== null || nextValue === versionControlFileIconTheme) return
    setPendingVersionControlFileIconTheme(nextValue)
    setVersionControlFileIconThemeError(null)
    try {
      const saved = await savePreferences({ versionControlFileIconTheme: nextValue })
      setVersionControlFileIconTheme(saved.versionControlFileIconTheme)
    } catch {
      setVersionControlFileIconThemeError(t.versionControlFileIconThemeSaveFailed)
    } finally {
      setPendingVersionControlFileIconTheme(null)
    }
  }

  const setMaskConnectionAddressesPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingMaskConnectionAddresses || nextValue === maskConnectionAddresses) {
      return
    }

    const previousValue = maskConnectionAddresses
    setMaskConnectionAddresses(nextValue)
    setMaskConnectionAddressesError(null)
    setIsSavingMaskConnectionAddresses(true)
    void savePreferences({ maskConnectionAddresses: nextValue })
      .then((preferences) => setMaskConnectionAddresses(preferences.maskConnectionAddresses))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setMaskConnectionAddresses(previousValue)
        setMaskConnectionAddressesError(t.maskConnectionAddressesSaveFailed)
      })
      .finally(() => setIsSavingMaskConnectionAddresses(false))
  }

  const setMacosMenuBarIconPreference = (nextValue: boolean) => {
    if (
      !desktopApi ||
      desktopApi.platform !== 'darwin' ||
      isSavingMacosMenuBarIcon ||
      nextValue === showMacosMenuBarIcon
    ) {
      return
    }

    const previousValue = showMacosMenuBarIcon
    setShowMacosMenuBarIcon(nextValue)
    setMacosMenuBarIconPreferenceError(null)
    setIsSavingMacosMenuBarIcon(true)
    void savePreferences({ showMacosMenuBarIcon: nextValue })
      .then((preferences) => setShowMacosMenuBarIcon(preferences.showMacosMenuBarIcon))
      .catch((error: unknown) => {
        if (!(error instanceof PreferenceChangedWhileSaving)) setShowMacosMenuBarIcon(previousValue)
        setMacosMenuBarIconPreferenceError(t.macosMenuBarIconPreferenceSaveFailed)
      })
      .finally(() => setIsSavingMacosMenuBarIcon(false))
  }

  // Keep the latest selection visible while preference events update the saved value.
  const [pendingIcon, setPendingIcon] = useState<UiPreferences['appIcon'] | null>(null)
  const requestedIcon = useRef<UiPreferences['appIcon'] | null>(null)
  const setAppIconPreference = async (nextValue: UiPreferences['appIcon']) => {
    if (!desktopApi || !['darwin', 'win32', 'linux'].includes(desktopApi.platform)) return

    const pending = requestedIcon.current
    if (nextValue === (pending ?? appIcon)) return
    requestedIcon.current = nextValue
    setPendingIcon(nextValue)
    setAppIconPreferenceError(null)
    if (pending !== null) return

    // Serialize native icon changes and coalesce clicks made during the same save.
    while (requestedIcon.current !== null) {
      const saving: UiPreferences['appIcon'] = requestedIcon.current
      try {
        const preferences = await savePreferences({ appIcon: saving })
        setAppIcon(preferences.appIcon)
      } catch {
        if (requestedIcon.current === saving) setAppIconPreferenceError(t.appIconPreferenceSaveFailed)
      }
      if (requestedIcon.current === saving) requestedIcon.current = null
    }
    setPendingIcon(null)
  }

  return {
    saveUiPreferences: savePreferences,
    updateStatus,
    autoCheckUpdates,
    isSavingUpdatePreference,
    updatePreferenceError,
    updatePreferenceLoadError,
    setUpdateCheckPreference,
    updateChannel,
    setUpdateChannelPreference,
    updateRoutes: state.updateRoutes,
    setUpdateRoutes: state.setUpdateRoutes,
    setIsSavingUpdatePreference,
    platformLabel,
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
    localTerminalShellMessage,
    connectionDefaults,
    isSavingConnectionDefaults,
    setConnectionDefault,
    connectionDefaultsError,
    ...transferPreferences,
    isSavingTransferPreference,
    transferPreferenceError,
    setTransferPreference,
    terminalZoomLocked,
    terminalRenderer,
    isSavingTerminalRendererPreference,
    terminalRendererPreferenceError,
    saveTerminalRendererPreference,
    isSavingTerminalZoomPreference,
    terminalZoomPreferenceError,
    setTerminalZoomLockPreference,
    uiZoomLocked,
    isSavingUiZoomPreference,
    uiZoomPreferenceError,
    setUiZoomLockPreference,
    filePanelRememberRatio,
    isSavingFilePanelPreference,
    filePanelPreferenceError,
    setFilePanelRememberRatioPreference,
    rememberWindowSize,
    isSavingWindowSizePreference,
    windowSizePreferenceError,
    setRememberWindowSizePreference,
    showMacosMenuBarIcon,
    isSavingMacosMenuBarIcon,
    macosMenuBarIconPreferenceError,
    setMacosMenuBarIconPreference,
    appIcon: pendingIcon ?? appIcon,
    isSavingAppIcon: pendingIcon !== null,
    appIconPreferenceError,
    setAppIconPreference,
    uiZoomPercent,
    isSavingUiZoomPercent,
    uiZoomPercentError,
    setUiZoomPercentPreference,
    uiFontScalePercent,
    isSavingUiFontScalePercent,
    uiFontScalePercentError,
    setUiFontScalePercentPreference,
    fileIconTheme: pendingFileIconTheme ?? fileIconTheme,
    isSavingFileIconTheme: pendingFileIconTheme !== null,
    fileIconThemeError,
    setFileIconThemePreference,
    versionControlFileIconTheme: pendingVersionControlFileIconTheme ?? versionControlFileIconTheme,
    isSavingVersionControlFileIconTheme: pendingVersionControlFileIconTheme !== null,
    versionControlFileIconThemeError,
    setVersionControlFileIconThemePreference,
    maskConnectionAddresses,
    isSavingMaskConnectionAddresses,
    maskConnectionAddressesError,
    setMaskConnectionAddressesPreference,
    topologyServiceProbeIntervalSeconds,
    isSavingTopologyServiceProbeInterval,
    topologyServiceProbeIntervalError,
    setTopologyServiceProbeIntervalPreference
  }
}
