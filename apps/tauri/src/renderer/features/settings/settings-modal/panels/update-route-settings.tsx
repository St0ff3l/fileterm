import type { AppUpdateStatus, FileTermDesktopApi, UpdateRouteReport, UpdateRoutes } from '@fileterm/core'
import { useRef, useState } from 'react'
import { Input } from '../../../../components/common/input/input'
import { Button } from '../../../../components/common/button/button'
import type { LocaleMessages } from '../../../../i18n'
import { ConfirmActionDialog } from '../../../common/confirm-action-dialog'
import { DropdownSelect } from '../../../common/dropdown-select'
import { useSettingsModalContext } from '../context'
import { addRoute, availableRoutes, removeRoute, routeLabel } from './update-routes'

type RouteContext = {
  desktopApi: FileTermDesktopApi
  updateRoutes?: UpdateRoutes
  setUpdateRoutes: (routes: UpdateRoutes) => void
  updateChannel: UpdateRouteReport['channel']
  updateStatus: AppUpdateStatus
  t: LocaleMessages
  isSavingUpdatePreference: boolean
  setIsSavingUpdatePreference: (busy: boolean) => void
}

export function UpdateRouteSettings() {
  const {
    desktopApi,
    updateRoutes: prefs,
    setUpdateRoutes,
    updateStatus,
    updateChannel,
    t,
    isSavingUpdatePreference,
    setIsSavingUpdatePreference
  } = useSettingsModalContext<RouteContext>()
  const [input, setInput] = useState('')
  const [removing, setRemoving] = useState<string | null>(null)
  const [error, setError] = useState('')
  const [message, setMessage] = useState('')
  const [testing, setTesting] = useState(false)
  const [manual, setManual] = useState<UpdateRouteReport>()
  const pending = useRef(false)
  if (!prefs) return null
  const automatic = updateStatus.routeReport
  const latest = manual && manual.checkedAt > (automatic?.checkedAt ?? 0) ? manual : automatic
  const report = latest?.mode === prefs.selected && latest.channel === updateChannel ? latest : undefined
  const routes = availableRoutes(prefs)
  const busy = testing || isSavingUpdatePreference || updateStatus.state === 'checking'
  const locked = busy || updateStatus.state === 'downloading'
  const active = report?.routes.filter((r) =>
    prefs.selected === 'auto' ? routes.includes(r.route) : r.route === prefs.selected
  )
  const errors = {
    stale: t.routeStale,
    invalid: t.routeInvalid,
    timeout: t.routeTimeout,
    missing: t.routeOffline,
    offline: t.routeOffline
  }
  const save = async (next: UpdateRoutes, success: string, clearInput = false) => {
    if (locked || pending.current) return
    pending.current = true
    setIsSavingUpdatePreference(true)
    setMessage(t.saving)
    setError('')
    try {
      const saved = await desktopApi.setUiPreferences({ updateRoutes: next })
      if (!saved.updateRoutes) throw Error()
      setUpdateRoutes(saved.updateRoutes)
      setManual(undefined)
      if (clearInput) setInput('')
      setMessage(success)
    } catch {
      setMessage('')
      setError(t.updatePreferenceSaveFailed)
    } finally {
      pending.current = false
      setIsSavingUpdatePreference(false)
    }
  }
  const add = () => {
    const next = addRoute(prefs, input)
    if (typeof next === 'string') {
      setMessage('')
      setError({ invalid: t.routeInvalidInput, duplicate: t.routeDuplicate, limit: t.routeLimit }[next])
      return
    }
    void save(next, t.routeAdded, true)
  }
  const probe = async () => {
    if (busy || pending.current) return
    pending.current = true
    setTesting(true)
    setMessage('')
    setError('')
    try {
      const result = await desktopApi.probeUpdateRoutes()
      setManual(result)
      if (!result.selected) setError(t.routeFailed)
    } catch {
      setError(t.routeFailed)
    } finally {
      pending.current = false
      setTesting(false)
    }
  }
  return (
    <div className="update-routes">
      <div className="update-check-preference">
        <div>
          <strong>{t.routeTitle}</strong>
          <p>{t.routePrivacy}</p>
        </div>
        <DropdownSelect
          ariaLabel={t.routeTitle}
          className="update-check-preference-select"
          value={prefs.selected}
          disabled={locked}
          onChange={(selected) => {
            if (selected !== prefs.selected) void save({ ...prefs, selected }, t.routeSaved)
          }}
          options={[
            { value: 'auto', label: t.routeAuto },
            ...routes.map((route) => ({ value: route, label: route === 'github' ? t.routeDirect : routeLabel(route) }))
          ]}
        />
      </div>
      <div className="update-route-list">
        {routes.map((route) => {
          const row = active?.find((r) => r.route === route)
          return (
            <div key={route} className="update-route-row">
              <span className="update-route-name" title={route}>
                {routeLabel(route)}
              </span>
              {row && report?.selected === route ? <span className="update-route-best">{t.routeSelected}</span> : null}
              <span>{row ? (row.state === 'ok' ? row.ms + ' ms' : errors[row.state]) : t.routeUntested}</span>
              {route !== 'github' ? (
                <Button
                  size="panel"
                  variant="ghost"
                  disabled={locked}
                  aria-label={t.routeRemove + ' ' + routeLabel(route)}
                  onClick={() => setRemoving(route)}
                >
                  {t.routeRemove}
                </Button>
              ) : null}
            </div>
          )
        })}
        <div className="update-route-row">
          <span className="update-route-note">
            {active?.length && report ? new Date(report.checkedAt).toLocaleTimeString() + ' · ' : ''}
            {t.routeProbeHint}
          </span>
          <Button size="panel" disabled={busy} loading={testing} onClick={() => void probe()}>
            {testing ? t.routeTesting : t.routeProbe}
          </Button>
        </div>
        <div className="update-route-row update-route-add">
          <Input
            sizeVariant="panel"
            aria-label={t.routeNew}
            placeholder={t.routeNew + ' · https://proxy.example.com/'}
            value={input}
            disabled={locked}
            autoComplete="off"
            spellCheck={false}
            onChange={(event) => {
              setInput(event.target.value)
              setError('')
              setMessage('')
            }}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
                event.preventDefault()
                event.stopPropagation()
                add()
              }
            }}
          />
          <Button size="panel" disabled={locked || !input.trim()} onClick={add}>
            {t.routeAdd}
          </Button>
        </div>
        {error ? (
          <p className="modal-error" role="alert">
            {error}
          </p>
        ) : null}
        {message ? <span role="status">{message}</span> : null}
      </div>
      {removing ? (
        <ConfirmActionDialog
          title={t.routeConfirm}
          description={removing + (removing === prefs.selected ? ' · ' + t.routeReset : '')}
          confirmLabel={t.routeRemove}
          confirmVariant="danger"
          onClose={() => setRemoving(null)}
          onConfirm={() => {
            setRemoving(null)
            void save(
              removeRoute(prefs, removing),
              prefs.custom.includes(removing) ? t.routeRemoved : t.routeBuiltinRemoved.replace('{route}', removing)
            )
          }}
        />
      ) : null}
    </div>
  )
}
