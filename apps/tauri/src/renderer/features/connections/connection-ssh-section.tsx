import type { ConnectionFormMode, CreateProfileInput, SerialPortInfo, SshConnectionDefaults } from '@fileterm/core'
import { ConnectionIdentitySection, ConnectionNoteField } from './connection-identity-section'
import { ConnectionProtocolSection } from './connection-protocol-section'
import { ConnectionDesktopSection } from './connection-desktop-section'
import { ConnectionSshAuthSection } from './connection-ssh-auth-section'
import { ConnectionSshGeneralSection } from './connection-ssh-general-section'
import type { ConnectionFormSetter } from './connection-modal-utils'

export function ConnectionSshSection({
  connectionDefaults,
  form,
  groupOptions,
  tagSuggestions = [],
  hasSavedPassword,
  hasSavedOtpSecret,
  hasSavedSuPassword,
  hasSavedSudoPassword,
  isMacOs,
  isLoadingSerialPorts,
  isNetworkDevice,
  mode,
  editingType,
  onAdditionalChange,
  onClearHostFingerprint,
  refreshSerialPorts,
  serialDevicePathPlaceholder,
  serialPortLoadError,
  serialPortOptions,
  serialPorts,
  setForm,
  showsNetworkDeviceVendor,
  supportsBuiltInRs485,
  supportsExtendedParity
}: {
  connectionDefaults: SshConnectionDefaults
  form: CreateProfileInput
  groupOptions: string[]
  tagSuggestions?: string[]
  hasSavedPassword: boolean
  hasSavedOtpSecret: boolean
  hasSavedSuPassword: boolean
  hasSavedSudoPassword: boolean
  isMacOs: boolean
  isLoadingSerialPorts: boolean
  isNetworkDevice: boolean
  mode: ConnectionFormMode
  editingType?: CreateProfileInput['type']
  onAdditionalChange(value: boolean): void
  onClearHostFingerprint?(): void
  refreshSerialPorts(): Promise<void>
  serialDevicePathPlaceholder: string
  serialPortLoadError: string | null
  serialPortOptions: Array<{ value: string; label: string }>
  serialPorts: SerialPortInfo[]
  setForm: ConnectionFormSetter
  showsNetworkDeviceVendor: boolean
  supportsBuiltInRs485: boolean
  supportsExtendedParity: boolean
}) {
  return (
    <div className="ssh-form-page">
      <ConnectionIdentitySection
        form={form}
        groupOptions={groupOptions}
        tagSuggestions={tagSuggestions}
        setForm={setForm}
      />
      <ConnectionProtocolSection
        form={form}
        setForm={setForm}
        connectionDefaults={connectionDefaults}
        editingType={editingType}
        onAdditionalChange={onAdditionalChange}
      >
        <ConnectionSshGeneralSection
          connectionDefaults={connectionDefaults}
          form={form}
          isMacOs={isMacOs}
          isLoadingSerialPorts={isLoadingSerialPorts}
          isNetworkDevice={isNetworkDevice}
          serialDevicePathPlaceholder={serialDevicePathPlaceholder}
          serialPortLoadError={serialPortLoadError}
          serialPortOptions={serialPortOptions}
          serialPorts={serialPorts}
          showsNetworkDeviceVendor={showsNetworkDeviceVendor}
          supportsBuiltInRs485={supportsBuiltInRs485}
          supportsExtendedParity={supportsExtendedParity}
          refreshSerialPorts={refreshSerialPorts}
          setForm={setForm}
        />
        {form.type === 'rdp' || form.type === 'vnc' ? (
          <ConnectionDesktopSection form={form} setForm={setForm} hasSavedPassword={Boolean(hasSavedPassword)} />
        ) : (
          <ConnectionSshAuthSection
            connectionDefaults={connectionDefaults}
            form={form}
            hasSavedPassword={hasSavedPassword}
            hasSavedOtpSecret={hasSavedOtpSecret}
            hasSavedSuPassword={hasSavedSuPassword}
            hasSavedSudoPassword={hasSavedSudoPassword}
            isNetworkDevice={isNetworkDevice}
            mode={mode}
            onClearHostFingerprint={onClearHostFingerprint}
            setForm={setForm}
          />
        )}
      </ConnectionProtocolSection>
      <ConnectionNoteField form={form} setForm={setForm} />
    </div>
  )
}
