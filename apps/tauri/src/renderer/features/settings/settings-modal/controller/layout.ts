import { useState } from 'react'
import type { WorkspaceMode } from '@fileterm/core'
import { t } from '../../../../i18n'
import { useCompactTabBar } from '../../../layout/use-compact-tab-bar'
import { usePillButtons } from '../../../layout/use-pill-buttons'
import { useWorkspaceMode } from '../../../layout/use-workspace-mode'
import type { UiPreferences } from '@fileterm/core'
import type { SettingsModalState } from './state'

export function useLayoutSettingsController({
  state,
  initialWorkspaceMode,
  uiPreferences
}: {
  state: SettingsModalState
  initialWorkspaceMode: WorkspaceMode
  uiPreferences?: UiPreferences
}) {
  const { desktopApi } = state
  const [workspaceMode, setWorkspaceMode] = useWorkspaceMode(desktopApi, initialWorkspaceMode)
  const [isSavingWorkspaceMode, setIsSavingWorkspaceMode] = useState(false)
  const [workspaceModeError, setWorkspaceModeError] = useState<string | null>(null)
  const [compactTabBar, setCompactTabBar] = useCompactTabBar(desktopApi, uiPreferences?.compactTabBar)
  const [isSavingCompactTabBar, setIsSavingCompactTabBar] = useState(false)
  const [compactTabBarError, setCompactTabBarError] = useState<string | null>(null)
  const [pillButtons, setPillButtons] = usePillButtons(desktopApi, uiPreferences?.pillButtons)
  const [isSavingPillButtons, setIsSavingPillButtons] = useState(false)
  const [pillButtonsError, setPillButtonsError] = useState<string | null>(null)

  const setWorkspaceModePreference = (nextValue: WorkspaceMode) => {
    if (!desktopApi || isSavingWorkspaceMode || nextValue === workspaceMode) {
      return
    }

    const previousValue = workspaceMode
    setWorkspaceMode(nextValue)
    setWorkspaceModeError(null)
    setIsSavingWorkspaceMode(true)
    void desktopApi
      .setUiPreferences({ workspaceMode: nextValue })
      .then((preferences) => setWorkspaceMode(preferences.workspaceMode))
      .catch(() => {
        setWorkspaceMode(previousValue)
        setWorkspaceModeError(t.workspaceModeSaveFailed)
      })
      .finally(() => setIsSavingWorkspaceMode(false))
  }

  const setCompactTabBarPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingCompactTabBar || nextValue === compactTabBar) {
      return
    }

    const previousValue = compactTabBar
    setCompactTabBar(nextValue)
    setCompactTabBarError(null)
    setIsSavingCompactTabBar(true)
    void desktopApi
      .setUiPreferences({ compactTabBar: nextValue })
      .then((preferences) => setCompactTabBar(preferences.compactTabBar))
      .catch(() => {
        setCompactTabBar(previousValue)
        setCompactTabBarError(t.compactTabBarSaveFailed)
      })
      .finally(() => setIsSavingCompactTabBar(false))
  }

  const setPillButtonsPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingPillButtons || nextValue === pillButtons) {
      return
    }

    const previousValue = pillButtons
    setPillButtons(nextValue)
    setPillButtonsError(null)
    setIsSavingPillButtons(true)
    void desktopApi
      .setUiPreferences({ pillButtons: nextValue })
      .then((preferences) => {
        if (typeof preferences?.pillButtons === 'boolean') {
          setPillButtons(preferences.pillButtons)
        }
      })
      .catch(() => {
        setPillButtons(previousValue)
        setPillButtonsError(t.pillButtonsSaveFailed)
      })
      .finally(() => setIsSavingPillButtons(false))
  }

  return {
    workspaceMode,
    isSavingWorkspaceMode,
    workspaceModeError,
    setWorkspaceModePreference,
    compactTabBar,
    isSavingCompactTabBar,
    compactTabBarError,
    setCompactTabBarPreference,
    pillButtons,
    isSavingPillButtons,
    pillButtonsError,
    setPillButtonsPreference
  }
}
