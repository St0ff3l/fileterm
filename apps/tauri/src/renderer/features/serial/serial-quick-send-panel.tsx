import { Input } from '../../components/common/input/input'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import { use, useEffect, useRef, useState } from 'react'
import { SerialQuickActivityContext } from './serial-quick-activity'
import { AppIcon } from '../common/app-icon'
import { SelectionControl } from '../common/selection-control'
import { localizeSerialTerminalText, t } from '../../i18n'

type SerialMacro = { name: string; value: string }

function storageKey(profileId: string) {
  return `fileterm.serial.quick-send.${profileId}`
}

function historyStorageKey(profileId: string) {
  return `fileterm.serial.quick-send-history.${profileId}`
}

function loadMacros(profileId: string): SerialMacro[] {
  try {
    const value: unknown = JSON.parse(window.localStorage.getItem(storageKey(profileId)) ?? '[]')
    if (!Array.isArray(value)) return []
    return value
      .filter(
        (item): item is SerialMacro =>
          Boolean(item) &&
          typeof item === 'object' &&
          'name' in item &&
          'value' in item &&
          typeof item.name === 'string' &&
          typeof item.value === 'string'
      )
      .slice(-20)
  } catch {
    return []
  }
}

function loadHistory(profileId: string): string[] {
  try {
    const value: unknown = JSON.parse(window.localStorage.getItem(historyStorageKey(profileId)) ?? '[]')
    if (!Array.isArray(value)) return []
    return value.filter((item): item is string => typeof item === 'string' && item.length > 0).slice(0, 30)
  } catch {
    return []
  }
}

