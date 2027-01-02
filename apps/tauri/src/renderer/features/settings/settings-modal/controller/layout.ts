import { useEffect, useRef, useState } from 'react'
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
  const [workspaceMode, setWorkspaceMode, workspaceRevision, workspaceLoadError] = useWorkspaceMode(
    desktopApi,
    initialWorkspaceMode
  )
  const [isSavingWorkspaceMode, setIsSavingWorkspaceMode] = useState(false)
  const [workspaceModeError, setWorkspaceModeError] = useState<string | null>(null)
  const workspaceSaving = useRef(false)
  const workspaceRequest = useRef(0)
  useEffect(() => {
    setIsSavingWorkspaceMode(false)
    return () => {
      workspaceRequest.current += 1
      workspaceSaving.current = false
    }
  }, [desktopApi])
  const [compactTabBar, setCompactTabBar, compactRevision] = useCompactTabBar(desktopApi, uiPreferences?.compactTabBar)
  const [isSavingCompactTabBar, setIsSavingCompactTabBar] = useState(false)
  const [compactTabBarError, setCompactTabBarError] = useState<string | null>(null)
  const [pillButtons, setPillButtons, pillRevision] = usePillButtons(desktopApi, uiPreferences?.pillButtons)
  const [isSavingPillButtons, setIsSavingPillButtons] = useState(false)
  const [pillButtonsError, setPillButtonsError] = useState<string | null>(null)

  const setWorkspaceModePreference = (nextValue: WorkspaceMode) => {
    if (!desktopApi || workspaceSaving.current || nextValue === workspaceMode) {
      return
    }

    const previousValue = workspaceMode
    const revision = workspaceRevision.current
    const request = ++workspaceRequest.current
    workspaceSaving.current = true
    setWorkspaceMode(nextValue)
    setWorkspaceModeError(null)
    setIsSavingWorkspaceMode(true)
    void desktopApi
      .setUiPreferences({ workspaceMode: nextValue })
      .then((preferences) => {
        if (workspaceRequest.current === request && workspaceRevision.current === revision) {
          setWorkspaceMode(preferences.workspaceMode)
        }
      })
      .catch(() => {
        if (workspaceRequest.current !== request) return
        if (workspaceRevision.current === revision) setWorkspaceMode(previousValue)
        setWorkspaceModeError(t.workspaceModeSaveFailed)
      })
      .finally(() => {
        if (workspaceRequest.current === request) {
          workspaceSaving.current = false
          setIsSavingWorkspaceMode(false)
        }
      })
  }

  const setCompactTabBarPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingCompactTabBar || nextValue === compactTabBar) {
      return
    }

    const previousValue = compactTabBar
    const revision = compactRevision.current
    setCompactTabBar(nextValue)
    setCompactTabBarError(null)
    setIsSavingCompactTabBar(true)
    void desktopApi
      .setUiPreferences({ compactTabBar: nextValue })
      .then((preferences) => {
        if (compactRevision.current === revision) setCompactTabBar(preferences.compactTabBar)
      })
      .catch(() => {
        if (compactRevision.current === revision) setCompactTabBar(previousValue)
        setCompactTabBarError(t.compactTabBarSaveFailed)
      })
      .finally(() => setIsSavingCompactTabBar(false))
  }

  const setPillButtonsPreference = (nextValue: boolean) => {
    if (!desktopApi || isSavingPillButtons || nextValue === pillButtons) {
      return
    }

    const previousValue = pillButtons
    const revision = pillRevision.current
    setPillButtons(nextValue)
    setPillButtonsError(null)
    setIsSavingPillButtons(true)
    void desktopApi
      .setUiPreferences({ pillButtons: nextValue })
      .then((preferences) => {
        if (pillRevision.current === revision && typeof preferences?.pillButtons === 'boolean') {
          setPillButtons(preferences.pillButtons)
        }
      })
      .catch(() => {
        if (pillRevision.current === revision) setPillButtons(previousValue)
        setPillButtonsError(t.pillButtonsSaveFailed)
      })
      .finally(() => setIsSavingPillButtons(false))
  }

  return {
    workspaceMode,
    isSavingWorkspaceMode,
    workspaceModeError: workspaceModeError ?? (workspaceLoadError ? t.workspaceModeLoadFailed : null),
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
