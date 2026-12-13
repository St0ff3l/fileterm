import type {
  ConnectionFormMode,
  ConnectionProfile,
  CreateProfileInput,
  ResourceMonitoringMetric,
  SshConnectionDefaults
} from '@fileterm/core'
import type { FormEvent } from 'react'
import { ConnectionModal } from './connection-modal'

export function ConnectionFormHost({
  editingProfileId,
  errorMessage,
  form,
  defaultTransferSidebarCollapsedByDefault,
  connectionDefaults,
  fallbackResourceMonitoringMetrics,
  fallbackResourceMonitoringMetricOrder,
  groupOptions,
  isSubmitting,
  mode,
  profiles,
  setForm,
  standalone,
  onClearHostFingerprint,
  onClose,
  onTestConnection,
  onSubmit
}: {
  editingProfileId: string | null
  errorMessage: string | null
  form: CreateProfileInput
  defaultTransferSidebarCollapsedByDefault: boolean
  connectionDefaults: SshConnectionDefaults
  fallbackResourceMonitoringMetrics?: ResourceMonitoringMetric[]
  fallbackResourceMonitoringMetricOrder?: ResourceMonitoringMetric[]
  groupOptions: string[]
  isSubmitting?: boolean
  mode: ConnectionFormMode
  profiles: ConnectionProfile[]
  setForm(updater: CreateProfileInput | ((current: CreateProfileInput) => CreateProfileInput)): void
  standalone?: boolean
  onClearHostFingerprint(profile: ConnectionProfile): void
  onClose(): void
  onTestConnection(omitSaved?: boolean): Promise<boolean>
  onSubmit(event: FormEvent<HTMLFormElement>, createAdditional?: boolean): void | Promise<boolean | void>
}) {
  const editingProfile = editingProfileId ? (profiles.find((profile) => profile.id === editingProfileId) ?? null) : null

  const clearHostFingerprint = () => {
    if (!editingProfile) {
      return
    }
    onClearHostFingerprint(editingProfile)
    setForm((prev) => ({ ...prev, trustedHostFingerprint: '' }))
  }

  return (
    <ConnectionModal
      errorMessage={errorMessage}
      connectionDefaults={connectionDefaults}
      fallbackResourceMonitoringMetrics={fallbackResourceMonitoringMetrics}
      fallbackResourceMonitoringMetricOrder={fallbackResourceMonitoringMetricOrder}
      groupOptions={groupOptions}
      isSubmitting={isSubmitting}
      mode={mode}
      form={form}
      defaultTransferSidebarCollapsedByDefault={defaultTransferSidebarCollapsedByDefault}
      hasSavedPassword={editingProfile?.hasSavedPassword === true}
      hasSavedOtpSecret={editingProfile?.hasSavedOtpSecret === true}
      hasSavedSudoPassword={editingProfile?.hasSavedSudoPassword === true}
      hasSavedSuPassword={editingProfile?.hasSavedSuPassword === true}
      profiles={profiles}
      editingProfileId={editingProfileId}
      setForm={setForm}
      onClearHostFingerprint={clearHostFingerprint}
      standalone={standalone}
      onTestConnection={onTestConnection}
      onSubmit={onSubmit}
      onClose={onClose}
    />
  )
}
