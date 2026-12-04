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

export type AppResizeOptions = {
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
    const onMouseMove = (event: globalThis.MouseEvent) => {
      const systemSidebar =
        !isHomeWorkspaceVisible && !isResizingHostRail
          ? document.querySelector<HTMLElement>('.fs-shell > .fs-sidebar')
          : null
      const sidebar = isResizingHostRail ? document.querySelector<HTMLElement>('.fs-host-rail') : systemSidebar
      const bounds = sidebar?.getBoundingClientRect()
      const isRightDocked = systemSidebar?.parentElement?.classList.contains('has-host-rail')
      const maxWidth = getSidebarMaxWidth(window.innerWidth, isHomeWorkspaceVisible && !isResizingHostRail)
      const rawWidth = isRightDocked && bounds ? bounds.right - event.clientX : event.clientX - (bounds?.left ?? 0)
      const minWidth = systemSidebar ? MONITOR_SIDEBAR_MIN_WIDTH : SIDEBAR_MIN_WIDTH
      const nextWidth = Math.min(maxWidth, Math.max(minWidth, rawWidth))
      const setWidth = isResizingHostRail ? setSidebarWidth : setActiveSidebarWidth
      setWidth(
        Math.abs(nextWidth - DEFAULT_SIDEBAR_WIDTH) <= SIDEBAR_SNAP_THRESHOLD
          ? Math.max(DEFAULT_SIDEBAR_WIDTH, minWidth)
          : nextWidth
      )
    }
    const onMouseUp = () => {
      window.getSelection()?.removeAllRanges()
      setIsResizingSidebar(false)
      setIsResizingHostRail(false)
    }
    window.addEventListener('mousemove', onMouseMove)
    window.addEventListener('mouseup', onMouseUp)
    window.addEventListener('blur', onMouseUp)
    document.body.classList.add('is-resizing-sidebar')
    document.body.style.cursor = 'col-resize'
    document.body.style.userSelect = 'none'
    return () => {
      window.removeEventListener('mousemove', onMouseMove)
      window.removeEventListener('mouseup', onMouseUp)
      window.removeEventListener('blur', onMouseUp)
      document.body.classList.remove('is-resizing-sidebar')
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }
  }, [isHomeWorkspaceVisible, isResizingSidebar, isResizingHostRail, setActiveSidebarWidth])

  useEffect(() => {
    const updateViewportWidth = () => setViewportWidth(window.innerWidth)
    updateViewportWidth()
    window.addEventListener('resize', updateViewportWidth)
    return () => window.removeEventListener('resize', updateViewportWidth)
  }, [])

  const startAiCopilotResize = useCallback(() => {
    window.getSelection()?.removeAllRanges()
    document.body.classList.add('is-resizing-copilot')
    setIsResizingAiCopilot(true)
  }, [])

  useEffect(() => {
    if (!isResizingAiCopilot) {
      return
    }
    const onMouseMove = (event: globalThis.MouseEvent) => {
      const shell = document.querySelector<HTMLElement>('.fs-shell')
      const right = shell?.getBoundingClientRect().right ?? window.innerWidth
      const rawWidth = right - event.clientX
      const hostRailWidth = shell?.querySelector<HTMLElement>('.fs-host-rail')?.getBoundingClientRect().width ?? 0
      const systemSidebarWidth =
        shell?.querySelector<HTMLElement>(':scope > .fs-sidebar')?.getBoundingClientRect().width ?? 0
      const currentLeftWidth = hostRailWidth + systemSidebarWidth
      const available = shell?.getBoundingClientRect().width ?? window.innerWidth
      const maxAllowedWidth = Math.max(
        AI_COPILOT_MIN_WIDTH,
        Math.min(600, available - currentLeftWidth - WORKSPACE_MIN_WIDTH)
      )
      const nextWidth = Math.min(maxAllowedWidth, Math.max(AI_COPILOT_MIN_WIDTH, rawWidth))
      const defaultCopilotWidth = 368
      setAiCopilotWidth(Math.abs(nextWidth - defaultCopilotWidth) <= 12 ? defaultCopilotWidth : nextWidth)
    }
    const onMouseUp = () => {
      window.getSelection()?.removeAllRanges()
      setIsResizingAiCopilot(false)
    }
    window.addEventListener('mousemove', onMouseMove)
    window.addEventListener('mouseup', onMouseUp)
    window.addEventListener('blur', onMouseUp)
    document.body.classList.add('is-resizing-copilot')
    document.body.style.cursor = 'col-resize'
    document.body.style.userSelect = 'none'
    return () => {
      window.removeEventListener('mousemove', onMouseMove)
      window.removeEventListener('mouseup', onMouseUp)
      window.removeEventListener('blur', onMouseUp)
      document.body.classList.remove('is-resizing-copilot')
      document.body.style.cursor = ''
      document.body.style.userSelect = ''
    }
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
