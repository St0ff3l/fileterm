import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { useCallback, useEffect, useState } from 'react'
import type { SerialLineStatus } from '@fileterm/core'
import { AppIcon } from '../common/app-icon'
import { ConfirmActionDialog } from '../common/confirm-action-dialog'
import { localizeSerialTerminalText, t } from '../../i18n'
import { SerialTransferPanel } from './serial-transfer-panel'
import { SerialQuickSendPanel } from './serial-quick-send-panel'

const INITIAL_STATUS: SerialLineStatus = {
  dtr: null,
  rts: null,
  dtrReadback: false,
  rtsReadback: false,
  rtsManual: true,
  cts: null,
  dsr: null,
  ring: null,
  carrierDetect: null
}

function lineValue(value: boolean | null | undefined) {
  if (value === null || value === undefined) {
    return t.serialStatusUnavailable
  }
  return value ? 'ON' : 'OFF'
}

export function SerialToolbar({
  profileId,
  revision,
  tabId,
  connected
}: {
  profileId: string
  revision?: string
  tabId: string
  connected: boolean
}) {
  const [status, setStatus] = useState<SerialLineStatus>(INITIAL_STATUS)
  const [busy, setBusy] = useState(false)
  const [transferBusy, setTransferBusy] = useState(false)
  const [error, setError] = useState<string | null>(null)
  const [pendingAction, setPendingAction] = useState<'clear-buffers' | 'reset' | null>(null)
  const serialBusy = busy || transferBusy

  const refreshStatus = useCallback(async () => {
    if (!connected || transferBusy || !window.fileterm?.serialControl) {
      return
    }
    try {
      const next = await window.fileterm.serialControl(tabId, 'status')
      setStatus(next)
    } catch {
      setStatus(INITIAL_STATUS)
    }
  }, [connected, tabId, transferBusy])

  useEffect(() => {
    if (!connected || transferBusy) {
      setStatus(INITIAL_STATUS)
      return
    }
    void refreshStatus()
    const timer = window.setInterval(() => void refreshStatus(), 1000)
    return () => window.clearInterval(timer)
  }, [connected, refreshStatus, transferBusy])

  const runControl = useCallback(
    async (
      action: 'set-dtr' | 'set-rts' | 'pulse-dtr' | 'pulse-rts' | 'send-break' | 'clear-buffers' | 'reset',
      value?: boolean
    ) => {
      if (!connected || transferBusy || !window.fileterm?.serialControl) {
        return
      }
      setBusy(true)
      setError(null)
      try {
        const next = await window.fileterm.serialControl(
          tabId,
          action,
          value,
          action === 'send-break' ? 250 : action.startsWith('pulse-') ? 100 : undefined
        )
        setStatus(next)
      } catch (nextError) {
        setError(localizeSerialTerminalText(String(nextError)))
      } finally {
        setBusy(false)
      }
    },
    [connected, tabId, transferBusy]
  )

  const confirmPendingAction = useCallback(async () => {
    if (!pendingAction) return
    const action = pendingAction
    setPendingAction(null)
    await runControl(action)
  }, [pendingAction, runControl])

  return (
    <div className="serial-toolbar" onClick={(event) => event.stopPropagation()}>
      <div className="serial-toolbar__controls" role="group" aria-label={t.serialControlStatus}>
        <button
          aria-pressed={status.dtr === true}
          className={status.dtr === true ? 'is-active' : undefined}
          disabled={!connected || serialBusy}
          title={t.serialControlDtr}
          type="button"
          onClick={() => void runControl('set-dtr', status.dtr !== true)}
        >
          <AlignedLabel alignTo="button">{t.serialControlDtr}</AlignedLabel>
        </button>
        <button
          disabled={!connected || serialBusy}
          title={t.serialControlPulseDtr}
          type="button"
          onClick={() => void runControl('pulse-dtr')}
        >
          <AlignedLabel alignTo="button">{t.serialControlPulseDtr}</AlignedLabel>
        </button>
        <button
          aria-pressed={status.rts === true}
          className={status.rts === true ? 'is-active' : undefined}
          disabled={!connected || serialBusy || !status.rtsManual}
          title={t.serialControlRts}
          type="button"
          onClick={() => void runControl('set-rts', status.rts !== true)}
        >
          <AlignedLabel alignTo="button">{t.serialControlRts}</AlignedLabel>
        </button>
        <button
          disabled={!connected || serialBusy || !status.rtsManual}
          title={t.serialControlPulseRts}
          type="button"
          onClick={() => void runControl('pulse-rts')}
        >
          <AlignedLabel alignTo="button">{t.serialControlPulseRts}</AlignedLabel>
        </button>
        <button
          disabled={!connected || serialBusy}
          title={t.serialControlBreak}
          type="button"
          onClick={() => void runControl('send-break')}
        >
          <AppIcon name="flash" size={13} />
          <AlignedLabel alignTo="button">{t.serialControlBreak}</AlignedLabel>
        </button>
        <button
          disabled={!connected || serialBusy}
          title={t.serialControlClear}
          type="button"
          onClick={() => setPendingAction('clear-buffers')}
        >
          <AlignedLabel alignTo="button">{t.serialControlClear}</AlignedLabel>
        </button>
        <button
          disabled={!connected || serialBusy}
          title={t.serialControlReset}
          type="button"
          onClick={() => setPendingAction('reset')}
        >
          <AlignedLabel alignTo="button">{t.serialControlReset}</AlignedLabel>
        </button>
        <button
          aria-label={t.serialControlStatus}
          className="serial-toolbar__refresh"
          disabled={!connected || serialBusy}
          title={t.serialControlStatus}
          type="button"
          onClick={() => void refreshStatus()}
        >
          <AppIcon name="refresh" size={13} />
        </button>
      </div>
      <div className="serial-toolbar__status" aria-live="polite">
        <span>
          {t.serialStatusDtr}: {lineValue(status.dtr)}
          {status.dtrReadback ? '' : ` (${t.serialStatusRemembered})`}
        </span>
        <span>
          {t.serialStatusRts}: {lineValue(status.rts)}
          {status.rtsReadback ? '' : ` (${t.serialStatusRemembered})`}
        </span>
        {!status.rtsManual ? <span>{t.serialStatusRtsHardware}</span> : null}
        <span>
          {t.serialStatusCts}: {lineValue(status.cts)}
        </span>
        <span>
          {t.serialStatusDsr}: {lineValue(status.dsr)}
        </span>
        <span>
          {t.serialStatusRing}: {lineValue(status.ring)}
        </span>
        <span>
          {t.serialStatusCarrier}: {lineValue(status.carrierDetect)}
        </span>
      </div>
      {error ? <div className="serial-toolbar__error">{error}</div> : null}
      <SerialTransferPanel
        connected={connected && revision !== undefined}
        revision={revision}
        onBusyChange={setTransferBusy}
        tabId={tabId}
      />
      <SerialQuickSendPanel
        revision={revision}
        connected={connected && !transferBusy && revision !== undefined}
        profileId={profileId}
        tabId={tabId}
      />
      {pendingAction ? (
        <ConfirmActionDialog
          description={pendingAction === 'reset' ? t.serialControlResetConfirm : t.serialControlClearConfirm}
          confirmLabel={pendingAction === 'reset' ? t.serialControlReset : t.serialControlClear}
          onClose={() => setPendingAction(null)}
          onConfirm={() => void confirmPendingAction()}
          title={pendingAction === 'reset' ? t.serialControlReset : t.serialControlClear}
        />
      ) : null}
    </div>
  )
}
