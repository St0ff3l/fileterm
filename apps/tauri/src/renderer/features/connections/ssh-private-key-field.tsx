import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import type { SshKeyImportSource } from '@fileterm/core'
import { useEffect, useRef, useState } from 'react'
import { useSshKeyLibrary } from '../../hooks/use-ssh-key-library'
import { DropdownSelect } from '../common/dropdown-select'
import { StableButtonLabel } from '../common/stable-button-content'
import { SshKeyNoteDialog } from '../ssh-keys/ssh-key-note-dialog'
import { formatMessage, t } from '../../i18n'

export function SshPrivateKeyField({
  privateKeyId,
  privateKeyPath,
  onChange
}: {
  privateKeyId?: string
  privateKeyPath?: string
  onChange(privateKeyId: string): void
}) {
  const { keys, error, clearError, selectKeyFile, importKey } = useSshKeyLibrary()
  const mounted = useRef(false)
  useEffect(() => {
    mounted.current = true
    return () => {
      mounted.current = false
    }
  }, [])
  const [busy, setBusy] = useState(false)
  const [notice, setNotice] = useState<string | null>(null)
  const [pendingImport, setPendingImport] = useState<{ sourcePath?: string } | null>(null)

  const selectKey = (privateKeyId: string) => {
    setNotice(null)
    onChange(privateKeyId)
  }

  const requestImport = (sourcePath?: string) => {
    clearError()
    setNotice(null)
    setPendingImport({ sourcePath })
  }

  const importNewKey = async (note: string, source: SshKeyImportSource) => {
    setBusy(true)
    setNotice(null)
    try {
      const result = await importKey(note, source)
      if (!mounted.current) return
      if (result) {
        onChange(result.key.id)
        setNotice(
          result.duplicate
            ? formatMessage(t.privateKeyStatusExisting, { name: result.key.name })
            : formatMessage(t.privateKeyStatusImported, { name: result.key.name })
        )
      }
      setPendingImport(null)
    } catch {
      // useSshKeyLibrary 已将可展示错误写入 error 状态。
    } finally {
      if (mounted.current) setBusy(false)
    }
  }

  return (
    <div className="span-2 ssh-form-field ssh-private-key-field">
      <div className="ssh-form-field__header">
        <label htmlFor="connection-private-key">{t.privateKey}:</label>
      </div>
      <div className="ssh-private-key-controls">
        <DropdownSelect
          id="connection-private-key"
          value={privateKeyId ?? ''}
          options={[
            { value: '', label: t.privateKeyChooseImported },
            ...keys.map((key) => ({
              value: key.id,
              label: `${key.note ? `${key.note} · ${key.name}` : key.name} · ${shortFingerprint(key.fingerprint)}`
            }))
          ]}
          onChange={(value) => selectKey(value)}
        />
        <button
          aria-busy={busy}
          className="primary-button ssh-private-key-action-button"
          disabled={busy}
          onClick={() => requestImport()}
          type="button"
        >
          <StableButtonLabel busy={busy} busyLabel={t.privateKeyImporting} label={t.privateKeyImportNew} />
        </button>
      </div>
      {privateKeyPath && !privateKeyId ? (
        <InlineNotice tone="neutral" className="ssh-private-key-legacy">
          <span>
            {t.privateKeyLegacyPath}
            {privateKeyPath}
          </span>
          <button
            className="flat-button ssh-private-key-action-button"
            disabled={busy}
            onClick={() => requestImport(privateKeyPath)}
            type="button"
          >
            <AlignedLabel alignTo="button">{t.privateKeyImportToManager}</AlignedLabel>
          </button>
        </InlineNotice>
      ) : null}
      {notice ? <div className="ssh-private-key-notice">{notice}</div> : null}
      {error && !pendingImport ? (
        <InlineNotice tone="error" className="modal-error">
          {error}
        </InlineNotice>
      ) : null}
      {pendingImport ? (
        <SshKeyNoteDialog
          errorMessage={error}
          initialSourcePath={pendingImport.sourcePath}
          isSubmitting={busy}
          mode="import"
          onClose={() => {
            if (!busy) setPendingImport(null)
          }}
          onSelectFile={selectKeyFile}
          onSubmit={(note, source) => void importNewKey(note, source)}
        />
      ) : null}
    </div>
  )
}

function shortFingerprint(fingerprint: string) {
  return fingerprint.length > 22 ? `${fingerprint.slice(0, 12)}…${fingerprint.slice(-8)}` : fingerprint
}
