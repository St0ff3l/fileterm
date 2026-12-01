import type { ReactNode } from 'react'
import type { CreateProfileInput, SshConnectionDefaults } from '@fileterm/core'
import { SegmentedControl } from '../../components/common/segmented-control/segmented-control'
import { AppIcon } from '../common/app-icon'
import { DropdownSelect } from '../common/dropdown-select'
import { t } from '../../i18n'
import {
  connectionProtocolKey,
  switchConnectionProtocolDraft,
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
  protocolDrafts,
  children
}: {
  form: CreateProfileInput
  setForm: ConnectionFormSetter
  connectionDefaults: SshConnectionDefaults
  editingType?: CreateProfileInput['type']
  protocolDrafts: Map<string, CreateProfileInput>
  children: ReactNode
}) {
  const native = window.fileterm?.platform !== 'browser'
  const selected = connectionProtocolKey(form)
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

  function select(value: string) {
    if (value !== selected) {
      setForm(switchConnectionProtocolDraft(protocolDrafts, form, value, connectionDefaults, editingType))
    }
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
        {children}
      </div>
    </fieldset>
  )
}
