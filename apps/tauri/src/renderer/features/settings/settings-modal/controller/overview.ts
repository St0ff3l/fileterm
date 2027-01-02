import { useEffect, useRef, useState } from 'react'
import type { OverviewSectionId, UiPreferences, UiPreferencesInput } from '@fileterm/core'
import { usePointerSortFallback, type PointerSortTarget } from '../../../../hooks/use-pointer-sort-fallback'
import { t } from '../../../../i18n'
import { resolveManagerDropPosition, type ManagerDropPosition } from '../../../common/manager-drag'
import { sameOverviewSectionOrder } from '../constants'
import type { SettingsModalState } from './state'

export function useOverviewSettingsController({ state }: { state: SettingsModalState }) {
  const {
    desktopApi,
    overviewShowStats,
    setOverviewShowStats,
    overviewShowRecent,
    setOverviewShowRecent,
    overviewShowAllConnections,
    setOverviewShowAllConnections,
    overviewShowQuickActions,
    setOverviewShowQuickActions,
    overviewSectionOrder,
    setOverviewSectionOrder,
    draggingOverviewSection,
    setDraggingOverviewSection,
    dragOverOverviewSection,
    setDragOverOverviewSection,
    overviewDragPosition,
    setOverviewDragPosition,
    isSavingOverviewPreference,
    setIsSavingOverviewPreference,
    overviewPreferenceError,
    setOverviewPreferenceError,
    overviewDragStateRef,
    suppressOverviewCardClickRef
  } = state

  const revision = useRef(0)
  const readRequest = useRef(0)
  const saveRequest = useRef(0)
  const saving = useRef(false)
  const refreshRef = useRef<() => void>(() => {})
  const [loadError, setLoadError] = useState(false)

  const applyOverviewPreferences = (preferences: UiPreferences) => {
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

  useEffect(() => {
    if (!desktopApi) return
    let active = true
    const refresh = () => {
      const request = ++readRequest.current
      void desktopApi.getUiPreferences().then(
        (preferences) => {
          if (active && request === readRequest.current) {
            applyOverviewPreferences(preferences)
            setLoadError(false)
          }
        },
        () => {
          if (active && request === readRequest.current) setLoadError(true)
        }
      )
    }
    refreshRef.current = refresh
    const unsubscribe = desktopApi.onUiPreferencesChanged(() => {
      revision.current += 1
      refresh()
    })
    setIsSavingOverviewPreference(false)
    refresh()
    return () => {
      active = false
      saveRequest.current += 1
      saving.current = false
      refreshRef.current = () => {}
      unsubscribe()
    }
  }, [desktopApi])

  const savePreference = (input: UiPreferencesInput, optimistic: () => void, rollback: () => void) => {
    if (!desktopApi || saving.current) return
    const request = ++saveRequest.current
    const before = revision.current
    saving.current = true
    readRequest.current += 1
    optimistic()
    setOverviewPreferenceError(null)
    setIsSavingOverviewPreference(true)
    void desktopApi
      .setUiPreferences(input)
      .then((preferences) => {
        if (saveRequest.current === request && revision.current === before) {
          readRequest.current += 1
          applyOverviewPreferences(preferences)
        }
      })
      .catch(() => {
        if (saveRequest.current !== request) return
        if (revision.current === before) rollback()
        setOverviewPreferenceError(t.overviewPreferenceSaveFailed)
      })
      .finally(() => {
        if (saveRequest.current === request) {
          saving.current = false
          setIsSavingOverviewPreference(false)
          refreshRef.current()
        }
      })
  }

  const setOverviewShowStatsPreference = (nextValue: boolean) => {
    if (nextValue === overviewShowStats) return
    savePreference(
      { overviewShowStats: nextValue },
      () => setOverviewShowStats(nextValue),
      () => setOverviewShowStats(overviewShowStats)
    )
  }

  const setOverviewShowRecentPreference = (nextValue: boolean) => {
    if (nextValue === overviewShowRecent) return
    savePreference(
      { overviewShowRecent: nextValue },
      () => setOverviewShowRecent(nextValue),
      () => setOverviewShowRecent(overviewShowRecent)
    )
  }

  const setOverviewShowAllConnectionsPreference = (nextValue: boolean) => {
    if (nextValue === overviewShowAllConnections) return
    savePreference(
      { overviewShowAllConnections: nextValue },
      () => setOverviewShowAllConnections(nextValue),
      () => setOverviewShowAllConnections(overviewShowAllConnections)
    )
  }

  const setOverviewShowQuickActionsPreference = (nextValue: boolean) => {
    if (nextValue === overviewShowQuickActions) return
    savePreference(
      { overviewShowQuickActions: nextValue },
      () => setOverviewShowQuickActions(nextValue),
      () => setOverviewShowQuickActions(overviewShowQuickActions)
    )
  }

  const clearOverviewDragState = () => {
    overviewDragStateRef.current = { source: null, target: null, position: null }
    setDraggingOverviewSection(null)
    setDragOverOverviewSection(null)
    setOverviewDragPosition(null)
    window.setTimeout(() => {
      suppressOverviewCardClickRef.current = false
    }, 0)
  }

  const setOverviewDropTarget = (target: OverviewSectionId, position: ManagerDropPosition) => {
    if (overviewDragStateRef.current.target === target && overviewDragStateRef.current.position === position) {
      return
    }

    overviewDragStateRef.current.target = target
    overviewDragStateRef.current.position = position
    setDragOverOverviewSection(target)
    setOverviewDragPosition(position)
  }

  const positionForOverviewTarget = (target: PointerSortTarget | HTMLElement, clientY: number) => {
    if ('kind' in target && target.kind === 'overview-section-top') {
      return 'top' as const
    }

    const element = 'element' in target ? target.element : target
    return resolveManagerDropPosition(element, clientY, false)
  }

  const persistOverviewSectionOrder = (nextOrder: OverviewSectionId[], previousOrder: OverviewSectionId[]) => {
    savePreference(
      { overviewSectionOrder: nextOrder },
      () => setOverviewSectionOrder(nextOrder),
      () => setOverviewSectionOrder(previousOrder)
    )
  }

  const applyOverviewSectionDrop = (
    source: OverviewSectionId,
    target: OverviewSectionId,
    position: ManagerDropPosition
  ) => {
    if (source === target || position === 'inside' || isSavingOverviewPreference) return

    const previousOrder = overviewSectionOrder
    const nextOrder = overviewSectionOrder.filter((sectionId) => sectionId !== source)
    const targetIndex = nextOrder.indexOf(target)
    if (targetIndex === -1) return

    nextOrder.splice(position === 'bottom' ? targetIndex + 1 : targetIndex, 0, source)
    if (nextOrder.every((sectionId, index) => sectionId === previousOrder[index])) return
    persistOverviewSectionOrder(nextOrder, previousOrder)
  }

  const handleOverviewPointerDown = usePointerSortFallback<OverviewSectionId>({
    onStart: (sectionId) => {
      if (isSavingOverviewPreference) return
      suppressOverviewCardClickRef.current = true
      overviewDragStateRef.current = { source: sectionId, target: null, position: null }
      setDraggingOverviewSection(sectionId)
    },
    onTarget: (source, target, clientY) => {
      if (source === target.id || (target.kind !== 'overview-section' && target.kind !== 'overview-section-top')) {
        return
      }
      setOverviewDropTarget(target.id as OverviewSectionId, positionForOverviewTarget(target, clientY))
    },
    onDrop: (source, target, clientY) => {
      if (
        target &&
        (target.kind === 'overview-section' || target.kind === 'overview-section-top') &&
        source !== target.id
      ) {
        applyOverviewSectionDrop(source, target.id as OverviewSectionId, positionForOverviewTarget(target, clientY))
      }
      clearOverviewDragState()
    },
    onCancel: clearOverviewDragState
  })

  const overviewSectionMeta: Record<OverviewSectionId, { title: string; hint: string }> = {
    stats: { title: t.overviewShowStats, hint: t.overviewShowStatsHint },
    recent: { title: t.overviewShowRecent, hint: t.overviewShowRecentHint },
    allConnections: { title: t.overviewShowAllConnections, hint: t.overviewShowAllConnectionsHint },
    quickActions: { title: t.overviewShowQuickActions, hint: t.overviewShowQuickActionsHint }
  }

  return {
    overviewShowStats,
    overviewShowRecent,
    overviewShowAllConnections,
    overviewShowQuickActions,
    overviewSectionOrder,
    overviewSectionMeta,
    draggingOverviewSection,
    dragOverOverviewSection,
    overviewDragPosition,
    isSavingOverviewPreference,
    overviewPreferenceError: overviewPreferenceError ?? (loadError ? t.overviewPreferenceLoadFailed : null),
    suppressOverviewCardClickRef,
    setOverviewShowStatsPreference,
    setOverviewShowRecentPreference,
    setOverviewShowAllConnectionsPreference,
    setOverviewShowQuickActionsPreference,
    handleOverviewPointerDown,
    applyOverviewPreferences
  }
}
