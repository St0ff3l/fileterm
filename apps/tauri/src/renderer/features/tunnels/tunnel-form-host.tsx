import { useEffect, useMemo, useState } from 'react'
import type {
  ConnectionProfile,
  CreateTunnelProfileInput,
  TunnelProfile,
  TunnelProfileType,
  UpdateTunnelProfileInput
} from '@fileterm/core'
import { useTunnelLibrary } from '../../hooks/use-tunnel-library'
import { useWindowReveal } from '../../hooks/use-window-reveal'
import { WorkspaceLoadingState } from '../common/workspace-loading-state'
import { RouteFormUnavailable } from '../common/route-form-unavailable'
import { TunnelEditDialog } from './tunnel-edit-dialog'
import { t } from '../../i18n'

export function TunnelFormHost({
  mode,
  tunnelId,
  initialType = 'ssh',
  standalone = false,
  onClose,
  onBusyChange
}: {
  mode: 'create' | 'edit'
  tunnelId?: string | null
  initialType?: TunnelProfileType
  standalone?: boolean
  onClose(): void
  onBusyChange?(busy: boolean): void
}) {
  const { tunnels, loading, error, reload, saveTunnel } = useTunnelLibrary()
  const [source, setSource] = useState<TunnelProfile | null>(null)
  const [retrying, setRetrying] = useState(false)
  const [connectionLibrary, setConnectionLibrary] = useState<{ profiles?: ConnectionProfile[]; error?: string }>()
  useEffect(() => {
    let active = true
    void window.fileterm?.getConnectionLibrary().then(
      ({ profiles }) => {
        if (active) setConnectionLibrary({ profiles })
      },
      (error: unknown) => {
        if (active) setConnectionLibrary({ error: error instanceof Error ? error.message : String(error) })
      }
    )
    return () => {
      active = false
    }
  }, [])
  const [isSubmitting, setIsSubmitting] = useState(false)
  const candidate = useMemo(
    () => (mode === 'edit' && tunnelId ? (tunnels.find((tunnel) => tunnel.id === tunnelId) ?? null) : null),
    [mode, tunnelId, tunnels]
  )
  useEffect(() => {
    if (mode === 'edit' && !source && !loading && !error && candidate) {
      setSource(JSON.parse(JSON.stringify(candidate)) as TunnelProfile)
    }
  }, [candidate, error, loading, mode, source])
  const waitingSource = mode === 'edit' && !source && (loading || retrying || (!error && Boolean(candidate)))
  const ready = (!window.fileterm || Boolean(connectionLibrary)) && !waitingSource
  useWindowReveal(standalone && Boolean(window.fileterm) && ready)

  if (!ready) {
    return <WorkspaceLoadingState className="connection-form-window" label={t.loadingTunnels} />
  }
  if (mode === 'edit' && !source) {
    return (
      <RouteFormUnavailable
        message={error || t.tunnelFormUnavailable}
        onClose={onClose}
        onRetry={
          error
            ? () => {
                setRetrying(true)
                void reload().finally(() => setRetrying(false))
              }
            : undefined
        }
      />
    )
  }

  return (
    <TunnelEditDialog
      initialTunnel={source}
      connectionProfiles={connectionLibrary?.profiles}
      connectionProfilesError={connectionLibrary?.error}
      initialType={initialType}
      isOpen
      isSubmitting={isSubmitting}
      standalone={standalone}
      onClose={onClose}
      onSave={async (input: CreateTunnelProfileInput | UpdateTunnelProfileInput) => {
        setIsSubmitting(true)
        onBusyChange?.(true)
        try {
          await saveTunnel(input)
        } finally {
          onBusyChange?.(false)
          setIsSubmitting(false)
        }
      }}
    />
  )
}
