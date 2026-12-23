import { useCallback, useEffect, useState, type Dispatch, type SetStateAction } from 'react'
import type { WorkspaceSnapshot } from '@fileterm/core'
import {
  AI_COPILOT_MIN_WIDTH,
  DEFAULT_SIDEBAR_WIDTH,
  MONITOR_SIDEBAR_MIN_WIDTH,
  WORKSPACE_MIN_WIDTH,
  SIDEBAR_MIN_WIDTH,
  SIDEBAR_SNAP_THRESHOLD,
  STATUS_MESSAGE_TIMEOUT_MS,
  getSidebarMaxWidth
} from '../app/app-shell-utils'

function trackPanelResize(className: string, resize: (clientX: number) => void, finish: () => void) {
  let frame: number | undefined
  let clientX = 0
  const flush = () => {
    frame = undefined
    resize(clientX)
  }
  const move = (event: MouseEvent) => {
    clientX = event.clientX
    frame ??= window.requestAnimationFrame(flush)
  }
  const stop = () => {
    if (frame !== undefined) {
      window.cancelAnimationFrame(frame)
      flush()
    }
    window.getSelection()?.removeAllRanges()
    finish()
  }
  window.addEventListener('mousemove', move)
  window.addEventListener('mouseup', stop)
  window.addEventListener('blur', stop)
  document.body.classList.add(className)
  document.body.style.cursor = 'col-resize'
  document.body.style.userSelect = 'none'
  return () => {
    if (frame !== undefined) window.cancelAnimationFrame(frame)
    window.removeEventListener('mousemove', move)
    window.removeEventListener('mouseup', stop)
    window.removeEventListener('blur', stop)
    document.body.classList.remove(className)
    document.body.style.cursor = ''
    document.body.style.userSelect = ''
  }
}

export type AppResizeOptions = {
  isMainWorkspaceWindow: boolean
  isHomeWorkspaceVisible: boolean
  isResizingSidebar: boolean
  setIsResizingSidebar: Dispatch<SetStateAction<boolean>>
  setSidebarWidth: Dispatch<SetStateAction<number>>
  setActiveSidebarWidth(width: number): void
  activeSidebarWidth: number
  isResizingAiCopilot: boolean
  setIsResizingAiCopilot: Dispatch<SetStateAction<boolean>>
  setAiCopilotWidth: Dispatch<SetStateAction<number>>
  error: string | null
  setError: Dispatch<SetStateAction<string | null>>
  windowCloseRequest: { isQuit: boolean } | null
  workspace: WorkspaceSnapshot
  requestWindowCloseConfirmation(isQuit: boolean, hasActiveConnections: boolean): void
  clearWindowCloseRequest(): void
}

