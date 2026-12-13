import { useId, useEffect, useMemo, useRef, useState, type KeyboardEvent as ReactKeyboardEvent } from 'react'
import { CONNECTION_DEVICE_ROLES, DEFAULT_TOPOLOGY_SERVICE_PROBE_INTERVAL_SECONDS } from '@fileterm/core'
import type {
  ConnectionDeviceRole,
  ConnectionProfile,
  SessionSnapshot,
  SystemMetrics,
  TopologyServiceProbeIntervalSeconds,
  TopologyTcpProbeTarget,
  TopologyTcpProbeResult,
  WorkspaceTab
} from '@fileterm/core'
import { getConnectionCapabilities } from '@fileterm/core'
import { getUiFontScaleRatio } from '../../app/ui-font-scale'
import { profileToForm } from '../../app/app-data'
import { connectionProfileSummary } from '../../app/connection-profile-summary'
import { Button } from '../../components/common/button/button'
import { PanelActionButton } from '../../components/common/panel-action-button/panel-action-button'
import { ConfirmActionDialog } from '../../components/common/confirm-action-dialog/confirm-action-dialog'
import { DropdownSelect } from '../../components/common/dropdown-select/dropdown-select'
import { Input } from '../../components/common/input/input'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { t } from '../../i18n'
import { useProxyLibrary } from '../../hooks/use-proxy-library'
import { resolveMonitoringSource } from '../system/shared-monitoring'
import { MaskedAddressText } from '../system/system-resource-meters'
import { ContextMenu, type ContextMenuEntry } from '../common/context-menu'
import { StatusIndicator } from '../common/status-indicator'
import { VerticalScrollbar } from '../common/vertical-scrollbar'
import { NodeDisplaySettings } from './server-topology/node-display-settings'
import { NodeIdentitySettings } from './server-topology/node-identity-settings'
import { ServiceStatusSettings } from './server-topology/service-status-settings'
import { TopologyCanvasViewport } from './server-topology/topology-canvas-viewport'
import { useNodeDrag } from './server-topology/use-node-drag'
import { useTopologyDetailsResize } from './server-topology/use-topology-details-resize'
import { ServerProfileActions } from './server-profile-actions'
import { TopologyNodeCard } from './server-topology/node-card'
import { NodeMemo } from './server-topology/node-memo'
import {
  addTopologyNode,
  addTopologyNodes,
  decodeTopologyBoard,
  LEGACY_TOPOLOGY_STORAGE_KEY,
  moveTopologyNode,
  removeTopologyNode,
  TOPOLOGY_LINK_NAME_LIMIT,
  TOPOLOGY_SERVICE_BOARD_LIMIT,
  TOPOLOGY_SERVICE_RESULT_MAX_AGE_MS,
  TOPOLOGY_STORAGE_KEY,
  topologyLinkEndpoints,
  topologyLinkMatches,
  topologyNodeDimensions,
  topologyServiceProbeId,
  updateTopologyLink,
  updateTopologyNodeIdentity,
  updateTopologyNodeMemo,
  updateTopologyNodeMetricOrder,
  updateTopologyNodeMetrics,
  updateTopologyNodeServices,
  updateTopologyNodeSize,
  type TopologyBoard,
  type TopologyLinkDirection,
  type TopologyLinkKind,
  type TopologyLink,
  type TopologyNode,
  type TopologyNodeMetric,
  type TopologyNodeRole,
  type TopologyNodeSize
} from './server-topology-model'
import { configuredTopologyRoutes, isTopologyProxyNode, topologyProxyAddress } from './server-topology-routes'
import { statusForProfile, statusLabel } from './server-profile-status'
import './server-management-page-header.css'
import './server-topology-page.css'

const KEYBOARD_STEP = 12
const MAX_METRIC_AGE_MS = 120_000

const linkKey = ({ from, to }: TopologyLink) => JSON.stringify([from, to])

function loadBoard(fontScale: number) {
  try {
    const stored = localStorage.getItem(TOPOLOGY_STORAGE_KEY) ?? localStorage.getItem(LEGACY_TOPOLOGY_STORAGE_KEY)
    return decodeTopologyBoard(stored, fontScale)
  } catch {
    return null
  }
}

function liveMetrics(
  profileId: string,
  tabs: WorkspaceTab[],
  sessions: Record<string, SessionSnapshot>
): SystemMetrics | null {
  const tab = tabs.find((candidate) => candidate.profileId === profileId && sessions[candidate.id]?.connected)
  if (!tab) return null
  const source = resolveMonitoringSource(tab.id, sessions).session
  const metrics = source?.systemMetrics
  const sampledAt = source?.monitoring?.lastSampleAt
  if (
    !source?.connected ||
    !metrics ||
    !sampledAt ||
    !['healthy', 'shared'].includes(source.monitoring?.phase ?? '') ||
    Date.now() - sampledAt > MAX_METRIC_AGE_MS
  ) {
    return null
  }
  return metrics
}