export function SerialQuickSendPanel({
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
  const [draft, setDraft] = useState('')
  const [appendNewline, setAppendNewline] = useState(true)
  const [macroName, setMacroName] = useState('')
  const [macros, setMacros] = useState<SerialMacro[]>(() => loadMacros(profileId))
  const [history, setHistory] = useState<string[]>(() => loadHistory(profileId))
  const [loopInterval, setLoopInterval] = useState(1000)
  const [loopRevision, setLoopRevision] = useState<string>()
  const looping = revision !== undefined && loopRevision === revision
  const [message, setMessage] = useState<string | null>(null)
  const loopWriteInFlight = useRef(new Set<string>())
  const loopEpoch = useRef(0)
  const stopLoop = () => {
    loopEpoch.current += 1
    setLoopRevision(undefined)
  }
  const active = use(SerialQuickActivityContext)
  const panel = useRef<HTMLDetailsElement>(null)
  const current = useRef({ active, connected, tabId, revision })
  current.current = { active, connected, tabId, revision }

  useEffect(() => {
    setMacros(loadMacros(profileId))
    setHistory(loadHistory(profileId))
    setDraft('')
    setLoopRevision(undefined)
  }, [profileId])

  useEffect(() => {
    if (!connected || !active) {
      // A reconnect must never silently resume a macro that was running on a
      // different serial session. Require an explicit user action after the
      // port is available again.
      setLoopRevision(undefined)
    }
  }, [connected, active])

  useEffect(() => {
    const writeTerminal = window.fileterm?.writeTerminal
    if (!looping || !connected || !active || !draft.trim() || !writeTerminal) return
    let cancelled = false
    const target = JSON.stringify([tabId, revision])
    const epoch = loopEpoch.current
    const timer = window.setInterval(
      () => {
        const state = current.current
        if (
          !state.active ||
          !state.connected ||
          state.tabId !== tabId ||
          state.revision !== revision ||
          !panel.current?.open
        )
          return
        if (loopWriteInFlight.current.has(target)) return
        loopWriteInFlight.current.add(target)
        void writeTerminal(tabId, appendNewline ? `${draft}\r` : draft, undefined, revision)
          .catch((error) => {
            const state = current.current
            if (
              cancelled ||
              loopEpoch.current !== epoch ||
              !state.active ||
              !state.connected ||
              state.tabId !== tabId ||
              state.revision !== revision ||
              !panel.current?.open
            )
              return
            setMessage(localizeSerialTerminalText(String(error)))
            setLoopRevision(undefined)
          })
          .finally(() => {
            loopWriteInFlight.current.delete(target)
          })
      },
      Math.min(3_600_000, Math.max(50, loopInterval))
    )
    return () => {
      cancelled = true
      window.clearInterval(timer)
    }
  }, [active, appendNewline, connected, draft, loopInterval, looping, revision, tabId])

  const send = async (value: string) => {
    if (!connected || !window.fileterm?.writeTerminal || !value) return
    try {
      await window.fileterm.writeTerminal(tabId, appendNewline ? `${value}\r` : value, undefined, revision)
      setHistory((previous) => {
        const next = [value, ...previous.filter((item) => item !== value)].slice(0, 30)
        try {
          window.localStorage.setItem(historyStorageKey(profileId), JSON.stringify(next))
        } catch {
          // History is a convenience; sending must still succeed if storage is unavailable.
        }
        return next
      })
      setMessage(null)
    } catch (error) {
      setMessage(localizeSerialTerminalText(String(error)))
    }
  }

  const saveMacro = () => {
    const name = macroName.trim()
    const value = draft.trim()
    if (!name || !value) {
      setMessage(t.serialQuickSendSaveFailed)
      return
    }
    const next = [...macros.filter((macro) => macro.name !== name), { name, value }].slice(-20)
    setMacros(next)
    setMacroName('')
    setMessage(null)
    try {
      window.localStorage.setItem(storageKey(profileId), JSON.stringify(next))
    } catch {
      setMessage(t.serialQuickSendSaveFailed)
    }
  }

  return (
    <details
      ref={panel}
      className="serial-quick-panel"
      onToggle={(event) => {
        if (!event.currentTarget.open) stopLoop()
      }}
    >
      <summary>
        <AlignedLabel>{t.serialQuickSend}</AlignedLabel>
      </summary>
      <div className="serial-quick-panel__body">
        <div className="serial-quick-panel__compose">
          <Input
            sizeVariant="embedded"
            disabled={!connected || looping}
            placeholder={t.serialQuickSendPlaceholder}
            spellCheck={false}
            value={draft}
            onChange={(event) => setDraft(event.target.value)}
            onKeyDown={(event) => {
              if (event.key === 'Enter' && !event.nativeEvent.isComposing) {
                event.preventDefault()
                void send(draft)
              }
            }}
          />
          <button disabled={!connected || !draft || looping} type="button" onClick={() => void send(draft)}>
            <AlignedLabel alignTo="button">{t.serialQuickSendNow}</AlignedLabel>
          </button>
          <label className="serial-quick-panel__checkbox">
            <SelectionControl
              checked={appendNewline}
              disabled={looping}
              type="checkbox"
              onChange={(event) => setAppendNewline(event.target.checked)}
            />
            {t.serialQuickSendNewline}
          </label>
        </div>
        {history.length ? (
          <div className="serial-quick-panel__items">
            <span>{t.serialQuickSendHistory}:</span>
            {history.slice(0, 6).map((item) => (
              <button key={item} disabled={looping} type="button" onClick={() => setDraft(item)}>
                <AlignedLabel alignTo="button">{item}</AlignedLabel>
              </button>
            ))}
          </div>
        ) : null}
        <div className="serial-quick-panel__compose">
          <Input
            sizeVariant="embedded"
            disabled={looping}
            placeholder={t.serialQuickSendMacroName}
            value={macroName}
            onChange={(event) => setMacroName(event.target.value)}
          />
          <button disabled={!draft || !macroName || looping} type="button" onClick={saveMacro}>
            <AppIcon name="plus" size={12} />
            <AlignedLabel alignTo="button">{t.serialQuickSendSaveMacro}</AlignedLabel>
          </button>
        </div>
        {macros.length ? (
          <div className="serial-quick-panel__items">
            <span>{t.serialQuickSendMacros}:</span>
            {macros.map((macro) => (
              <button
                key={macro.name}
                disabled={!connected || looping}
                type="button"
                onClick={() => void send(macro.value)}
              >
                <AlignedLabel alignTo="button">{macro.name}</AlignedLabel>
              </button>
            ))}
          </div>
        ) : null}
        <div className="serial-quick-panel__loop">
          <label>
            {t.serialQuickSendLoopInterval}
            <Input
              sizeVariant="embedded"
              disabled={looping}
              inputMode="numeric"
              min={50}
              max={3_600_000}
              type="number"
              value={loopInterval}
              onChange={(event) => setLoopInterval(Math.min(3_600_000, Math.max(50, Number(event.target.value) || 50)))}
            />
          </label>
          {looping ? (
            <button type="button" onClick={stopLoop}>
              <AlignedLabel alignTo="button">{t.serialQuickSendLoopStop}</AlignedLabel>
            </button>
          ) : (
            <button
              disabled={!active || !connected || !draft}
              type="button"
              onClick={() => {
                if (active) setLoopRevision(revision)
              }}
            >
              <AppIcon name="play" size={12} />
              <AlignedLabel alignTo="button">{t.serialQuickSendLoopStart}</AlignedLabel>
            </button>
          )}
          <span>{t.serialQuickSendLoopHint}</span>
        </div>
        {message ? <div className="serial-quick-panel__message">{message}</div> : null}
      </div>
    </details>
  )
}
