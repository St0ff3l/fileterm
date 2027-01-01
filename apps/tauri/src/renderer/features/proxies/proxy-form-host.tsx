import { useEffect, useMemo, useState } from 'react'
import type {
  CreateProxyProfileInput,
  ProxyProfile,
  TestProxyProfileInput,
  UpdateProxyProfileInput
} from '@fileterm/core'
import { useProxyLibrary } from '../../hooks/use-proxy-library'
import { useWindowReveal } from '../../hooks/use-window-reveal'
import { t } from '../../i18n'
import { RouteFormUnavailable } from '../common/route-form-unavailable'
import { WorkspaceLoadingState } from '../common/workspace-loading-state'
import { ProxyEditDialog } from './proxy-edit-dialog'

export function ProxyFormHost({
  mode,
  proxyId,
  initialType = 'socks5',
  standalone = false,
  onClose,
  onBusyChange
}: {
  mode: 'create' | 'edit'
  proxyId?: string | null
  initialType?: 'socks5' | 'http'
  standalone?: boolean
  onClose(): void
  onBusyChange?(busy: boolean): void
}) {
  const { proxies, loading, error, refresh, saveProxy, testProxy } = useProxyLibrary()
  const [isSubmitting, setIsSubmitting] = useState(false)
  const [retrying, setRetrying] = useState(false)
  const [source, setSource] = useState<ProxyProfile | null>(null)

  const editingProxy = useMemo(() => {
    if (mode !== 'edit' || !proxyId) return null
    return proxies.find((p) => p.id === proxyId) ?? null
  }, [mode, proxyId, proxies])

  useEffect(() => {
    if (mode === 'edit' && !source && !loading && !error && editingProxy) {
      setSource(JSON.parse(JSON.stringify(editingProxy)) as ProxyProfile)
    }
  }, [editingProxy, error, loading, mode, source])

  const waiting = mode === 'edit' && !source && (loading || retrying || (!error && Boolean(editingProxy)))
  useWindowReveal(standalone && Boolean(window.fileterm) && !waiting)

  const handleSave = async (input: CreateProxyProfileInput | UpdateProxyProfileInput) => {
    setIsSubmitting(true)
    onBusyChange?.(true)
    try {
      await saveProxy(input)
    } finally {
      onBusyChange?.(false)
      setIsSubmitting(false)
    }
  }

  const handleTest = async (input: TestProxyProfileInput) => {
    onBusyChange?.(true)
    try {
      return await testProxy(input)
    } finally {
      onBusyChange?.(false)
    }
  }

  if (waiting) {
    return <WorkspaceLoadingState className="connection-form-window" />
  }
  if (mode === 'edit' && !source) {
    return (
      <RouteFormUnavailable
        message={error || t.proxyFormUnavailable}
        onClose={onClose}
        onRetry={
          error
            ? () => {
                setRetrying(true)
                void refresh().finally(() => setRetrying(false))
              }
            : undefined
        }
      />
    )
  }

  return (
    <ProxyEditDialog
      initialProxy={source}
      initialType={initialType}
      isOpen={true}
      isSubmitting={isSubmitting}
      standalone={standalone}
      onClose={onClose}
      onSave={handleSave}
      onTest={handleTest}
    />
  )
}
