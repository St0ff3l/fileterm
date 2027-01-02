import { Input } from '../../components/common/input/input'
import { useState } from 'react'
import { Button } from '../../components/common/button/button'
import type { CreateProfileInput, SerialPortInfo, SshConnectionDefaults, SshDeviceMode } from '@fileterm/core'
import './connection-low-resource-mode.css'
import './connection-ssh-general-section.css'
import { SegmentedControl } from '../../components/common/segmented-control/segmented-control'
import { localizeSerialTerminalText, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import { DropdownSelect } from '../common/dropdown-select'
import { SelectionControl } from '../common/selection-control'
import { StableButtonContent } from '../common/stable-button-content'
import { SvnCliInstaller } from '../svn/svn-cli-installer'
import { editSvnIdentity, type ConnectionFormSetter } from './connection-modal-utils'
import { isLowResourceSshMode, toggleLowResourceSshMode } from './connection-low-resource-mode'

export function ConnectionSshGeneralSection({
  connectionDefaults,
  form,
  isMacOs,
  isLoadingSerialPorts,
  isNetworkDevice,
  serialDevicePathPlaceholder,
  serialPortLoadError,
  serialPortOptions,
  serialPorts,
  showsNetworkDeviceVendor,
  supportsBuiltInRs485,
  supportsExtendedParity,
  refreshSerialPorts,
  setForm
}: {
  connectionDefaults: SshConnectionDefaults
  form: CreateProfileInput
  isMacOs: boolean
  isLoadingSerialPorts: boolean
  isNetworkDevice: boolean
  serialDevicePathPlaceholder: string
  serialPortLoadError: string | null
  serialPortOptions: Array<{ value: string; label: string }>
  serialPorts: SerialPortInfo[]
  showsNetworkDeviceVendor: boolean
  supportsBuiltInRs485: boolean
  supportsExtendedParity: boolean
  refreshSerialPorts(): Promise<void>
  setForm: ConnectionFormSetter
}) {
  const [showLowResourceHelp, setShowLowResourceHelp] = useState(false)
  if (form.type === 'svn') {
    return (
      <div className="ssh-grid ssh-grid-general">
        <div className="span-2 ssh-svn-url-field">
          <label>
            {t.svnRepositoryUrl}:
            <Input
              sizeVariant="embedded"
              autoComplete="off"
              placeholder="https://example.com/svn/project/trunk"
              spellCheck={false}
              value={form.remotePath}
              onChange={(event) => {
                const remotePath = event.target.value
                setForm((prev) => editSvnIdentity(prev, { remotePath }))
              }}
            />
          </label>
          <div className="ssh-field-hint">
            {t.svnRepositoryUrlHint}
            <SvnCliInstaller />
          </div>
        </div>
        <label className="span-2">
          {t.svnWorkingCopyPath}:
          <Input
            sizeVariant="embedded"
            placeholder={t.svnWorkingCopyPathHint}
            spellCheck={false}
            value={form.localPath ?? ''}
            onChange={(event) => setForm((prev) => ({ ...prev, localPath: event.target.value }))}
          />
        </label>
      </div>
    )
  }
  const lowResourceMode = isLowResourceSshMode(form, connectionDefaults)
  // The alias resolves HostName and Port from ~/.ssh/config.
  const usesSshConfigAlias = form.type === 'ssh' && form.authType === 'sshConfig'
  return (
    <div className="ssh-grid ssh-grid-general">
      {form.type === 'serial' ? (
        <>
          <label className="span-2">
            {t.devicePath}:
            <Input
              sizeVariant="embedded"
              placeholder={serialDevicePathPlaceholder}
              spellCheck={false}
              value={form.devicePath ?? ''}
              onChange={(event) =>
                setForm((prev) => ({
                  ...prev,
                  devicePath: event.target.value,
                  deviceSerialNumber: '',
                  deviceVendorId: undefined,
                  deviceProductId: undefined,
                  devicePortType: undefined
                }))
              }
            />
          </label>
          <div className="span-2 serial-port-picker">
            <DropdownSelect
              ariaLabel={t.serialPortSelect}
              disabled={isLoadingSerialPorts || serialPorts.length === 0}
              options={
                serialPortOptions.length
                  ? serialPortOptions
                  : [{ value: '', label: t.serialPortNoDevices, disabled: true }]
              }
              placeholder={t.serialPortSelect}
              value={form.devicePath ?? ''}
              onChange={(value) => {
                const selected = serialPorts.find((port) => port.portName === value)
                setForm((prev) => ({
                  ...prev,
                  devicePath: value,
                  deviceSerialNumber: selected?.serialNumber ?? '',
                  deviceVendorId: selected?.vendorId,
                  deviceProductId: selected?.productId,
                  devicePortType: selected?.portType
                }))
              }}
            />
            <button
              aria-busy={isLoadingSerialPorts}
              className="flat-button serial-port-picker__refresh"
              disabled={isLoadingSerialPorts}
              title={isLoadingSerialPorts ? t.serialPortRefreshing : t.serialPortRefresh}
              type="button"
              onClick={() => void refreshSerialPorts()}
            >
              <StableButtonContent
                busy={isLoadingSerialPorts}
                busyLabel={t.serialPortRefreshing}
                icon={<AppIcon name="refresh" size={14} />}
                label={t.serialPortRefresh}
              />
            </button>
          </div>
          {serialPortLoadError ? (
            <div className="span-2 ssh-field-hint serial-port-picker__error">
              {t.serialPortScanFailed}: {localizeSerialTerminalText(serialPortLoadError)}
            </div>
          ) : null}
          {form.deviceSerialNumber?.trim() ? (
            <div className="span-2 ssh-field-hint">{t.serialPortIdentitySaved}</div>
          ) : form.deviceVendorId !== undefined || form.deviceProductId !== undefined ? (
            <div className="span-2 ssh-field-hint">{t.serialNoSerialNumber}</div>
          ) : (
            <div className="span-2 ssh-field-hint">{t.serialPortIdentityMissing}</div>
          )}
        </>
      ) : null}
      {form.type !== 'serial' && !usesSshConfigAlias ? (
        <label className="narrow">
          {t.port}
          <Input
            sizeVariant="embedded"
            inputMode="numeric"
            value={form.port || ''}
            onChange={(event) => setForm((prev) => ({ ...prev, port: Number(event.target.value.replace(/\D/g, '')) }))}
          />
        </label>
      ) : null}
      {form.type === 'ssh' ? (
        <>
          <div className="span-2 ssh-device-mode">
            <div className="ssh-device-mode-row">
              <span>{t.sshDeviceMode}:</span>
              <SegmentedControl
                ariaLabel={t.sshDeviceMode}
                value={form.deviceMode ?? 'server'}
                options={[
                  { value: 'server', label: t.sshDeviceModeServer },
                  { value: 'network-device', label: t.sshDeviceModeNetworkDevice },
                  { value: 'auto', label: t.sshDeviceModeAuto }
                ]}
                onChange={(value) => {
                  const nextMode = value as SshDeviceMode
                  setForm((prev) => {
                    const nextIsNetworkDevice = nextMode === 'network-device'
                    return {
                      ...prev,
                      deviceMode: nextMode,
                      networkDeviceVendor: nextIsNetworkDevice
                        ? (prev.networkDeviceVendor ?? 'auto')
                        : prev.networkDeviceVendor
                    }
                  })
                }}
              />
            </div>
            {showsNetworkDeviceVendor ? (
              <label className="span-2">
                {t.networkDeviceVendor}:
                <DropdownSelect
                  value={form.networkDeviceVendor ?? 'auto'}
                  options={[
                    { value: 'auto', label: t.networkDeviceVendorAuto },
                    { value: 'generic', label: t.networkDeviceVendorGeneric },
                    { value: 'cisco', label: t.networkDeviceVendorCisco },
                    { value: 'huawei', label: t.networkDeviceVendorHuawei },
                    { value: 'h3c-comware', label: t.networkDeviceVendorH3c },
                    { value: 'custom', label: t.networkDeviceVendorCustom }
                  ]}
                  onChange={(value) =>
                    setForm((prev) => ({
                      ...prev,
                      networkDeviceVendor: value as CreateProfileInput['networkDeviceVendor']
                    }))
                  }
                />
              </label>
            ) : null}
            {form.deviceMode === 'network-device' || form.deviceMode === 'auto' ? (
              <div className="ssh-field-hint">
                {form.deviceMode === 'network-device' ? t.sshDeviceModeHint : t.sshDeviceModeAutoHint}
              </div>
            ) : null}
          </div>
          {form.type === 'ssh' && !isNetworkDevice ? (
            <div className="span-2 ssh-low-resource-mode">
              <label className="ssh-low-resource-mode__label" htmlFor="connection-low-resource-mode">
                {t.sshLowResourceModeLabel}:
              </label>
              <div className="ssh-low-resource-mode__body">
                <div className="ssh-low-resource-mode__controls">
                  <span className="command-toggle">
                    <SelectionControl
                      id="connection-low-resource-mode"
                      aria-describedby="ssh-low-resource-mode-hint"
                      checked={lowResourceMode}
                      type="checkbox"
                      onChange={() => setForm((previous) => toggleLowResourceSshMode(previous, connectionDefaults))}
                    />
                  </span>
                  <span id="ssh-low-resource-mode-hint" className="ssh-low-resource-mode__hint">
                    {t.sshLowResourceModeSummary}
                  </span>
                  <Button
                    variant="ghost"
                    size="compact"
                    className="ssh-low-resource-mode__help"
                    aria-expanded={showLowResourceHelp}
                    aria-controls="connection-low-resource-mode-details"
                    icon={<AppIcon name="info" size={13} />}
                    onClick={() => setShowLowResourceHelp((shown) => !shown)}
                  >
                    {t.description}
                  </Button>
                </div>
                <p
                  className="ssh-low-resource-mode__details"
                  id="connection-low-resource-mode-details"
                  hidden={!showLowResourceHelp}
                >
                  {t.sshLowResourceModeHint}
                </p>
              </div>
            </div>
          ) : null}
        </>
      ) : null}
      {form.type === 'ftp' || form.type === 'sftp' || (form.type === 'ssh' && !isNetworkDevice) ? (
        <div className="span-2 ssh-grid ssh-grid-default-paths">
          {form.type === 'ssh' ? (
            <div className="ssh-low-resource-mode">
              <label className="ssh-low-resource-mode__label" htmlFor="connection-follow-shell-cwd">
                {t.followShellCwd}:
              </label>
              <div className="ssh-low-resource-mode__controls">
                <SelectionControl
                  id="connection-follow-shell-cwd"
                  type="checkbox"
                  aria-describedby="connection-follow-shell-cwd-hint"
                  checked={form.followShellCwd ?? ['', '.', '/'].includes((form.remotePath ?? '').trim())}
                  onChange={(event) => {
                    const enabled = event.target.checked
                    setForm((prev) => ({ ...prev, followShellCwd: enabled }))
                  }}
                />
                <span id="connection-follow-shell-cwd-hint" className="ssh-low-resource-mode__hint">
                  {t.followShellCwdSettingHint}
                </span>
              </div>
            </div>
          ) : null}
          <label>
            {t.remotePath}:
            <Input
              sizeVariant="embedded"
              value={form.remotePath}
              disabled={
                form.type === 'ssh' && (form.followShellCwd ?? ['', '.', '/'].includes((form.remotePath ?? '').trim()))
              }
              onChange={(event) => setForm((prev) => ({ ...prev, remotePath: event.target.value }))}
            />
          </label>
          <label>
            {t.defaultLocalPath}:
            <Input
              sizeVariant="embedded"
              value={form.localPath ?? ''}
              placeholder={t.defaultLocalPathHint}
              onChange={(event) => setForm((prev) => ({ ...prev, localPath: event.target.value }))}
            />
          </label>
        </div>
      ) : null}
      {form.type === 'serial' ? (
        <div className="span-2 ssh-grid">
          <label>
            {t.baudRate}:
            <Input
              sizeVariant="embedded"
              inputMode="numeric"
              value={form.baudRate === 0 ? '' : (form.baudRate ?? 115200)}
              onChange={(event) => {
                const value = event.target.value
                if (/^\d{0,10}$/.test(value)) setForm((prev) => ({ ...prev, baudRate: Number(value) }))
              }}
            />
          </label>
          <label>
            {t.dataBits}:
            <DropdownSelect
              value={String(form.dataBits ?? 8)}
              options={[
                { value: '5', label: '5' },
                { value: '6', label: '6' },
                { value: '7', label: '7' },
                { value: '8', label: '8' }
              ]}
              onChange={(value) => setForm((prev) => ({ ...prev, dataBits: Number(value) as 5 | 6 | 7 | 8 }))}
            />
          </label>
          <label>
            {t.stopBits}:
            <DropdownSelect
              value={String(form.stopBits ?? 1)}
              options={[
                { value: '1', label: '1' },
                { value: '2', label: '2' }
              ]}
              onChange={(value) => setForm((prev) => ({ ...prev, stopBits: Number(value) as 1 | 2 }))}
            />
          </label>
          <label>
            {t.parity}:
            <DropdownSelect
              value={form.parity ?? 'none'}
              options={[
                { value: 'none', label: t.none },
                { value: 'odd', label: t.oddParity },
                { value: 'even', label: t.evenParity },
                { value: 'mark', label: t.markParity, disabled: !supportsExtendedParity },
                { value: 'space', label: t.spaceParity, disabled: !supportsExtendedParity }
              ]}
              onChange={(value) => setForm((prev) => ({ ...prev, parity: value as CreateProfileInput['parity'] }))}
            />
          </label>
          <label>
            {t.flowControl}:
            <DropdownSelect
              value={form.flowControl ?? 'none'}
              options={[
                { value: 'none', label: t.none },
                { value: 'hardware', label: t.hardwareFlowControl },
                { value: 'software', label: t.softwareFlowControl }
              ]}
              onChange={(value) =>
                setForm((prev) => ({
                  ...prev,
                  flowControl: value as CreateProfileInput['flowControl']
                }))
              }
            />
          </label>
          <label>
            {t.serialRs485Mode}:
            <DropdownSelect
              value={form.rs485Mode ?? 'none'}
              options={[
                { value: 'none', label: t.serialRs485None },
                {
                  value: 'half-duplex',
                  label: t.serialRs485HalfDuplex,
                  disabled: !supportsBuiltInRs485
                }
              ]}
              onChange={(value) =>
                setForm((prev) => ({
                  ...prev,
                  rs485Mode: value as CreateProfileInput['rs485Mode']
                }))
              }
            />
          </label>
          {form.flowControl === 'software' ? (
            <p className="ssh-field-hint span-2">{t.serialTransferSoftwareFlowControl}</p>
          ) : null}
          {form.rs485Mode === 'half-duplex' ? (
            <>
              <label className="ssh-checkbox advanced-toggle-label">
                <SelectionControl
                  checked={form.rs485RtsOnSend !== false}
                  type="checkbox"
                  onChange={(event) => setForm((prev) => ({ ...prev, rs485RtsOnSend: event.target.checked }))}
                />
                <span className="advanced-toggle-name">{t.serialRs485RtsOnSend}</span>
              </label>
              <label>
                {t.serialRs485DelayBefore}:
                <Input
                  sizeVariant="embedded"
                  inputMode="numeric"
                  min={0}
                  max={60000}
                  type="number"
                  value={form.rs485DelayRtsBeforeSendMs ?? 0}
                  onChange={(event) =>
                    setForm((prev) => ({
                      ...prev,
                      rs485DelayRtsBeforeSendMs: Math.max(0, Math.min(60000, Number(event.target.value) || 0))
                    }))
                  }
                />
              </label>
              <p className="ssh-field-hint full">{t.telnetTerminalTypeHint}</p>
              <label>
                {t.serialRs485DelayAfter}:
                <Input
                  sizeVariant="embedded"
                  inputMode="numeric"
                  min={0}
                  max={60000}
                  type="number"
                  value={form.rs485DelayRtsAfterSendMs ?? 0}
                  onChange={(event) =>
                    setForm((prev) => ({
                      ...prev,
                      rs485DelayRtsAfterSendMs: Math.max(0, Math.min(60000, Number(event.target.value) || 0))
                    }))
                  }
                />
              </label>
            </>
          ) : null}
          <p className="ssh-field-hint span-2">{t.serialParityHint}</p>
          {!supportsExtendedParity && (form.parity === 'mark' || form.parity === 'space') ? (
            <p className="ssh-field-hint span-2">
              {isMacOs ? t.serialParityMacRequirement : t.serialParityUnsupported}
            </p>
          ) : null}
          <p className="ssh-field-hint span-2">
            {isMacOs && form.rs485Mode === 'half-duplex' ? t.serialRs485MacHint : t.serialRs485Hint}
          </p>
          {form.rs485Mode === 'half-duplex' && form.flowControl === 'hardware' ? (
            <p className="ssh-field-hint span-2">{t.serialRs485FlowConflict}</p>
          ) : !supportsBuiltInRs485 && form.rs485Mode === 'half-duplex' ? (
            <p className="ssh-field-hint span-2">{t.serialRs485Unsupported}</p>
          ) : null}
        </div>
      ) : null}
    </div>
  )
}
