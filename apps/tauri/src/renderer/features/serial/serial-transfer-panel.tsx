import { Input } from '../../components/common/input/input'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { use, useEffect, useRef, useState } from 'react'
import { SerialQuickActivityContext } from './serial-quick-activity'
import { matchesSerialTransferScope } from './serial-transfer-scope'
import type { SerialTransferMode, SerialTransferProgress } from '@fileterm/core'
import { formatMessage, localizeSerialTerminalText, t } from '../../i18n'
import { SelectionControl } from '../common/selection-control'
import { StableButtonLabel } from '../common/stable-button-content'

const MODES: SerialTransferMode[] = ['raw', 'xmodem', 'ymodem', 'zmodem', 'kermit']

function modeLabel(mode: SerialTransferMode) {
  if (mode === 'raw') return t.serialTransferRaw
  if (mode === 'xmodem') return t.serialTransferXmodem
  if (mode === 'ymodem') return t.serialTransferYmodem
  if (mode === 'zmodem') return t.serialTransferZmodem
  return t.serialTransferKermit
}

function progressStatusLabel(status: SerialTransferProgress['status']) {
  if (status === 'running') return t.serialTransferProgressRunning
  if (status === 'completed') return t.serialTransferProgressCompleted
  if (status === 'failed') return t.serialTransferProgressFailed
  return t.serialTransferProgressCanceled
}

