import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import './tab-bar.css'
import { useRef, type MouseEvent, type ReactNode } from 'react'
import type { WorkspaceTab } from '@fileterm/core'
import type { LocalTab } from '../../hooks/workspace-tabs-types'
import { tabStatusClass } from '../../app/app-utils'
import { t } from '../../i18n'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { handleHorizontalWheelScroll } from '../common/horizontal-scroll'
import { CloseButton } from '../common/close-button'
import { AppIcon } from '../common/app-icon'
import { StatusIndicator } from '../common/status-indicator'
import { usePointerSortFallback } from '../../hooks/use-pointer-sort-fallback'

export type OrderedTabEntry =
  | {
      key: string
      kind: 'local'
      id: string
      title: string
      tabKind: LocalTab['kind']
      backgroundSessionsRequest?: number
      sessionTabId?: string
      initialTabId?: string
    }
  | { key: string; kind: 'session'; tab: WorkspaceTab }

export type TabContextTarget =
  | { kind: 'local'; id: string; title: string }
  | {
      kind: 'session'
      id: string
      title: string
      status: WorkspaceTab['status']
      sessionType: WorkspaceTab['sessionType']
    }

function getSessionTabTitle(tab: WorkspaceTab) {
  if (tab.sessionType === 'local' && (!tab.title || tab.title === 'Local Terminal')) {
    return t.localTerminal
  }
  return tab.title || t.untitledTab
}

const MIDDLE_MOUSE_BUTTON = 1

export interface TabBarProps {
  activeHomeTabId: string | null
  activeSessionTabId: string | null
  canLockNow?: boolean
  onLockNow?(): void
  homeBrandContent?: ReactNode
  isAiCopilotAvailable: boolean
  isAiCopilotOpen: boolean
  showAiCopilotToggle?: boolean
  systemSidebarToggle?: ReactNode
  hostTools?: { open: boolean; pending: boolean; toggle(): void }
  isWorkspaceFocusMode: boolean
  onAddTab(): void
  onActivateHome(id: string): void
  onActivateSession(id: string): void
  onCloseHomeTab(event: MouseEvent<HTMLElement>, id: string): void
  onCloseSessionTab(event: MouseEvent<HTMLElement>, id: string): void
  onDragEnd(): void
  onDragEnter(targetKey: string): void
  onDragStart(tabKey: string): void
  onOpenTabContext(event: MouseEvent<HTMLDivElement>, target: TabContextTarget): void
  onOpenSettings(): void
  onToggleAiCopilot(): void
  onToggleWindowMaximize(): void
  onToggleWorkspaceFocus(): void
  orderedTabs: OrderedTabEntry[]
  /** The management shell keeps the home workspace tab out of the tab bar. */
  sessionOnly?: boolean
}

export function getHomeBrandContent(appName?: string, appVersion?: string): ReactNode {
  return (
    <>
      <strong>{appName ?? 'FileTerm'}</strong>
      <span>v{appVersion ?? '0.0.0'}</span>
    </>
  )
}

// Middle-button presses would otherwise start WebKit's autoscroll or paste on Linux.
function preventMiddleClickAutoscroll(event: MouseEvent<HTMLElement>) {
  if (event.button === MIDDLE_MOUSE_BUTTON) event.preventDefault()
}