export function ServerTopologyPage({
  profiles,
  sessions,
  workspaceTabs,
  focusedSessionTabId,
  onConnectProfile,
  onDisconnectSession,
  onActivateSession,
  onEditConnection,
  maskConnectionAddresses,
  topologyServiceProbeIntervalSeconds = DEFAULT_TOPOLOGY_SERVICE_PROBE_INTERVAL_SECONDS
}: {
  profiles: ConnectionProfile[]
  sessions: Record<string, SessionSnapshot>
  workspaceTabs: WorkspaceTab[]
  focusedSessionTabId?: string | null
  onConnectProfile(profileId: string): void
  onDisconnectSession(tabId: string): void | Promise<void>
  onActivateSession(tabId: string): void
  onEditConnection(profile: ConnectionProfile): void
  maskConnectionAddresses: boolean
  topologyServiceProbeIntervalSeconds?: TopologyServiceProbeIntervalSeconds
}) {
  const [board, setBoard] = useState(() => loadBoard(getUiFontScaleRatio()))
  const [fontScale, setFontScale] = useState(getUiFontScaleRatio)
  const [saveFailed, setSaveFailed] = useState(false)
  const [selectedId, setSelectedId] = useState('')
  const [nodeCandidateId, setNodeCandidateId] = useState('')
  const [selectedLinkKey, setSelectedLinkKey] = useState('')
  const [linkName, setLinkName] = useState('')
  const [linkKind, setLinkKind] = useState<TopologyLinkKind>('relation')
  const [linkDirection, setLinkDirection] = useState<TopologyLinkDirection>('none')
  const [linkTo, setLinkTo] = useState('')
  const [serviceProbeResults, setServiceProbeResults] = useState<Record<string, TopologyTcpProbeResult>>({})
  const [showRoutes, setShowRoutes] = useState(true)
  const [pendingRemoval, setPendingRemoval] = useState<'node' | 'link' | null>(null)
  const [contextMenu, setContextMenu] = useState<{ nodeId: string; position: { x: number; y: number } } | null>(null)
  const scrollRef = useRef<HTMLDivElement>(null)
  const detailsScrollRef = useRef<HTMLDivElement>(null)
  const detailsResize = useTopologyDetailsResize()
  const serviceProbeRef = useRef<() => void>(() => {})
  const {
    preview: dragPreview,
    startDrag,
    updateDrag,
    endDrag
  } = useNodeDrag(() => ({
    left: scrollRef.current?.scrollLeft ?? 0,
    top: scrollRef.current?.scrollTop ?? 0
  }))
  const arrowId = useId()
  useEffect(() => {
    const root = document.documentElement
    const observer = new MutationObserver(() => setFontScale(getUiFontScaleRatio()))
    observer.observe(root, { attributes: true, attributeFilter: ['style'] })
    return () => observer.disconnect()
  }, [])
  const { proxies, error: proxyError } = useProxyLibrary()
  const configured = useMemo(() => configuredTopologyRoutes(profiles, proxies), [profiles, proxies])
  const routeLinks = showRoutes ? configured.links : []
  const serviceProbeProfileIds = useMemo(
    () => new Set(profiles.filter((profile) => profile.type !== 'serial').map((profile) => profile.id)),
    [profiles]
  )
  const routeNodeIds = new Set(routeLinks.flatMap(({ from, to }) => [from, to]))
  const canvas = useMemo(() => {
    if (!board) return null
    const links = showRoutes ? configured.links : []
    const ids = new Set(links.flatMap(({ from, to }) => [from, to]))
    return addTopologyNodes(
      {
        nodes: board.nodes.filter(({ id, routeOnly }) => ids.has(id) || (!routeOnly && !isTopologyProxyNode(id))),
        links: board.links
      },
      ids,
      fontScale
    )
  }, [board, configured, fontScale, showRoutes])
  const serviceProbeTargetsKey = JSON.stringify(
    board?.nodes
      .flatMap((node) =>
        serviceProbeProfileIds.has(node.id)
          ? node.services.map((service) => ({
              id: topologyServiceProbeId(node.id, service.id),
              host: service.host,
              port: service.port
            }))
          : []
      )
      .slice(0, TOPOLOGY_SERVICE_BOARD_LIMIT) ?? []
  )

  useEffect(() => {
    const serviceProbeTargets = JSON.parse(serviceProbeTargetsKey) as TopologyTcpProbeTarget[]
    if (!serviceProbeTargets.length) {
      setServiceProbeResults({})
      serviceProbeRef.current = () => {}
      return
    }

    let active = true
    let inFlight = false
    setServiceProbeResults((current) =>
      Object.fromEntries(
        serviceProbeTargets.map((target) => [
          target.id,
          current[target.id] ?? { id: target.id, status: 'unknown' as const, latencyMs: null, checkedAt: 0 }
        ])
      )
    )
    const probe = async () => {
      const desktopApi = window.fileterm
      if (!desktopApi || inFlight) return
      inFlight = true
      try {
        const results = await desktopApi.probeTopologyServices(serviceProbeTargets)
        if (active) setServiceProbeResults(Object.fromEntries(results.map((result) => [result.id, result])))
      } catch {
        // Keep the last good sample until it ages out; a transient bridge error is not a service failure.
        if (active) {
          setServiceProbeResults((current) => {
            const updated = { ...current }
            let changed = false
            for (const target of serviceProbeTargets) {
              const previous = current[target.id]
              if (
                previous &&
                previous.status !== 'unknown' &&
                Date.now() - previous.checkedAt > TOPOLOGY_SERVICE_RESULT_MAX_AGE_MS
              ) {
                updated[target.id] = { ...previous, status: 'unknown', latencyMs: null }
                changed = true
              }
            }
            return changed ? updated : current
          })
        }
      } finally {
        inFlight = false
      }
    }

    serviceProbeRef.current = () => void probe()
    void probe()
    return () => {
      active = false
      serviceProbeRef.current = () => {}
    }
  }, [serviceProbeTargetsKey])

  useEffect(() => {
    const interval = window.setInterval(() => serviceProbeRef.current(), topologyServiceProbeIntervalSeconds * 1000)
    return () => window.clearInterval(interval)
  }, [topologyServiceProbeIntervalSeconds])

  const save = (next: TopologyBoard) => {
    try {
      localStorage.setItem(TOPOLOGY_STORAGE_KEY, JSON.stringify(next))
      setBoard(next)
      setSaveFailed(false)
      return true
    } catch {
      setSaveFailed(true)
      return false
    }
  }

  if (!board || !canvas) {
    return (
      <section className="server-topology">
        <h1>{t.serverTopology}</h1>
        <p role="alert">{t.serverTopologyLoadError}</p>
      </section>
    )
  }

  const profilesById = new Map(profiles.map((profile) => [profile.id, profile]))
  const nodesById = new Map(canvas.nodes.map((node) => [node.id, node]))
  const withDragPreview = (node: TopologyNode) =>
    dragPreview?.nodeId === node.id ? { ...node, x: node.x + dragPreview.dx, y: node.y + dragPreview.dy } : node
  const visibleRouteLinks = routeLinks.filter(({ from, to }) => nodesById.has(from) && nodesById.has(to))
  const manualLinks = board.links.filter(({ from, to }) => nodesById.has(from) && nodesById.has(to))
  const available = profiles.filter((profile) => !nodesById.has(profile.id))
  const nodeCandidate = available.find((profile) => profile.id === nodeCandidateId)
  const selected = nodesById.get(selectedId)
  const selectedProfile = profilesById.get(selectedId)
  const selectedSupportsMetrics = selectedProfile
    ? getConnectionCapabilities(selectedProfile).resourceMonitoring
    : false
  const totalServiceChecks = board.nodes.reduce((total, node) => total + node.services.length, 0)
  const selectedProxy = configured.proxyNodes.get(selectedId)
  const statuses = new Map(canvas.nodes.map(({ id }) => [id, statusForProfile(id, workspaceTabs, sessions)]))
  const selectedConnection = statuses.get(selectedId)
  const selectedSystem = selectedConnection && sessions[selectedConnection.tab.id]?.systemMetrics?.identity.osName
  const relatedIds = (id: string) => {
    const manual = manualLinks
      .filter(({ from, to }) => from === id || to === id)
      .map(({ from, to }) => (from === id ? to : from))
    const routes = visibleRouteLinks
      .filter(({ from, to }) => from === id || to === id)
      .map(({ from, to }) => (from === id ? to : from))
    return [...new Set([...manual, ...routes])]
  }
  const selectedRelations = relatedIds(selectedId)
  const protocol = (profile: ConnectionProfile) =>
    profile.type === 'ftp' && profile.secure ? 'FTPS' : profile.type.toUpperCase()
  const selectedTarget = nodesById.has(linkTo) && linkTo !== selectedId ? linkTo : ''
  const linked = board.links.find((link) => topologyLinkMatches(link, selectedId, selectedTarget))
  const selectedLink = board.links.find((link) => linkKey(link) === selectedLinkKey)
  const detailsKey = selectedLink ? `link:${linkKey(selectedLink)}` : selected ? `node:${selected.id}` : 'empty'
  const linkToRemove = selectedLink ?? linked
  const nodeName = (id: string) =>
    nodesById.get(id)?.label?.trim() ||
    profilesById.get(id)?.name ||
    configured.proxyNodes.get(id)?.name ||
    t.serverTopologyMissingProfile
  const linkEndpoints = (link: TopologyLink) =>
    `${nodeName(link.from)} ${
      link.direction === 'forward' ? '→' : link.direction === 'reverse' ? '←' : link.direction === 'both' ? '↔' : '—'
    } ${nodeName(link.to)}`
  const minWidth = Math.max(
    320,
    ...canvas.nodes.map((node) => withDragPreview(node).x + topologyNodeDimensions(node, fontScale).width + 40)
  )
  const minHeight = Math.max(
    200,
    ...canvas.nodes.map((node) => withDragPreview(node).y + topologyNodeDimensions(node, fontScale).height + 40)
  )

  const selectNode = (id: string) => {
    if (id !== selectedId || selectedLinkKey) {
      setSelectedId(id)
      setSelectedLinkKey('')
      setLinkTo('')
      if (detailsScrollRef.current) detailsScrollRef.current.scrollTop = 0
    }
  }

  const selectLink = (link: TopologyLink) => {
    const key = linkKey(link)
    if (key === selectedLinkKey) return
    selectNode('')
    setSelectedLinkKey(key)
    setLinkName(link.name ?? '')
    setLinkKind(link.kind)
    setLinkDirection(link.direction)
    if (detailsScrollRef.current) detailsScrollRef.current.scrollTop = 0
  }

  const saveLinkDetails = () => {
    if (!selectedLink) return
    const name = linkName.trim()
    const replacement: TopologyLink = {
      ...selectedLink,
      kind: linkKind,
      direction: linkDirection,
      name: name || undefined
    }
    if (save(updateTopologyLink(board, selectedLink, replacement))) setLinkName(name)
  }

  const focusRelatedNode = (id: string) => {
    selectNode(id)
    const target = Array.from(scrollRef.current?.querySelectorAll<HTMLButtonElement>('[data-node-id]') ?? []).find(
      (button) => button.dataset.nodeId === id
    )
    target?.focus()
  }

  const storeLayout = () => {
    const storedIds = new Set(board.nodes.map(({ id }) => id))
    const added = canvas.nodes.filter(({ id }) => !storedIds.has(id))
    return added.length
      ? { ...board, nodes: [...board.nodes, ...added.map((node) => ({ ...node, routeOnly: true as const }))] }
      : board
  }

  const pinNodes = (stored: TopologyBoard, ids: string[]) => ({
    ...stored,
    nodes: stored.nodes.map((node) => (ids.includes(node.id) ? { ...node, routeOnly: undefined } : node))
  })

  const addNode = () => {
    if (!nodeCandidate) return
    const profileId = nodeCandidate.id
    const stored = storeLayout()
    const next = stored.nodes.some(({ id }) => id === profileId)
      ? pinNodes(stored, [profileId])
      : addTopologyNode(stored, profileId, fontScale)
    if (next !== stored && save(next)) {
      setNodeCandidateId('')
      selectNode(profileId)
    }
  }

  const moveNode = (node: TopologyNode, x: number, y: number) => {
    const stored = storeLayout()
    const next = moveTopologyNode(stored, node.id, Math.max(0, x), Math.max(0, y))
    if (next !== stored) save(next)
  }

  const finishNodeDrag: typeof endDrag = (event, node, commit) =>
    endDrag(event, node, commit, (draggedNode, x, y) => {
      selectNode(draggedNode.id)
      moveNode(draggedNode, x, y)
    })

  const handleNodeKeys = (event: ReactKeyboardEvent<HTMLButtonElement>, node: TopologyNode) => {
    if (event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return
    const offset = {
      ArrowLeft: [-KEYBOARD_STEP, 0],
      ArrowRight: [KEYBOARD_STEP, 0],
      ArrowUp: [0, -KEYBOARD_STEP],
      ArrowDown: [0, KEYBOARD_STEP]
    }[event.key]
    if (!offset) return
    event.preventDefault()
    selectNode(node.id)
    moveNode(node, node.x + offset[0], node.y + offset[1])
  }

  const confirmRemoval = () => {
    const removingNode = pendingRemoval === 'node'
    const next = removingNode
      ? removeTopologyNode(board, selectedId)
      : { ...board, links: board.links.filter((link) => link !== linkToRemove) }
    if (save(next)) {
      if (removingNode || selectedLink) selectNode('')
      setPendingRemoval(null)
    }
  }

  const contextMenuNode = contextMenu ? nodesById.get(contextMenu.nodeId) : undefined
  const contextMenuItems: ContextMenuEntry[] = (() => {
    if (!contextMenuNode) return []
    const profile = profilesById.get(contextMenuNode.id)
    const proxy = configured.proxyNodes.get(contextMenuNode.id)
    const status = profile ? statuses.get(profile.id) : undefined
    const sessionTab = status?.tab ?? null
    const sessionConnected = Boolean(sessionTab && sessions[sessionTab.id]?.connected)
    const desktopProtocol = profile && (profile.type === 'rdp' || profile.type === 'vnc') ? profile.type : null
    const copyValue = profile ? connectionProfileSummary(profile) : proxy ? topologyProxyAddress(proxy) : ''
    const items: ContextMenuEntry[] = []

    if (profile) {
      if (sessionConnected && sessionTab) {
        items.push({
          label: t.disconnect,
          action: () => void onDisconnectSession(sessionTab.id)
        })
      } else if (!desktopProtocol) {
        items.push({
          label: status?.status === 'connecting' ? t.serverDashboardConnecting : t.connect,
          disabled: status?.status === 'connecting',
          action: () => onConnectProfile(profile.id)
        })
      }

      items.push({
        label: desktopProtocol ? t.serverInspectorDesktop : t.serverInspectorTerminal,
        disabled: !desktopProtocol && (!sessionConnected || !sessionTab),
        action: () => {
          if (sessionTab && (sessionConnected || (desktopProtocol && status?.status === 'connecting'))) {
            onActivateSession(sessionTab.id)
          } else if (desktopProtocol) {
            onConnectProfile(profile.id)
          }
        }
      })

      items.push({
        label: t.edit,
        action: () => onEditConnection(profile)
      })
    }

    if (copyValue) {
      if (items.length) items.push({ separator: true })
      items.push({
        label: t.serverTopologyCopyAddress,
        action: () => void navigator.clipboard?.writeText(copyValue)
      })
    }

    if (!routeNodeIds.has(contextMenuNode.id)) {
      if (items.length) items.push({ separator: true })
      items.push({
        label: t.serverTopologyRemoveNode,
        danger: true,
        action: () => {
          selectNode(contextMenuNode.id)
          setPendingRemoval('node')
        }
      })
    }

    return items
  })()

  return (
    <section
      className="server-topology"
      onKeyDown={(event) => {
        if (event.defaultPrevented) return
        if (event.key !== 'Escape' || (!selected && !selectedLink) || pendingRemoval) return
        if (!(event.target instanceof Node) || !event.currentTarget.contains(event.target)) return
        event.preventDefault()
        selectNode('')
      }}
    >
      <header className="server-management-page-header">
        <h1>
          <MaterialIcon name="edit_note" />
          <span>{t.serverTopology}</span>
        </h1>
        <div className="server-topology__actions">
          <Button
            aria-pressed={showRoutes}
            onClick={() => {
              selectNode('')
              setShowRoutes(!showRoutes)
            }}
            size="panel"
            title={t.serverTopologyConfiguredRoutesHint}
          >
            {t.serverTopologyConfiguredRoutes}
          </Button>
          <div className="server-topology__add-node">
            <DropdownSelect
              ariaLabel={t.serverTopologySelectConnection}
              className="server-topology__select"
              disabled={!available.length}
              menuClassName="server-topology__add-node-menu"
              onChange={setNodeCandidateId}
              options={[
                { value: '', label: t.serverTopologySelectConnection, disabled: true },
                ...available.map((profile) => ({ value: profile.id, label: profile.name }))
              ]}
              value={nodeCandidate?.id ?? ''}
            />
            <Button
              aria-label={t.serverTopologyAddNode}
              disabled={!nodeCandidate}
              icon={<MaterialIcon name="add" />}
              onClick={addNode}
              size="panel"
              title={t.serverTopologyAddNode}
            />
          </div>
        </div>
      </header>
      <div
        className={`server-topology__body${detailsResize.isResizing ? ' is-resizing-details' : ''}`}
        ref={detailsResize.bodyRef}
        style={detailsResize.style}
      >
        <TopologyCanvasViewport ariaLabel={t.serverTopology} height={minHeight} scrollRef={scrollRef} width={minWidth}>
          {(zoom) => (
            <div
              className="server-topology__canvas"
              style={{ width: minWidth, height: minHeight, transform: `scale(${zoom})` }}
              onClick={(event) => {
                if (event.target === event.currentTarget) selectNode('')
              }}
            >
              <svg className="server-topology__links">
                <defs>
                  <marker
                    id={arrowId}
                    markerHeight="8"
                    markerWidth="8"
                    markerUnits="userSpaceOnUse"
                    orient="auto-start-reverse"
                    refX="8"
                    refY="4"
                  >
                    <path className="server-topology__route-arrow" d="M0 0 L8 4 L0 8 Z" />
                  </marker>
                </defs>
                {visibleRouteLinks.map(({ from, to, kind }) => {
                  const routeStatus = statuses.get(to)?.status ?? 'idle'
                  const routeName = kind === 'jump' ? t.serverTopologyRouteJump : t.serverTopologyRouteProxy
                  const label = `${routeName}: ${nodeName(from)} → ${nodeName(to)} · ${statusLabel(routeStatus)}`
                  return (
                    <g
                      aria-label={label}
                      className="server-topology__route"
                      data-configured={kind}
                      data-directed="true"
                      data-first={from}
                      data-second={to}
                      data-status={routeStatus}
                      key={JSON.stringify([from, to, kind])}
                      role="img"
                    >
                      <title>{label}</title>
                      <line
                        className="server-topology__route-line"
                        markerEnd={`url(#${arrowId})`}
                        {...topologyLinkEndpoints(
                          withDragPreview(nodesById.get(from)!),
                          withDragPreview(nodesById.get(to)!),
                          true,
                          fontScale
                        )}
                      />
                    </g>
                  )
                })}
                {manualLinks.map((link) => {
                  const a = withDragPreview(nodesById.get(link.from)!)
                  const b = withDragPreview(nodesById.get(link.to)!)
                  const key = linkKey(link)
                  const isSelected = selectedLinkKey === key
                  const endpoints = topologyLinkEndpoints(a, b, link.direction !== 'none', fontScale)
                  const markerStart = link.direction === 'reverse' || link.direction === 'both'
                  const markerEnd = link.direction === 'forward' || link.direction === 'both'
                  return (
                    <g
                      aria-label={link.name ? `${link.name} · ${linkEndpoints(link)}` : linkEndpoints(link)}
                      aria-pressed={isSelected}
                      className={
                        isSelected || link.from === selectedId || link.to === selectedId ? 'is-selected' : undefined
                      }
                      data-directed={link.direction !== 'none'}
                      data-first={link.from}
                      data-kind={link.kind}
                      data-second={link.to}
                      key={key}
                      onClick={() => selectLink(link)}
                      onKeyDown={(event) => {
                        if (event.key !== 'Enter' && event.key !== ' ') return
                        event.preventDefault()
                        selectLink(link)
                      }}
                      role="button"
                      tabIndex={0}
                    >
                      <line aria-hidden="true" className="server-topology__link-hit" {...endpoints} />
                      <line
                        aria-hidden="true"
                        className="server-topology__link-line"
                        markerEnd={markerEnd ? `url(#${arrowId})` : undefined}
                        markerStart={markerStart ? `url(#${arrowId})` : undefined}
                        {...endpoints}
                      />
                      {link.name ? (
                        <text
                          aria-hidden="true"
                          dominantBaseline="central"
                          textAnchor="middle"
                          x={(endpoints.x1 + endpoints.x2) / 2}
                          y={(endpoints.y1 + endpoints.y2) / 2}
                        >
                          {link.name}
                        </text>
                      ) : null}
                    </g>
                  )
                })}
              </svg>
              {canvas.nodes.map((node) => {
                const profile = profilesById.get(node.id)
                const proxy = configured.proxyNodes.get(node.id)
                const details = profile
                  ? connectionProfileSummary(profile)
                  : proxy
                    ? topologyProxyAddress(proxy)
                    : t.serverTopologyMissingProfile
                const related = relatedIds(node.id).map(nodeName)
                const status = statuses.get(node.id)?.status ?? 'idle'
                return (
                  <TopologyNodeCard
                    key={node.id}
                    node={node}
                    fontScale={fontScale}
                    name={nodeName(node.id)}
                    role={proxy ? 'proxy' : (profile?.deviceRole ?? node.role)}
                    protocol={
                      profile ? protocol(profile) : (proxy?.type.toUpperCase() ?? t.serverTopologyMissingProfile)
                    }
                    details={profile || proxy ? details : null}
                    status={profile ? status : null}
                    statusLabel={statusLabel(status)}
                    metrics={profile ? liveMetrics(profile.id, workspaceTabs, sessions) : null}
                    serviceProbeResults={serviceProbeResults}
                    visibleMetrics={
                      profile && getConnectionCapabilities(profile).resourceMonitoring ? node.metrics : []
                    }
                    maskDetails={maskConnectionAddresses && (profile ? profile.type !== 'serial' : Boolean(proxy))}
                    maskConnectionAddresses={maskConnectionAddresses}
                    relatedDescription={
                      related.length ? t.serverTopologyLinkedTo.replace('{nodes}', related.join(', ')) : undefined
                    }
                    selected={node.id === selectedId}
                    positionOffset={
                      dragPreview?.nodeId === node.id ? { x: dragPreview.dx, y: dragPreview.dy } : undefined
                    }
                    onClick={() => selectNode(node.id)}
                    onContextMenu={(event) => {
                      event.preventDefault()
                      event.stopPropagation()
                      selectNode(node.id)
                      setContextMenu({ nodeId: node.id, position: { x: event.clientX, y: event.clientY } })
                    }}
                    onKeyDown={(event) => handleNodeKeys(event, node)}
                    onPointerDown={(event) => startDrag(event, node, zoom)}
                    onPointerMove={(event) => updateDrag(event, node)}
                    onPointerUp={(event) => finishNodeDrag(event, node, true)}
                    onPointerCancel={(event) => finishNodeDrag(event, node, false)}
                    onLostPointerCapture={(event) => finishNodeDrag(event, node, false)}
                  />
                )
              })}
            </div>
          )}
        </TopologyCanvasViewport>
        <div
          aria-label={t.resizeSidebar}
          aria-orientation="vertical"
          aria-valuemax={detailsResize.valueMax}
          aria-valuemin={detailsResize.valueMin}
          aria-valuenow={detailsResize.valueNow}
          className={`server-topology__details-resizer${detailsResize.isResizing ? ' is-active' : ''}`}
          onKeyDown={detailsResize.resizeByKeyboard}
          onLostPointerCapture={detailsResize.finishResize}
          onPointerCancel={detailsResize.finishResize}
          onPointerDown={detailsResize.startResize}
          onPointerMove={detailsResize.updateResize}
          onPointerUp={detailsResize.finishResize}
          role="separator"
          tabIndex={0}
        />
        <aside
          className="server-topology__details"
          aria-label={selectedLink ? t.serverTopologyLinkDetails : t.serverDashboardDetails}
          data-selection={selectedLink ? 'link' : selected ? 'node' : 'none'}
          key={detailsKey}
          ref={detailsResize.detailsRef}
        >
          <div className="server-topology__details-scroll" ref={detailsScrollRef}>
            <h2>{selectedLink ? t.serverTopologyLinkDetails : t.serverDashboardDetails}</h2>
            {selectedLink ? (
              <>
                <div className="server-topology__identity">
                  <strong>{linkEndpoints(selectedLink)}</strong>
                </div>
                <form
                  className="server-topology__link-editor"
                  onSubmit={(event) => {
                    event.preventDefault()
                    saveLinkDetails()
                  }}
                >
                  <label htmlFor="server-topology-link-name">{t.serverTopologyLinkName}</label>
                  <Input
                    id="server-topology-link-name"
                    maxLength={TOPOLOGY_LINK_NAME_LIMIT}
                    onChange={(event) => setLinkName(event.target.value)}
                    value={linkName}
                  />
                  <span>{t.serverTopologyLinkKind}</span>
                  <DropdownSelect
                    ariaLabel={t.serverTopologyLinkKind}
                    onChange={(value) => setLinkKind(value as TopologyLinkKind)}
                    options={[
                      { value: 'relation', label: t.serverTopologyLinkKindRelation },
                      { value: 'dependency', label: t.serverTopologyLinkKindDependency },
                      { value: 'traffic', label: t.serverTopologyLinkKindTraffic }
                    ]}
                    value={linkKind}
                  />
                  <span>{t.serverTopologyLinkDirection}</span>
                  <DropdownSelect
                    ariaLabel={t.serverTopologyLinkDirection}
                    onChange={(value) => setLinkDirection(value as TopologyLinkDirection)}
                    options={[
                      { value: 'none', label: t.serverTopologyLinkDirectionNone },
                      { value: 'forward', label: t.serverTopologyLinkDirectionForward },
                      { value: 'reverse', label: t.serverTopologyLinkDirectionReverse },
                      { value: 'both', label: t.serverTopologyLinkDirectionBoth }
                    ]}
                    value={linkDirection}
                  />
                  {linkKind === 'traffic' ? (
                    <p className="server-topology__hint">{t.serverTopologyInterfaceTrafficHint}</p>
                  ) : null}
                  <div className="server-topology__actions">
                    <Button
                      disabled={
                        linkName.trim() === (selectedLink.name ?? '') &&
                        linkKind === selectedLink.kind &&
                        linkDirection === selectedLink.direction
                      }
                      size="panel"
                      type="submit"
                    >
                      {t.save}
                    </Button>
                    <PanelActionButton onClick={() => setPendingRemoval('link')}>
                      {t.serverTopologyRemoveLink}
                    </PanelActionButton>
                  </div>
                </form>
              </>
            ) : selected ? (
              <>
                <div className="server-topology__identity">
                  <strong>{nodeName(selectedId)}</strong>
                  {selectedProfile ? (
                    <span className="server-topology__connection-status">
                      <StatusIndicator aria-hidden="true" status={selectedConnection?.status ?? 'idle'} />
                      {statusLabel(selectedConnection?.status ?? 'idle')}
                    </span>
                  ) : selectedProxy ? (
                    <span className="server-topology__connection-status">
                      {selectedProxy.type.toUpperCase()} ·{' '}
                      {maskConnectionAddresses ? (
                        <MaskedAddressText value={topologyProxyAddress(selectedProxy)} />
                      ) : (
                        topologyProxyAddress(selectedProxy)
                      )}
                    </span>
                  ) : null}
                </div>
                {selectedProfile ? (
                  <dl className="server-topology__facts">
                    <div>
                      <dt>{t.connectionType}</dt>
                      <dd>{protocol(selectedProfile)}</dd>
                    </div>
                    {selectedProfile.type === 'serial' ? (
                      <>
                        <div>
                          <dt>{t.devicePath}</dt>
                          <dd>{selectedProfile.devicePath}</dd>
                        </div>
                        <div>
                          <dt>{t.baudRate}</dt>
                          <dd>{selectedProfile.baudRate}</dd>
                        </div>
                      </>
                    ) : (
                      <>
                        <div>
                          <dt>{t.host}</dt>
                          <dd>
                            {maskConnectionAddresses ? (
                              <MaskedAddressText value={selectedProfile.host} />
                            ) : (
                              selectedProfile.host
                            )}
                          </dd>
                        </div>
                        <div>
                          <dt>{t.port}</dt>
                          <dd>{selectedProfile.port}</dd>
                        </div>
                        {selectedProfile.username ? (
                          <div>
                            <dt>{t.username}</dt>
                            <dd>{selectedProfile.username}</dd>
                          </div>
                        ) : null}
                      </>
                    )}
                    {selectedSystem ? (
                      <div>
                        <dt>{t.serverInspectorSystem}</dt>
                        <dd>{selectedSystem}</dd>
                      </div>
                    ) : null}
                    {selectedProfile.tags?.length ? (
                      <div className="server-topology__tags">
                        <dt>{t.connectionTags}</dt>
                        <dd>
                          {selectedProfile.tags.map((tag) => (
                            <span className="server-topology__tag-chip" key={tag}>
                              {tag}
                            </span>
                          ))}
                        </dd>
                      </div>
                    ) : null}
                    {'note' in selectedProfile && selectedProfile.note?.trim() ? (
                      <div className="server-topology__note">
                        <dt>{t.note}</dt>
                        <dd>{selectedProfile.note}</dd>
                      </div>
                    ) : null}
                  </dl>
                ) : null}
                {selectedProfile ? (
                  <ServerProfileActions
                    profile={selectedProfile}
                    workspaceTabs={workspaceTabs}
                    sessions={sessions}
                    focusedSessionTabId={focusedSessionTabId}
                    onConnectProfile={onConnectProfile}
                    onDisconnectSession={onDisconnectSession}
                    onActivateSession={onActivateSession}
                    onEditConnection={onEditConnection}
                  />
                ) : null}
                {selectedProfile ? (
                  <NodeIdentitySettings
                    key={`identity:${selected.id}`}
                    label={selected.label ?? ''}
                    onChange={(role: TopologyNodeRole, label: string) => {
                      save(updateTopologyNodeIdentity(storeLayout(), selected.id, role, label))
                      if (
                        CONNECTION_DEVICE_ROLES.includes(role as ConnectionDeviceRole) &&
                        selectedProfile.deviceRole !== role
                      ) {
                        void window.fileterm
                          ?.updateProfile(selectedProfile.id, {
                            ...profileToForm(selectedProfile),
                            deviceRole: role as ConnectionDeviceRole
                          })
                          .catch((error) => {
                            console.error('Failed to sync device role to profile:', error)
                          })
                      }
                    }}
                    role={selectedProfile.deviceRole ?? selected.role}
                  />
                ) : null}
                <NodeDisplaySettings
                  size={selected.size}
                  metrics={selectedSupportsMetrics ? selected.metrics : []}
                  metricOrder={selected.metricOrder}
                  serviceCount={selected.services.length}
                  showMetrics={selectedSupportsMetrics}
                  onSizeChange={(size: TopologyNodeSize) =>
                    save(updateTopologyNodeSize(storeLayout(), selected.id, size))
                  }
                  onMetricsChange={(metrics: TopologyNodeMetric[]) =>
                    save(updateTopologyNodeMetrics(storeLayout(), selected.id, metrics))
                  }
                  onMetricOrderChange={(metricOrder: TopologyNodeMetric[]) =>
                    save(updateTopologyNodeMetricOrder(storeLayout(), selected.id, metricOrder))
                  }
                />
                {selectedProfile && selectedProfile.type !== 'serial' ? (
                  <ServiceStatusSettings
                    key={`${selected.id}:${selectedProfile.host}`}
                    defaultHost={selectedProfile.host}
                    nodeId={selected.id}
                    onChange={(services) => save(updateTopologyNodeServices(storeLayout(), selected.id, services))}
                    results={serviceProbeResults}
                    services={selected.services}
                    totalServices={totalServiceChecks}
                  />
                ) : null}
                <section className="server-topology__relations">
                  <h3>{t.serverTopologyRelations}</h3>
                  {selectedRelations.length ? (
                    <ul>
                      {selectedRelations.map((id) => (
                        <li key={id}>
                          <Button size="sm" variant="ghost" onClick={() => focusRelatedNode(id)}>
                            {nodeName(id)}
                          </Button>
                        </li>
                      ))}
                    </ul>
                  ) : (
                    <p className="server-topology__hint">{t.serverTopologyNoRelations}</p>
                  )}
                  {!selectedProxy && (
                    <div className="server-topology__actions server-topology__link-actions">
                      <DropdownSelect
                        ariaLabel={t.serverTopologyPickNode}
                        className="server-topology__select"
                        disabled={canvas.nodes.filter(({ id }) => !isTopologyProxyNode(id)).length < 2}
                        onChange={setLinkTo}
                        options={[
                          { value: '', label: t.serverTopologyPickNode, disabled: true },
                          ...canvas.nodes
                            .filter((node) => node.id !== selectedId && !isTopologyProxyNode(node.id))
                            .map((node) => ({ value: node.id, label: nodeName(node.id) }))
                        ]}
                        size="panel"
                        value={selectedTarget}
                      />
                      <Button
                        disabled={!selectedTarget}
                        onClick={() => {
                          if (linked) setPendingRemoval('link')
                          else {
                            const stored = pinNodes(storeLayout(), [selectedId, selectedTarget])
                            save({
                              ...stored,
                              links: [
                                ...stored.links,
                                { from: selectedId, to: selectedTarget, kind: 'relation', direction: 'none' }
                              ]
                            })
                          }
                        }}
                        size="panel"
                      >
                        {linked ? t.serverTopologyRemoveLink : t.serverTopologyAddLink}
                      </Button>
                    </div>
                  )}
                </section>
                <NodeMemo
                  key={`memo:${selected.id}`}
                  memo={selected.memo ?? ''}
                  onSave={(memo) => save(updateTopologyNodeMemo(storeLayout(), selected.id, memo))}
                />
                {!routeNodeIds.has(selectedId) && (
                  <PanelActionButton onClick={() => setPendingRemoval('node')}>
                    {t.serverTopologyRemoveNode}
                  </PanelActionButton>
                )}
              </>
            ) : (
              <p className="server-topology__hint">
                {canvas.nodes.length ? t.serverTopologySelectNode : t.serverTopologyEmpty}
              </p>
            )}
            {saveFailed ? (
              <p className="server-topology__error" role="alert">
                {t.serverTopologySaveError}
              </p>
            ) : null}
            {showRoutes && proxyError && (
              <p className="server-topology__error" role="alert">
                {t.serverTopologyProxyLoadError}
              </p>
            )}
          </div>
          <VerticalScrollbar ariaLabel={t.serverDashboardDetails} scrollRef={detailsScrollRef} />
        </aside>
      </div>
      {pendingRemoval ? (
        <ConfirmActionDialog
          confirmLabel={pendingRemoval === 'node' ? t.serverTopologyRemoveNode : t.serverTopologyRemoveLink}
          description={
            pendingRemoval === 'node'
              ? t.serverTopologyRemoveNodeDescription.replace('{node}', nodeName(selectedId))
              : linkToRemove && linkEndpoints(linkToRemove)
          }
          errorMessage={saveFailed ? t.serverTopologySaveError : null}
          onClose={() => setPendingRemoval(null)}
          onConfirm={confirmRemoval}
          title={pendingRemoval === 'node' ? t.serverTopologyRemoveNode : t.serverTopologyRemoveLink}
        />
      ) : null}
      {contextMenu && contextMenuItems.length > 0 ? (
        <ContextMenu
          autoFocus={false}
          items={contextMenuItems}
          onClose={() => setContextMenu(null)}
          position={contextMenu.position}
        />
      ) : null}
    </section>
  )
}