export function SerialTransferPanel({
  tabId,
  revision,
  connected,
  onBusyChange
}: {
  tabId: string
  revision?: string
  connected: boolean
  onBusyChange?: (busy: boolean) => void
}) {
  const [mode, setMode] = useState<SerialTransferMode>('ymodem')
  const [receiveDirectory, setReceiveDirectory] = useState('')
  const [receiveName, setReceiveName] = useState(t.serialTransferNamePlaceholder)
  const [preserveXmodemPadding, setPreserveXmodemPadding] = useState(true)
  const [busy, setBusy] = useState(false)
  const [cancelRequested, setCancelRequested] = useState(false)
  const [message, setMessage] = useState<string | null>(null)
  const [progress, setProgress] = useState<SerialTransferProgress | null>(null)
  const active = use(SerialQuickActivityContext)
  const panel = useRef<HTMLDetailsElement>(null)
  const pickerPending = useRef(false)
  const pickerEpoch = useRef(0)
  const operationEpoch = useRef(0)
  const current = useRef({ active, connected, tabId, revision, mode, busy })
  current.current = { active, connected, tabId, revision, mode, busy }

  useEffect(() => {
    if (!active || !connected) pickerEpoch.current += 1
  }, [active, connected])

  useEffect(() => {
    operationEpoch.current += 1
    setBusy(false)
    setCancelRequested(false)
    setProgress(null)
    setMessage(null)
    return () => {
      pickerEpoch.current += 1
      operationEpoch.current += 1
    }
  }, [tabId, revision])

  const validPicker = (epoch: number, target: { tabId: string; revision?: string; mode: SerialTransferMode }) => {
    const state = current.current
    return (
      epoch === pickerEpoch.current &&
      state.active &&
      state.connected &&
      !state.busy &&
      panel.current?.open &&
      state.tabId === target.tabId &&
      state.revision === target.revision &&
      state.mode === target.mode
    )
  }

  const currentOperation = (operation: number, targetTab: string, targetRevision?: string) =>
    operation === operationEpoch.current &&
    current.current.tabId === targetTab &&
    current.current.revision === targetRevision

  useEffect(() => {
    onBusyChange?.(busy)
  }, [busy, onBusyChange])

  useEffect(() => {
    if (!window.fileterm?.onSerialTransferProgress) return
    return window.fileterm.onSerialTransferProgress((nextProgress) => {
      if (matchesSerialTransferScope(nextProgress, current.current.tabId, current.current.revision)) {
        setProgress(nextProgress)
      }
    })
  }, [tabId])

  const runSend = async () => {
    if (!active || !connected || !revision || busy || pickerPending.current || !panel.current?.open) return
    pickerPending.current = true
    const epoch = ++pickerEpoch.current
    const target = { tabId, revision, mode }
    let paths: string[] | undefined
    try {
      paths = await window.fileterm?.selectLocalFiles()
    } catch (error) {
      if (validPicker(epoch, target))
        setMessage(`${t.serialTransferFailed}${localizeSerialTerminalText(String(error))}`)
      return
    } finally {
      pickerPending.current = false
    }
    const path = paths?.[0]
    if (!validPicker(epoch, target) || !path || !window.fileterm?.serialTransfer) return
    const operation = ++operationEpoch.current
    setBusy(true)
    setCancelRequested(false)
    setMessage(null)
    setProgress(null)
    try {
      const result = await window.fileterm.serialTransfer(
        tabId,
        'send',
        mode,
        path,
        undefined,
        mode === 'xmodem' || mode === 'raw' ? undefined : paths,
        undefined,
        revision
      )
      if (currentOperation(operation, tabId, revision))
        setMessage(formatMessage(t.serialTransferCompleted, { bytes: result.bytesTransferred }))
    } catch (error) {
      if (currentOperation(operation, tabId, revision))
        setMessage(`${t.serialTransferFailed}${localizeSerialTerminalText(String(error))}`)
    } finally {
      if (currentOperation(operation, tabId, revision)) {
        setBusy(false)
        setCancelRequested(false)
      }
    }
  }

  const chooseReceiveDirectory = async () => {
    if (!active || !connected || !revision || busy || pickerPending.current || !panel.current?.open) return
    pickerPending.current = true
    const epoch = ++pickerEpoch.current
    const target = { tabId, revision, mode }
    try {
      const path = await window.fileterm?.selectLocalDirectory(receiveDirectory || undefined)
      if (path && validPicker(epoch, target)) setReceiveDirectory(path)
    } catch (error) {
      if (validPicker(epoch, target))
        setMessage(`${t.serialTransferFailed}${localizeSerialTerminalText(String(error))}`)
    } finally {
      pickerPending.current = false
    }
  }

  const runReceive = async () => {
    if (!active || !connected || !revision || busy || !panel.current?.open) return
    if (!receiveDirectory) {
      setMessage(t.serialTransferDirectoryMissing)
      return
    }
    if (!window.fileterm?.serialTransfer) return
    const operation = ++operationEpoch.current
    setBusy(true)
    setCancelRequested(false)
    setMessage(null)
    setProgress(null)
    try {
      const result = await window.fileterm.serialTransfer(
        tabId,
        'receive',
        mode,
        receiveDirectory,
        mode === 'ymodem' || mode === 'zmodem' || mode === 'kermit' ? undefined : receiveName,
        undefined,
        mode === 'xmodem' ? preserveXmodemPadding : undefined,
        revision
      )
      if (currentOperation(operation, tabId, revision))
        setMessage(formatMessage(t.serialTransferCompleted, { bytes: result.bytesTransferred }))
    } catch (error) {
      if (currentOperation(operation, tabId, revision))
        setMessage(`${t.serialTransferFailed}${localizeSerialTerminalText(String(error))}`)
    } finally {
      if (currentOperation(operation, tabId, revision)) {
        setBusy(false)
        setCancelRequested(false)
      }
    }
  }

  const cancelTransfer = async () => {
    if (!window.fileterm?.serialTransferCancel || !revision) return
    const operation = operationEpoch.current
    setCancelRequested(true)
    try {
      await window.fileterm.serialTransferCancel(tabId, revision)
    } catch (error) {
      if (currentOperation(operation, tabId, revision)) {
        setCancelRequested(false)
        setMessage(`${t.serialTransferFailed}${localizeSerialTerminalText(String(error))}`)
      }
    }
  }

  return (
    <details
      ref={panel}
      className="serial-transfer-panel"
      onToggle={(event) => {
        if (!event.currentTarget.open) pickerEpoch.current += 1
      }}
    >
      <summary>
        <AlignedLabel>{t.serialTransfer}</AlignedLabel>
      </summary>
      <div className="serial-transfer-panel__body">
        <div className="serial-transfer-panel__modes" role="group" aria-label={t.serialTransfer}>
          {MODES.map((nextMode) => (
            <button
              aria-pressed={mode === nextMode}
              className={mode === nextMode ? 'is-active' : undefined}
              disabled={!connected || busy}
              key={nextMode}
              type="button"
              onClick={() => setMode(nextMode)}
            >
              <AlignedLabel alignTo="button">{modeLabel(nextMode)}</AlignedLabel>
            </button>
          ))}
        </div>
        <div className="serial-transfer-panel__row">
          <button disabled={!connected || busy} type="button" onClick={() => void runSend()}>
            <AlignedLabel alignTo="button">{t.serialTransferSend}</AlignedLabel>
          </button>
          <button disabled={busy} type="button" onClick={() => void chooseReceiveDirectory()}>
            <AlignedLabel alignTo="button">{t.serialTransferChooseDirectory}</AlignedLabel>
          </button>
          {mode === 'ymodem' || mode === 'zmodem' || mode === 'kermit' ? (
            <span className="serial-transfer-panel__sender-name-hint">
              {mode === 'ymodem'
                ? t.serialTransferYmodemBatchHint
                : mode === 'zmodem'
                  ? t.serialTransferZmodemBatchHint
                  : t.serialTransferKermitBatchHint}
            </span>
          ) : (
            <label>
              {t.serialTransferName}
              <Input
                sizeVariant="embedded"
                disabled={busy}
                placeholder={t.serialTransferNamePlaceholder}
                spellCheck={false}
                value={receiveName}
                onChange={(event) => setReceiveName(event.target.value)}
              />
            </label>
          )}
          <button disabled={!connected || busy} type="button" onClick={() => void runReceive()}>
            <AlignedLabel alignTo="button">{t.serialTransferReceive}</AlignedLabel>
          </button>
          <span aria-hidden={!busy} className={`serial-transfer-panel__cancel-slot${busy ? ' is-visible' : ''}`}>
            <button
              aria-busy={cancelRequested}
              disabled={!busy || cancelRequested}
              tabIndex={busy ? undefined : -1}
              type="button"
              onClick={() => void cancelTransfer()}
            >
              <StableButtonLabel
                busy={cancelRequested}
                busyLabel={t.serialTransferCanceling}
                label={t.serialTransferCancel}
              />
            </button>
          </span>
        </div>
        {receiveDirectory ? <div className="serial-transfer-panel__path">{receiveDirectory}</div> : null}
        <div className="serial-transfer-panel__hint">{t.serialTransferHint}</div>
        {mode === 'xmodem' ? (
          <>
            <div className="serial-transfer-panel__warning">{t.serialTransferXmodemWarning}</div>
            <label className="serial-transfer-panel__option">
              <SelectionControl
                checked={preserveXmodemPadding}
                disabled={busy}
                type="checkbox"
                onChange={(event) => setPreserveXmodemPadding(event.target.checked)}
              />
              {t.serialTransferXmodemPreservePadding}
            </label>
          </>
        ) : null}
        {progress ? (
          <div className="serial-transfer-panel__progress" aria-live="polite">
            <div className="serial-transfer-panel__progress-meta">
              <span>{progressStatusLabel(progress.status)}</span>
              <span>
                {progress.bytesTransferred} / {progress.totalBytes ?? '?'} B
                {progress.speedBytesPerSecond ? ` · ${progress.speedBytesPerSecond} B/s` : ''}
              </span>
            </div>
            {progress.totalBytes ? (
              <progress max={progress.totalBytes} value={Math.min(progress.totalBytes, progress.bytesTransferred)} />
            ) : null}
            {progress.block !== undefined ? (
              <div className="serial-transfer-panel__progress-block">
                {formatMessage(t.serialTransferProgressBlock, { block: progress.block })}
              </div>
            ) : null}
            {progress.message ? (
              <div className="serial-transfer-panel__message">{localizeSerialTerminalText(progress.message)}</div>
            ) : null}
          </div>
        ) : null}
        {message ? (
          <div className="serial-transfer-panel__message" role="status">
            {message}
          </div>
        ) : null}
      </div>
    </details>
  )
}