export function useAppResize({
  isMainWorkspaceWindow,
  isHomeWorkspaceVisible,
  isResizingSidebar,
  setIsResizingSidebar,
  setSidebarWidth,
  setActiveSidebarWidth,
  activeSidebarWidth,
  isResizingAiCopilot,
  setIsResizingAiCopilot,
  setAiCopilotWidth,
  error,
  setError,
  windowCloseRequest,
  workspace,
  requestWindowCloseConfirmation,
  clearWindowCloseRequest
}: AppResizeOptions) {
  const [isResizingHostRail, setIsResizingHostRail] = useState(false)
  const [viewportWidth, setViewportWidth] = useState(() => window.innerWidth)
  const startHostRailResize = useCallback(() => {
    window.getSelection()?.removeAllRanges()
    setIsResizingHostRail(true)
  }, [])
  const startSidebarResize = useCallback(() => {
    window.getSelection()?.removeAllRanges()
    document.body.classList.add('is-resizing-sidebar')
    setIsResizingSidebar(true)
  }, [])

  useEffect(() => {
    if (!isResizingSidebar && !isResizingHostRail) {
      return
    }
    const resize = (clientX: number) => {
      const systemSidebar =
        !isHomeWorkspaceVisible && !isResizingHostRail
          ? document.querySelector<HTMLElement>('.fs-shell > .fs-sidebar')
          : null
      const sidebar = isResizingHostRail ? document.querySelector<HTMLElement>('.fs-host-rail') : systemSidebar
      const bounds = sidebar?.getBoundingClientRect()
      const isRightDocked = systemSidebar?.parentElement?.classList.contains('has-host-rail')
      const maxWidth = getSidebarMaxWidth(window.innerWidth, isHomeWorkspaceVisible && !isResizingHostRail)
      const rawWidth = isRightDocked && bounds ? bounds.right - clientX : clientX - (bounds?.left ?? 0)
      const minWidth = systemSidebar ? MONITOR_SIDEBAR_MIN_WIDTH : SIDEBAR_MIN_WIDTH
      const nextWidth = Math.min(maxWidth, Math.max(minWidth, rawWidth))
      const setWidth = isResizingHostRail ? setSidebarWidth : setActiveSidebarWidth
      setWidth(
        Math.abs(nextWidth - DEFAULT_SIDEBAR_WIDTH) <= SIDEBAR_SNAP_THRESHOLD
          ? Math.max(DEFAULT_SIDEBAR_WIDTH, minWidth)
          : nextWidth
      )
    }
    return trackPanelResize('is-resizing-sidebar', resize, () => {
      setIsResizingSidebar(false)
      setIsResizingHostRail(false)
    })
  }, [isHomeWorkspaceVisible, isResizingSidebar, isResizingHostRail, setActiveSidebarWidth])

  useEffect(() => {
    if (!isMainWorkspaceWindow) return
    const updateViewportWidth = () => setViewportWidth(window.innerWidth)
    updateViewportWidth()
    window.addEventListener('resize', updateViewportWidth)
    return () => window.removeEventListener('resize', updateViewportWidth)
  }, [isMainWorkspaceWindow])

  const startAiCopilotResize = useCallback(() => {
    window.getSelection()?.removeAllRanges()
    document.body.classList.add('is-resizing-copilot')
    setIsResizingAiCopilot(true)
  }, [])

  useEffect(() => {
    if (!isResizingAiCopilot) {
      return
    }
    const resize = (clientX: number) => {
      const shell = document.querySelector<HTMLElement>('.fs-shell')
      const bounds = shell?.getBoundingClientRect()
      const rawWidth = (bounds?.right ?? window.innerWidth) - clientX
      const hostRailWidth = shell?.querySelector<HTMLElement>('.fs-host-rail')?.getBoundingClientRect().width ?? 0
      const systemSidebarWidth =
        shell?.querySelector<HTMLElement>(':scope > .fs-sidebar')?.getBoundingClientRect().width ?? 0
      const currentLeftWidth = hostRailWidth + systemSidebarWidth
      const available = bounds?.width ?? window.innerWidth
      const maxAllowedWidth = Math.max(
        AI_COPILOT_MIN_WIDTH,
        Math.min(600, available - currentLeftWidth - WORKSPACE_MIN_WIDTH)
      )
      const nextWidth = Math.min(maxAllowedWidth, Math.max(AI_COPILOT_MIN_WIDTH, rawWidth))
      const defaultCopilotWidth = 368
      setAiCopilotWidth(Math.abs(nextWidth - defaultCopilotWidth) <= 12 ? defaultCopilotWidth : nextWidth)
    }
    return trackPanelResize('is-resizing-copilot', resize, () => setIsResizingAiCopilot(false))
  }, [isResizingAiCopilot, setAiCopilotWidth])

  useEffect(() => {
    if (!error) {
      return
    }
    const timeoutId = window.setTimeout(() => {
      setError((current) => (current === error ? null : current))
    }, STATUS_MESSAGE_TIMEOUT_MS)
    return () => window.clearTimeout(timeoutId)
  }, [error])

  useEffect(() => {
    if (!windowCloseRequest) {
      return
    }
    const hasActive = workspace.tabs.some((tab) =>
      Boolean(tab && (tab.status === 'connecting' || tab.status === 'connected'))
    )
    requestWindowCloseConfirmation(windowCloseRequest.isQuit, hasActive)
    clearWindowCloseRequest()
  }, [windowCloseRequest, workspace.tabs, requestWindowCloseConfirmation, clearWindowCloseRequest])

  const syncViewportWidth = useCallback((nextWidth = window.innerWidth) => {
    setViewportWidth(nextWidth)
  }, [])

  // A hidden WebView's temporary viewport must not overwrite the preferred sidebar width.
  const expandedSidebarWidth = Math.min(activeSidebarWidth, getSidebarMaxWidth(viewportWidth, isHomeWorkspaceVisible))
  return {
    startSidebarResize,
    startHostRailResize,
    isResizingHostRail,
    startAiCopilotResize,
    expandedSidebarWidth,
    viewportWidth,
    syncViewportWidth
  }
}
