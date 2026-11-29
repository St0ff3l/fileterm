import { useEffect, useMemo, useState } from 'react'
import type {
  ConnectionProfile,
  CreateTunnelProfileInput,
  TunnelProfileType,
  UpdateTunnelProfileInput
} from '@fileterm/core'
import { useTunnelLibrary } from '../../hooks/use-tunnel-library'
import { useWindowReveal } from '../../hooks/use-window-reveal'
import { WorkspaceLoadingState } from '../common/workspace-loading-state'
import { TunnelEditDialog } from './tunnel-edit-dialog'
import { t } from '../../i18n'

export function TunnelFormHost({
  mode,
  tunnelId,
  initialType = 'ssh',
  standalone = false,
  onClose
}: {
  mode: 'create' | 'edit'
  tunnelId?: string | null
  initialType?: TunnelProfileType
  standalone?: boolean
  onClose(): void
}) {
  const { tunnels, loading, saveTunnel } = useTunnelLibrary()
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
  const ready = !window.fileterm || (Boolean(connectionLibrary) && (mode !== 'edit' || !loading))
  useWindowReveal(standalone && Boolean(window.fileterm) && ready)
  const initialTunnel = useMemo(
    () => (mode === 'edit' && tunnelId ? (tunnels.find((tunnel) => tunnel.id === tunnelId) ?? null) : null),
    [mode, tunnelId, tunnels]
  )

  if (!ready) {
    return <WorkspaceLoadingState className="connection-form-window" label={t.loadingTunnels} />
  }

  return (
    <TunnelEditDialog
      initialTunnel={initialTunnel}
      connectionProfiles={connectionLibrary?.profiles}
      connectionProfilesError={connectionLibrary?.error}
      initialType={initialType}
      isOpen
      isSubmitting={isSubmitting}
      standalone={standalone}
      onClose={onClose}
      onSave={async (input: CreateTunnelProfileInput | UpdateTunnelProfileInput) => {
        setIsSubmitting(true)
        try {
          await saveTunnel(input)
          onClose()
        } finally {
          setIsSubmitting(false)
        }
      }}
    />
  )
}
