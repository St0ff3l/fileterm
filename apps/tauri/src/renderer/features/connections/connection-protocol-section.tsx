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
      label: 'SSH',
      icon: <AppIcon name="shield" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} />
    },
    ...(native
      ? [
          {
            value: 'rdp',
            label: 'RDP',
            icon: <AppIcon name="rdp" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} />
          },
          {
            value: 'vnc',
            label: 'VNC',
            icon: <AppIcon name="vnc" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} />
          }
        ]
      : []),
    {
      value: 'telnet',
      label: 'Telnet',
      icon: <AppIcon name="terminal" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} />
    },
    {
      value: 'other',
      label: t.connectionOtherProtocolMenu,
      icon: <AppIcon name="grid" size={14} strokeWidth={PROTOCOL_ICON_STROKE_WIDTH} />
    }
  ]
  const extraOptions = [
    { value: SSH_CONFIG_CONNECTION_TYPE, label: t.sshConfigConnectionType },
    { value: 'sftp', label: 'SFTP' },
    { value: 'ftp', label: 'FTP / FTPS' },
    ...(native ? [{ value: 'svn', label: t.svnRepositoryConnection }] : []),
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
          fullWidth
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