export function TabBar({
  activeHomeTabId,
  activeSessionTabId,
  homeBrandContent,
  canLockNow,
  onLockNow,
  isAiCopilotAvailable,
  isAiCopilotOpen,
  showAiCopilotToggle = true,
  systemSidebarToggle,
  hostTools,
  isWorkspaceFocusMode,
  onAddTab,
  onActivateHome,
  onActivateSession,
  onCloseHomeTab,
  onCloseSessionTab,
  onDragEnd,
  onDragEnter,
  onDragStart,
  onOpenTabContext,
  onOpenSettings,
  onToggleAiCopilot,
  onToggleWindowMaximize,
  onToggleWorkspaceFocus,
  orderedTabs,
  sessionOnly = false
}: TabBarProps) {
  // System and transfer pages belong to their server, so a grouped tab bar still
  // shows them next to that server's sessions and only drops the home tab.
  const visibleTabs = sessionOnly
    ? orderedTabs.filter((entry) => entry.kind === 'session' || entry.tabKind !== 'home')
    : orderedTabs
  const focusModeLabel = isWorkspaceFocusMode ? t.exitWorkspaceFocusMode : t.enterWorkspaceFocusMode
  const aiCopilotLabel = isAiCopilotOpen ? t.closeAiCopilot : t.openAiCopilot
  const suppressTabClickRef = useRef(false)
  const releaseSuppressedClick = () => {
    window.setTimeout(() => {
      suppressTabClickRef.current = false
    }, 0)
  }
  const hoverTargetRef = useRef<string | null>(null)

  const startPointerSort = usePointerSortFallback<string>({
    onStart: (tabKey) => {
      suppressTabClickRef.current = true
      hoverTargetRef.current = null
      onDragStart(tabKey)
    },
    onTarget: (_source, target) => {
      hoverTargetRef.current = target.id
    },
    onDrop: (_source, _target) => {
      const finalTarget = hoverTargetRef.current
      if (finalTarget) {
        onDragEnter(finalTarget)
      }
      onDragEnd()
      releaseSuppressedClick()
    },
    onCancel: () => {
      onDragEnd()
      releaseSuppressedClick()
    }
  })

  return (
    <header
      className="fs-tabbar"
      data-tauri-drag-region="deep"
      onDoubleClick={(event) => {
        const target = event.target instanceof Element ? event.target : null
        if (target?.closest('.fs-tab, .add-tab, .window-tools, .window-controls-decorator')) {
          return
        }
        onToggleWindowMaximize()
      }}
    >
      <div
        className={`titlebar-brand ${homeBrandContent ? 'has-home-brand-content' : ''}`}
        data-tauri-drag-region="deep"
      >
        <div className="window-controls-decorator" aria-hidden="true" data-tauri-drag-region="false">
          <span className="dot dot-close" />
          <span className="dot dot-minimize" />
          <span className="dot dot-maximize" />
        </div>
        {homeBrandContent ? (
          <div className="titlebar-home-brand" aria-hidden="true">
            {homeBrandContent}
          </div>
        ) : (
          <strong>{t.appTitle}</strong>
        )}
      </div>
      <div className="titlebar-tabarea">
        <div className="fs-tabs" onWheel={handleHorizontalWheelScroll}>
          {visibleTabs.map((entry, index) =>
            entry.kind === 'local' ? (
              <div
                key={entry.key}
                className={`fs-tab ${entry.tabKind === 'home' ? 'home-tab' : 'system-tab'} ${activeHomeTabId === entry.id ? 'active' : ''}`}
                data-tauri-drag-region="false"
                data-fileterm-sort-id={entry.key}
                data-fileterm-sort-kind="tab"
                onClick={() => {
                  if (!suppressTabClickRef.current) onActivateHome(entry.id)
                }}
                onContextMenu={(event) => {
                  event.preventDefault()
                  event.stopPropagation()
                  onActivateHome(entry.id)
                  onOpenTabContext(event, {
                    kind: 'local',
                    id: entry.id,
                    title: entry.title
                  })
                }}
                onPointerDown={(event) => startPointerSort(event, entry.key)}
                onMouseDown={preventMiddleClickAutoscroll}
                onKeyDown={(event) => {
                  if (event.target === event.currentTarget && (event.key === 'Enter' || event.key === ' ')) {
                    event.preventDefault()
                    onActivateHome(entry.id)
                  }
                }}
                onAuxClick={(event) => {
                  if (event.button === MIDDLE_MOUSE_BUTTON) onCloseHomeTab(event, entry.id)
                }}
                role="button"
                tabIndex={0}
              >
                <AlignedLabel>{String(index + 1)}</AlignedLabel>
                {entry.tabKind === 'version-control' && <AppIcon name="svn" size={14} />}
                <AlignedLabel as="strong">{entry.title}</AlignedLabel>
                <CloseButton
                  aria-label={`${t.closeTab} ${entry.title}`}
                  onClick={(event) => onCloseHomeTab(event, entry.id)}
                  size="tab"
                />
              </div>
            ) : (
              <div
                key={entry.key}
                className={`fs-tab session-tab ${entry.tab.id === activeSessionTabId && !activeHomeTabId ? 'active' : ''}`}
                data-tauri-drag-region="false"
                data-fileterm-sort-id={entry.key}
                data-fileterm-sort-kind="tab"
                onClick={() => {
                  if (!suppressTabClickRef.current) onActivateSession(entry.tab.id)
                }}
                onContextMenu={(event) => {
                  event.preventDefault()
                  event.stopPropagation()
                  onActivateSession(entry.tab.id)
                  onOpenTabContext(event, {
                    kind: 'session',
                    id: entry.tab.id,
                    title: getSessionTabTitle(entry.tab),
                    status: entry.tab.status,
                    sessionType: entry.tab.sessionType
                  })
                }}
                onPointerDown={(event) => startPointerSort(event, entry.key)}
                onMouseDown={preventMiddleClickAutoscroll}
                onKeyDown={(event) => {
                  if (event.target === event.currentTarget && (event.key === 'Enter' || event.key === ' ')) {
                    event.preventDefault()
                    onActivateSession(entry.tab.id)
                  }
                }}
                onAuxClick={(event) => {
                  if (event.button === MIDDLE_MOUSE_BUTTON) onCloseSessionTab(event, entry.tab.id)
                }}
                role="button"
                tabIndex={0}
              >
                <AlignedLabel>{String(index + 1)}</AlignedLabel>
                {entry.tab.sessionType === 'svn' && <AppIcon name="svn" size={14} />}
                <AlignedLabel as="strong">{getSessionTabTitle(entry.tab)}</AlignedLabel>
                <StatusIndicator aria-hidden="true" status={tabStatusClass(entry.tab.status)} />
                <CloseButton
                  aria-label={`${t.closeTab} ${getSessionTabTitle(entry.tab)}`}
                  onClick={(event) => onCloseSessionTab(event, entry.tab.id)}
                  size="tab"
                />
              </div>
            )
          )}
          {(!sessionOnly || activeSessionTabId) && (
            <button aria-label={t.newTab} className="add-tab" title={t.newTab} type="button" onClick={onAddTab}>
              <AppIcon name="plus" size={16} />
            </button>
          )}
        </div>
        <div className="window-tools" data-tauri-drag-region="false">
          {systemSidebarToggle}
          {hostTools && (
            <button
              type="button"
              data-host-tools-toggle
              aria-label={t.hostToolsTitle}
              aria-expanded={hostTools.open}
              title={t.hostToolsTitle}
              disabled={hostTools.pending}
              onClick={hostTools.toggle}
            >
              <AppIcon name="server" size={16} />
            </button>
          )}
          <button
            aria-label={focusModeLabel}
            aria-pressed={isWorkspaceFocusMode}
            className={`workspace-focus-toggle ${isWorkspaceFocusMode ? 'is-active' : ''}`}
            title={focusModeLabel}
            type="button"
            onClick={onToggleWorkspaceFocus}
          >
            <span
              aria-hidden="true"
              className={`window-tool-icon window-tool-icon--${isWorkspaceFocusMode ? 'close-fullscreen' : 'open-in-full'}`}
            />
          </button>
          {showAiCopilotToggle ? (
            <button
              aria-label={isAiCopilotAvailable ? aiCopilotLabel : t.aiCopilotUnavailable}
              aria-pressed={isAiCopilotOpen}
              className={`ai-copilot-toggle ${isAiCopilotOpen ? 'is-active' : ''}`}
              disabled={!isAiCopilotAvailable}
              title={isAiCopilotAvailable ? aiCopilotLabel : t.aiCopilotUnavailable}
              type="button"
              onClick={onToggleAiCopilot}
            >
              <MaterialIcon name="auto_awesome" />
            </button>
          ) : null}
          {canLockNow && onLockNow ? (
            <button aria-label={t.securityLockNow} title={t.securityLockNow} type="button" onClick={onLockNow}>
              <MaterialIcon name="lock" />
            </button>
          ) : null}
          <button aria-label={t.settings} title={t.settings} type="button" onClick={onOpenSettings}>
            <span aria-hidden="true" className="window-tool-icon window-tool-icon--settings" />
          </button>
        </div>
      </div>
    </header>
  )
}
