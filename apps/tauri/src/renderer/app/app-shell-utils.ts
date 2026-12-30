export const STATUS_MESSAGE_TIMEOUT_MS = 15_000
export const REMOTE_METHOD_ERROR_PREFIX = /Error invoking remote method '[^']+':\s*/i
export const DEFAULT_SIDEBAR_WIDTH = 220
export const DEFAULT_COMMAND_LIST_WIDTH = 300
export const SIDEBAR_SNAP_THRESHOLD = 10
export const SIDEBAR_MIN_WIDTH = 190
export const SIDEBAR_MAX_WIDTH = 360
export const COLLAPSED_SIDEBAR_WIDTH = 44
export const WORKSPACE_MIN_WIDTH = 430
const WORKSPACE_COMPACT_MIN_WIDTH = 400
export const MONITOR_SIDEBAR_MIN_WIDTH = 220
export const FILE_LOCAL_MIN_WIDTH = 180
export const FILE_REMOTE_MIN_WIDTH = 230
export const FILE_LOCAL_COMPACT_MIN_WIDTH = 140
export const FILE_REMOTE_COMPACT_MIN_WIDTH = 174
export const FILE_SPLITTER_WIDTH = 6
export const FILE_VIEW_TRANSITION_LOADING_MS = 180
export const AI_COPILOT_MIN_WIDTH = 340
export const HOST_TOOLS_MIN_WIDTH = 320
const HOST_TOOLS_COMPACT_MIN_WIDTH = 280
export const WING_GAP = 8

interface WorkspacePaneWidthsInput {
  viewportWidth: number
  hostRailWidth: number
  systemSidebarWidth: number
  copilotWidth: number
  wingWidth: number
  workspaceWidthBeforeExpansion?: number | null
}

export function getWorkspacePaneWidths(input: WorkspacePaneWidthsInput) {
  const { viewportWidth, wingWidth, workspaceWidthBeforeExpansion } = input
  if (wingWidth > 0 && workspaceWidthBeforeExpansion != null) {
    const capacity = viewportWidth - workspaceWidthBeforeExpansion - WING_GAP
    const toolsWidth = Math.max(HOST_TOOLS_COMPACT_MIN_WIDTH, Math.min(wingWidth, capacity))
    const availableWorkspaceWidth = viewportWidth - toolsWidth - WING_GAP
    const workspace = fitWorkspacePanes({ ...input, viewportWidth: availableWorkspaceWidth, wingWidth: 0 })
    if (workspace.workspaceWidth <= availableWorkspaceWidth) {
      return {
        ...workspace,
        minimumWidth: workspace.minimumWidth + HOST_TOOLS_COMPACT_MIN_WIDTH + WING_GAP,
        toolsWidth
      }
    }
  }
  return fitWorkspacePanes(input)
}

function fitWorkspacePanes({
  viewportWidth,
  hostRailWidth,
  systemSidebarWidth,
  copilotWidth,
  wingWidth
}: WorkspacePaneWidthsInput) {
  const hostExpanded = hostRailWidth > COLLAPSED_SIDEBAR_WIDTH
  const monitorExpanded = systemSidebarWidth > COLLAPSED_SIDEBAR_WIDTH
  const aiOpen = copilotWidth > 0
  const toolsOpen = wingWidth > 0
  const wingGap = toolsOpen ? WING_GAP : 0
  const hostMinimum = hostExpanded ? SIDEBAR_MIN_WIDTH : hostRailWidth
  const systemMinimum = monitorExpanded ? MONITOR_SIDEBAR_MIN_WIDTH : systemSidebarWidth
  const aiMinimum = aiOpen ? AI_COPILOT_MIN_WIDTH : 0
  const compactWing = toolsOpen ? HOST_TOOLS_COMPACT_MIN_WIDTH : 0
  const comfortableWing = toolsOpen ? HOST_TOOLS_MIN_WIDTH : 0
  const sidebarMinimum = hostMinimum + systemMinimum + aiMinimum
  const minimumWidth = WORKSPACE_COMPACT_MIN_WIDTH + sidebarMinimum + compactWing + wingGap
  const comfortableWidth = WORKSPACE_MIN_WIDTH + sidebarMinimum + comfortableWing + wingGap

  // Only the terminal and wing have a compact layout below their normal floor.
  const progress = Math.max(0, Math.min(1, (viewportWidth - minimumWidth) / (comfortableWidth - minimumWidth)))
  const interpolate = (compact: number, comfortable: number) => compact + (comfortable - compact) * progress
  const wingMinimum = interpolate(compactWing, comfortableWing)
  const workspaceMinimum = interpolate(WORKSPACE_COMPACT_MIN_WIDTH, WORKSPACE_MIN_WIDTH) + sidebarMinimum
  const layoutWidth = Math.max(viewportWidth, minimumWidth)
  const toolsWidth = Math.min(Math.max(wingWidth, wingMinimum), layoutWidth - workspaceMinimum - wingGap)
  const workspaceWidth = layoutWidth - toolsWidth - wingGap

  // Keep the terminal at its floor as the visible sidebars give up their preferred widths.
  const hostExtra = Math.max(0, hostRailWidth - hostMinimum)
  const systemExtra = Math.max(0, systemSidebarWidth - systemMinimum)
  const aiExtra = Math.max(0, copilotWidth - aiMinimum)
  const sidebarsExtra = hostExtra + systemExtra + aiExtra
  const ratio = sidebarsExtra ? Math.min(1, (workspaceWidth - workspaceMinimum) / sidebarsExtra) : 0
  return {
    minimumWidth,
    workspaceWidth,
    toolsWidth,
    hostWidth: hostMinimum + hostExtra * ratio,
    systemWidth: systemMinimum + systemExtra * ratio,
    aiWidth: aiMinimum + aiExtra * ratio
  }
}
export const FILE_PANEL_PREFERENCES_KEY = 'ui.file-panel-preferences.v1'
export const DEFAULT_FILE_PANEL_RATIO = 30
export const MAX_FILE_PANEL_RATIO = 70

// Four overview cards need 4 * 200px. Include the home body/page padding and
// a small scrollbar allowance so the last card stays on the same row at the
// configured 1150px minimum window width.
const HOME_OVERVIEW_MIN_MAIN_WIDTH = 930

export function getSidebarMaxWidth(windowWidth: number, isHomeWorkspace: boolean) {
  if (!isHomeWorkspace) {
    return SIDEBAR_MAX_WIDTH
  }

  return Math.min(SIDEBAR_MAX_WIDTH, Math.max(SIDEBAR_MIN_WIDTH, windowWidth - HOME_OVERVIEW_MIN_MAIN_WIDTH))
}

export function retainOpenTabUiState<T>(state: Record<string, T>, openTabIds: Set<string>) {
  const entries = Object.entries(state)
  if (entries.every(([tabId]) => openTabIds.has(tabId))) {
    return state
  }

  return Object.fromEntries(entries.filter(([tabId]) => openTabIds.has(tabId)))
}
