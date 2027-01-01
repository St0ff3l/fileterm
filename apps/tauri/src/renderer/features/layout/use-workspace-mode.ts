import { useCallback, useEffect, useLayoutEffect, useRef, useState } from 'react'
import { DEFAULT_WORKSPACE_MODE, type FileTermDesktopApi, type WorkspaceMode } from '@fileterm/core'

function normalizeWorkspaceMode(value: unknown): WorkspaceMode {
  return value === 'server-management' ? 'server-management' : DEFAULT_WORKSPACE_MODE
}

export function useWorkspaceMode(desktopApi: FileTermDesktopApi | undefined, initialMode?: WorkspaceMode) {
  const [workspaceMode, setValue] = useState(() => normalizeWorkspaceMode(initialMode))
  const [loadError, setLoadError] = useState(false)
  const revision = useRef(0)
  const request = useRef(0)
  const setWorkspaceMode = useCallback((value: WorkspaceMode) => {
    request.current += 1
    setValue(normalizeWorkspaceMode(value))
  }, [])

  useLayoutEffect(() => {
    if (initialMode !== undefined) {
      revision.current += 1
      setWorkspaceMode(initialMode)
    }
  }, [initialMode, setWorkspaceMode])

  useEffect(() => {
    if (!desktopApi) return

    let canceled = false
    const refresh = () => {
      const current = ++request.current
      void desktopApi
        .getUiPreferences()
        .then((preferences) => {
          if (!canceled && current === request.current) {
            setValue(normalizeWorkspaceMode(preferences.workspaceMode))
            setLoadError(false)
          }
        })
        .catch(() => {
          if (!canceled && current === request.current) setLoadError(true)
        })
    }
    const unsubscribe = desktopApi.onUiPreferencesChanged(() => {
      revision.current += 1
      refresh()
    })
    refresh()

    return () => {
      canceled = true
      unsubscribe()
    }
  }, [desktopApi])

  return [workspaceMode, setWorkspaceMode, revision, loadError] as const
}
