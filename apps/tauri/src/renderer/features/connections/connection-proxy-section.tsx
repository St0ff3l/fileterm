import { Input } from '../../components/common/input/input'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { useEffect, useMemo, useRef, useState } from 'react'
import type { CreateProfileInput, ProxyProfile } from '@fileterm/core'
import { t } from '../../i18n'
import { DropdownSelect } from '../common/dropdown-select'
import { AppIcon } from '../common/app-icon'
import { useProxyLibrary } from '../../hooks/use-proxy-library'
import { ProxyEditDialog } from '../proxies/proxy-edit-dialog'
import type { ConnectionFormSetter } from './connection-modal-utils'

export function ConnectionProxySection({
  form,
  setForm,
  noProxyLabel = t.proxySourceDirect
}: {
  form: CreateProfileInput
  setForm: ConnectionFormSetter
  noProxyLabel?: string
}) {
  const { proxies, saveProxy, testProxy } = useProxyLibrary()

  const selectedProxy = useMemo(() => {
    if (!form.proxyProfileId) return null
    return proxies.find((p) => p.id === form.proxyProfileId) ?? null
  }, [form.proxyProfileId, proxies])

  const selectValue = useMemo(() => {
    if (form.proxyProfileId) return `saved:${form.proxyProfileId}`
    if (form.proxy?.type && form.proxy.type !== 'none') return 'custom'
    return 'none'
  }, [form.proxyProfileId, form.proxy?.type])

  const options = useMemo(() => {
    const list: Array<{ value: string; label: string }> = [{ value: 'none', label: noProxyLabel }]

    if (form.proxyProfileId && !proxies.some((proxy) => proxy.id === form.proxyProfileId)) {
      list.push({ value: `saved:${form.proxyProfileId}`, label: t.proxySourceSaved })
    }

    for (const p of proxies) {
      list.push({
        value: `saved:${p.id}`,
        label: `${p.name} (${p.type.toUpperCase()} · ${p.host}:${p.port})`
      })
    }

    list.push({ value: 'custom', label: t.proxySourceCustom })
    return list
  }, [form.proxyProfileId, noProxyLabel, proxies])

  const handleSelectChange = (value: string) => {
    if (value === 'none') {
      setForm((prev) => ({
        ...prev,
        proxyProfileId: undefined,
        proxy: undefined,
        proxyPassword: ''
      }))
    } else if (value === 'custom') {
      setForm((prev) => ({
        ...prev,
        proxyProfileId: undefined,
        proxy: prev.proxy?.type && prev.proxy.type !== 'none' ? prev.proxy : { type: 'socks5', host: '', port: 1080 }
      }))
    } else if (value.startsWith('saved:')) {
      const proxyId = value.slice(6)
      const target = proxies.find((p) => p.id === proxyId)
      if (target) {
        setForm((prev) => ({
          ...prev,
          proxyProfileId: target.id,
          proxy: {
            type: target.type,
            host: target.host,
            port: target.port,
            username: target.username
          },
          proxyPassword: ''
        }))
      }
    }
  }

  const [editingProxy, setEditingProxy] = useState<ProxyProfile | null>(null)
  const [isCreatingProxy, setIsCreatingProxy] = useState(false)
  const [isSubmitting, setIsSubmitting] = useState(false)

  const isWaitingForNewProxyRef = useRef(false)
  const previousProxyIdsRef = useRef<Set<string>>(new Set(proxies.map((p) => p.id)))

  useEffect(() => {
    if (isWaitingForNewProxyRef.current) {
      const newProxy = proxies.find((p) => !previousProxyIdsRef.current.has(p.id))
      if (newProxy) {
        handleSelectChange(`saved:${newProxy.id}`)
        isWaitingForNewProxyRef.current = false
      }
    }
    previousProxyIdsRef.current = new Set(proxies.map((p) => p.id))
  }, [proxies])

  useEffect(() => {
    if (
      selectedProxy &&
      form.proxyProfileId === selectedProxy.id &&
      (form.proxy?.type !== selectedProxy.type ||
        form.proxy.host !== selectedProxy.host ||
        form.proxy.port !== selectedProxy.port ||
        form.proxy.username !== selectedProxy.username)
    ) {
      setForm((prev) => ({
        ...prev,
        proxy: {
          type: selectedProxy.type,
          host: selectedProxy.host,
          port: selectedProxy.port,
          username: selectedProxy.username
        }
      }))
    }
  }, [selectedProxy, form.proxyProfileId, form.proxy, setForm])

  const handleCreateProxy = () => {
    isWaitingForNewProxyRef.current = true
    if (window.fileterm?.openProxyFormWindow) {
      void window.fileterm.openProxyFormWindow('create')
    } else {
      setIsCreatingProxy(true)
    }
  }

  const handleEditProxy = () => {
    if (!selectedProxy) return
    if (window.fileterm?.openProxyFormWindow) {
      void window.fileterm.openProxyFormWindow('edit', selectedProxy.id)
    } else {
      setEditingProxy(selectedProxy)
    }
  }

  return (
    <fieldset className="ssh-fieldset">
      <legend>{t.proxyServer}</legend>
      <div className="network-card__body">
        <div className="network-setting-row">
          <span className="network-setting-row__label">{t.proxySource}</span>
          <div className="network-setting-row__control">
            <DropdownSelect
              className="network-select-control"
              value={selectValue}
              options={options}
              onChange={handleSelectChange}
            />
            <button
              type="button"
              className="flat-button network-create-btn"
              onClick={handleCreateProxy}
              title={t.newProxy}
            >
              <AppIcon name="plus" size={13} />
              <AlignedLabel alignTo="button">{t.newProxy}</AlignedLabel>
            </button>
          </div>
        </div>

        {selectValue.startsWith('saved:') ? (
          <div className="proxy-saved-selected-card">
            <div className="proxy-saved-selected-header">
              <div className="proxy-saved-selected-info">
                <span
                  className={`proxy-type-badge proxy-type-badge--${selectedProxy?.type ?? form.proxy?.type ?? 'socks5'}`}
                >
                  {(selectedProxy?.type ?? form.proxy?.type ?? 'SOCKS5').toUpperCase()}
                </span>
                <strong className="proxy-saved-selected-name">{selectedProxy?.name ?? '已选全局代理'}</strong>
                <span className="proxy-saved-selected-endpoint">
                  {selectedProxy
                    ? `${selectedProxy.host}:${selectedProxy.port}`
                    : form.proxy
                      ? `${form.proxy.host}:${form.proxy.port}`
                      : ''}
                </span>
              </div>
              {selectedProxy ? (
                <button
                  type="button"
                  className="flat-button proxy-card-edit-btn"
                  onClick={handleEditProxy}
                  title={t.edit}
                >
                  <AppIcon name="edit" size={13} />
                  <AlignedLabel alignTo="button">{t.edit}</AlignedLabel>
                </button>
              ) : null}
            </div>
            <div className="proxy-saved-selected-note">
              <AppIcon name="info" size={14} />
              <span>已绑定全局代理配置，该连接将自动通过此代理中继网络请求。</span>
            </div>
          </div>
        ) : null}

        {selectValue === 'custom' ? (
          <div className="proxy-custom-grid">
            <label>
              <span>{t.proxyProtocol}</span>
              <DropdownSelect
                value={form.proxy?.type ?? 'socks5'}
                options={[
                  { value: 'socks5', label: t.proxyProtocolSocks5 },
                  { value: 'http', label: t.proxyProtocolHttpConnect }
                ]}
                onChange={(value) =>
                  setForm((prev) => ({
                    ...prev,
                    proxy: {
                      ...(prev.proxy ?? { host: '', port: 1080 }),
                      type: value as 'socks5' | 'http'
                    }
                  }))
                }
              />
            </label>
            <label>
              <span>{t.host}</span>
              <Input
                sizeVariant="embedded"
                value={form.proxy?.host ?? ''}
                onChange={(event) =>
                  setForm((prev) => ({
                    ...prev,
                    proxy: { ...(prev.proxy ?? { type: 'socks5', port: 1080 }), host: event.target.value }
                  }))
                }
              />
            </label>
            <label>
              <span>{t.port}</span>
              <Input
                sizeVariant="embedded"
                inputMode="numeric"
                value={form.proxy?.port ?? 1080}
                onChange={(event) =>
                  setForm((prev) => ({
                    ...prev,
                    proxy: { ...(prev.proxy ?? { type: 'socks5', host: '' }), port: Number(event.target.value) }
                  }))
                }
              />
            </label>
            <label>
              <span>{t.username}</span>
              <Input
                sizeVariant="embedded"
                value={form.proxy?.username ?? ''}
                onChange={(event) =>
                  setForm((prev) => ({
                    ...prev,
                    proxy: { ...(prev.proxy ?? { type: 'socks5', host: '', port: 1080 }), username: event.target.value }
                  }))
                }
              />
            </label>
            <label>
              <span>{t.password}</span>
              <Input
                sizeVariant="embedded"
                type="password"
                value={form.proxyPassword ?? ''}
                onChange={(event) => setForm((prev) => ({ ...prev, proxyPassword: event.target.value }))}
              />
            </label>
          </div>
        ) : null}
      </div>

      {editingProxy ? (
        <ProxyEditDialog
          isOpen
          initialProxy={editingProxy}
          isSubmitting={isSubmitting}
          onClose={() => setEditingProxy(null)}
          onSave={async (input) => {
            setIsSubmitting(true)
            try {
              const saved = await saveProxy(input)
              setEditingProxy(null)
              setForm((prev) => ({
                ...prev,
                proxyProfileId: saved.id,
                proxy: {
                  type: saved.type,
                  host: saved.host,
                  port: saved.port,
                  username: saved.username
                }
              }))
            } finally {
              setIsSubmitting(false)
            }
          }}
          onTest={testProxy}
        />
      ) : null}

      {isCreatingProxy ? (
        <ProxyEditDialog
          isOpen={isCreatingProxy}
          isSubmitting={isSubmitting}
          onClose={() => setIsCreatingProxy(false)}
          onSave={async (input) => {
            setIsSubmitting(true)
            try {
              const saved = await saveProxy(input)
              setIsCreatingProxy(false)
              setForm((prev) => ({
                ...prev,
                proxyProfileId: saved.id,
                proxy: {
                  type: saved.type,
                  host: saved.host,
                  port: saved.port,
                  username: saved.username
                }
              }))
            } finally {
              setIsSubmitting(false)
            }
          }}
          onTest={testProxy}
        />
      ) : null}
    </fieldset>
  )
}
