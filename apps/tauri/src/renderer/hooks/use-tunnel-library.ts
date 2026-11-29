import { useCallback, useEffect, useRef, useState } from 'react'
import type { CreateTunnelProfileInput, TunnelProfile, UpdateTunnelProfileInput } from '@fileterm/core'

export function useTunnelLibrary() {
  const [tunnels, setTunnels] = useState<TunnelProfile[]>([])
  const [loading, setLoading] = useState(Boolean(window.fileterm))
  const [error, setError] = useState<string | null>(null)

  const reloadVersion = useRef(0)

  const reload = useCallback(async () => {
    const version = ++reloadVersion.current
    const desktopApi = window.fileterm
    if (!desktopApi) {
      setTunnels([])
      setLoading(false)
      return
    }
    try {
      const profiles = await desktopApi.listTunnelProfiles()
      if (reloadVersion.current === version) {
        setTunnels(profiles)
        setError(null)
      }
    } catch (cause) {
      if (reloadVersion.current === version) {
        setError(cause instanceof Error ? cause.message : String(cause))
      }
    } finally {
      if (reloadVersion.current === version) setLoading(false)
    }
  }, [])

  useEffect(() => {
    void reload()
    const stop = window.fileterm?.onTunnelsChanged?.(() => void reload())
    return () => stop?.()
  }, [reload])

  const saveTunnel = useCallback(async (input: CreateTunnelProfileInput | UpdateTunnelProfileInput) => {
    const desktopApi = window.fileterm
    if (!desktopApi) throw new Error('桌面 API 不可用')
    const saved = await desktopApi.saveTunnelProfile(input)
    setTunnels((previous) => {
      const withoutSaved = previous.filter((tunnel) => tunnel.id !== saved.id)
      return [saved, ...withoutSaved]
    })
    setError(null)
    return saved
  }, [])

  const deleteTunnel = useCallback(async (id: string) => {
    const desktopApi = window.fileterm
    if (!desktopApi) throw new Error('桌面 API 不可用')
    await desktopApi.deleteTunnelProfile(id)
    setTunnels((previous) => previous.filter((tunnel) => tunnel.id !== id))
    setError(null)
  }, [])

  const setTunnelRunning = useCallback(
    async (id: string, running: boolean) => {
      const desktopApi = window.fileterm
      if (!desktopApi) return
      const version = reloadVersion.current
      const status = await desktopApi.setStandaloneTunnelRunning(id, running)
      if (reloadVersion.current === version) {
        setTunnels((previous) =>
          previous.map((tunnel) => (tunnel.id === id ? { ...tunnel, standaloneStatus: status } : tunnel))
        )
      }
      await reload()
    },
    [reload]
  )

  return {
    tunnels,
    loading,
    error,
    clearError: () => setError(null),
    reload,
    saveTunnel,
    setTunnelRunning,
    deleteTunnel
  }
}
