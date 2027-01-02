import { useEffect, useMemo, useRef, useState } from 'react'
import type {
  ConnectionProfile,
  TopologyServiceProbeIntervalSeconds,
  TopologyTcpProbeResult,
  TopologyTcpProbeTarget
} from '@fileterm/core'
import {
  reconcileTopologyProbeResults,
  TOPOLOGY_SERVICE_BOARD_LIMIT,
  TOPOLOGY_SERVICE_RESULT_MAX_AGE_MS,
  topologyServiceProbeId,
  type TopologyBoard
} from '../server-topology-model'

export function useTopologyServiceProbes(
  board: TopologyBoard | null,
  profiles: ConnectionProfile[],
  topologyServiceProbeIntervalSeconds: TopologyServiceProbeIntervalSeconds
) {
  const [serviceProbeResults, setServiceProbeResults] = useState<Record<string, TopologyTcpProbeResult>>({})
  const previousServiceProbeTargets = useRef<TopologyTcpProbeTarget[]>([])
  const serviceProbeRef = useRef<() => void>(() => {})
  const serviceProbeProfileIds = useMemo(
    () => new Set(profiles.filter((profile) => profile.type !== 'serial').map((profile) => profile.id)),
    [profiles]
  )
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
  const visibleServiceProbeResults = reconcileTopologyProbeResults(
    previousServiceProbeTargets.current,
    JSON.parse(serviceProbeTargetsKey) as TopologyTcpProbeTarget[],
    serviceProbeResults
  )

  useEffect(() => {
    const serviceProbeTargets = JSON.parse(serviceProbeTargetsKey) as TopologyTcpProbeTarget[]
    const previousTargets = previousServiceProbeTargets.current
    previousServiceProbeTargets.current = serviceProbeTargets
    if (!serviceProbeTargets.length) {
      setServiceProbeResults({})
      serviceProbeRef.current = () => {}
      return
    }

    let active = true
    let inFlight = false
    setServiceProbeResults((current) => reconcileTopologyProbeResults(previousTargets, serviceProbeTargets, current))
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

  return visibleServiceProbeResults
}
