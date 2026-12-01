import { useState, type ReactNode } from 'react'
import type { CreateProfileInput, SshConnectionDefaults } from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { SegmentedControl } from '../../components/common/segmented-control/segmented-control'
import { AppIcon } from '../common/app-icon'
import { DropdownSelect } from '../common/dropdown-select'
import { t } from '../../i18n'
import {
  changeConnectionProtocol,
  SSH_CONFIG_CONNECTION_TYPE,
  type ConnectionFormSetter
} from './connection-modal-utils'
import './connection-protocol-section.css'

const PROTOCOL_ICON_STROKE_WIDTH = 1.3

export function ConnectionProtocolSection({
  form,
  setForm,
  connectionDefaults,
  editingType,
  onAdditionalChange,
  children
}: {
  form: CreateProfileInput
  setForm: ConnectionFormSetter
  connectionDefaults: SshConnectionDefaults
  editingType?: CreateProfileInput['type']
  onAdditionalChange(value: boolean): void
  children: ReactNode
}) {
  const [preview, setPreview] = useState<'rdp' | 'vnc' | null>(null)
  const [originalDraft, setOriginalDraft] = useState<CreateProfileInput | null>(null)
  const native = window.fileterm?.platform !== 'browser'
  const alias = form.type === 'ssh' && form.authType === 'sshConfig'
  const selected = preview ?? (alias ? SSH_CONFIG_CONNECTION_TYPE : form.type)
  const mainOptions = [
    {
      value: 'ssh',
      label: (
        <>
          <AppIcon name="shield" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} /> SSH
        </>
      )
    },
    ...(native
      ? [
          {
            value: 'rdp',
            label: (
              <>
                <AppIcon name="rdp" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} /> RDP
              </>
            )
          },
          {
            value: 'vnc',
            label: (
              <>
                <AppIcon name="vnc" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} /> VNC
              </>
            )
          }
        ]
      : []),
    {
      value: 'telnet',
      label: (
        <>
          <AppIcon name="terminal" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} /> Telnet
        </>
      )
    },
    {
      value: 'other',
      label: (
        <>
          <AppIcon name="grid" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} /> {t.connectionOtherProtocolMenu}
        </>
      )
    }
  ]
  const extraOptions = [
    { value: SSH_CONFIG_CONNECTION_TYPE, label: t.sshConfigConnectionType },
    { value: 'sftp', label: 'SFTP' },
    { value: 'ftp', label: 'FTP / FTPS' },
    { value: 'serial', label: t.serial }
  ]

  const otherProtocol = extraOptions.some((option) => option.value === selected)

  function apply(value: string, add: boolean) {
    setPreview(null)
    onAdditionalChange(add)
    const originalType = originalDraft?.authType === 'sshConfig' ? SSH_CONFIG_CONNECTION_TYPE : originalDraft?.type
    if (originalDraft && originalType === value) {
      setForm((prev) => ({ ...originalDraft, host: prev.host }))
      setOriginalDraft(null)
      return
    }
    if (editingType === form.type && originalDraft === null) setOriginalDraft(form)
    setForm((prev) => {
      const next = changeConnectionProtocol(prev, value, connectionDefaults)
      return add && prev.name ? { ...next, name: `${prev.name} · ${value.toUpperCase()}` } : next
    })
  }

  const select = (value: string) => {
    if (value === form.type && !alias) {
      setPreview(null)
      return
    }
    if (editingType && value !== editingType && (value === 'rdp' || value === 'vnc')) {
      setPreview(value)
      return
    }
    apply(value, false)
  }

  return (
    <fieldset className="ssh-fieldset connection-protocol">
      <legend>{t.connectionPortsAndCredentials}</legend>
      <div className="connection-protocol__body">
        <SegmentedControl
          className="connection-protocol-picker"
          variant="neutral"
          ariaLabel={t.connectionType}
          value={otherProtocol ? 'other' : selected}
          options={mainOptions}
          onChange={(value) => select(value === 'other' ? extraOptions[0].value : value)}
        />
        {otherProtocol && (
          <DropdownSelect
            ariaLabel={t.connectionOtherProtocols}
            value={selected}
            options={extraOptions}
            onChange={select}
          />
        )}
        {preview ? (
          <div className="connection-protocol-preview">
            <p>{t.connectionProtocolMissing.replace('{protocol}', preview.toUpperCase())}</p>
            <div className="connection-protocol-actions">
              <Button onClick={() => apply(preview, true)}>
                {t.connectionAddProtocol.replace('{protocol}', preview.toUpperCase())}
              </Button>
              <Button variant="ghost" onClick={() => apply(preview, false)}>
                {t.connectionOnlyProtocol.replace('{protocol}', preview.toUpperCase())}
              </Button>
            </div>
          </div>
        ) : (
          children
        )}
      </div>
    </fieldset>
  )
}
