import { useRef } from 'react'
import type { SshConnectionDefaults, TransferTask, UiPreferences } from '@fileterm/core'
import { t } from '../i18n'

export function useLatestRef<T>(value: T) {
  const ref = useRef(value)
  ref.current = value
  return ref
}

export type SyncedUiPreferences = Pick<
  UiPreferences,
  | 'followSystemTheme'
  | 'theme'
  | 'themeConfig'
  | 'customThemes'
  | 'locale'
  | 'connectionDefaults'
  | 'terminalZoomLocked'
  | 'uiZoomLocked'
  | 'uiZoomPercent'
  | 'uiFontScalePercent'
  | 'rememberWindowSize'
  | 'filePanelRememberRatio'
  | 'transferSidebarCollapsedByDefault'
  | 'resourceMonitoringMetrics'
  | 'resourceMonitoringMetricOrder'
  | 'overviewShowStats'
  | 'overviewShowRecent'
  | 'overviewShowAllConnections'
  | 'overviewShowQuickActions'
  | 'overviewSectionOrder'
>

type SyncedUiPatch = Partial<Omit<SyncedUiPreferences, 'connectionDefaults'>> & {
  connectionDefaults?: Partial<SshConnectionDefaults>
}

export function changedSyncedUiPreferences(before: SyncedUiPreferences, after: SyncedUiPreferences): SyncedUiPatch {
  const patch: SyncedUiPatch = {}
  for (const key of Object.keys(after) as Array<keyof SyncedUiPreferences>) {
    if (key === 'connectionDefaults') continue
    if (JSON.stringify(before[key]) !== JSON.stringify(after[key])) Object.assign(patch, { [key]: after[key] })
  }
  const connectionDefaults: Partial<SshConnectionDefaults> = {}
  for (const key of Object.keys(after.connectionDefaults) as Array<keyof SshConnectionDefaults>) {
    if (JSON.stringify(before.connectionDefaults[key]) !== JSON.stringify(after.connectionDefaults[key])) {
      Object.assign(connectionDefaults, { [key]: after.connectionDefaults[key] })
    }
  }
  if (Object.keys(connectionDefaults).length) patch.connectionDefaults = connectionDefaults
  return patch
}

export function syncedUiPreferencesFrom(preferences: UiPreferences): SyncedUiPreferences {
  return {
    followSystemTheme: preferences.followSystemTheme ?? false,
    theme: preferences.theme,
    themeConfig: preferences.themeConfig,
    customThemes: preferences.customThemes,
    locale: preferences.locale,
    connectionDefaults: { ...preferences.connectionDefaults },
    terminalZoomLocked: preferences.terminalZoomLocked,
    uiZoomLocked: preferences.uiZoomLocked,
    uiZoomPercent: preferences.uiZoomPercent,
    uiFontScalePercent: preferences.uiFontScalePercent,
    rememberWindowSize: preferences.rememberWindowSize,
    filePanelRememberRatio: preferences.filePanelRememberRatio,
    transferSidebarCollapsedByDefault: preferences.transferSidebarCollapsedByDefault,
    resourceMonitoringMetrics: [...preferences.resourceMonitoringMetrics],
    resourceMonitoringMetricOrder: [...preferences.resourceMonitoringMetricOrder],
    overviewShowStats: preferences.overviewShowStats,
    overviewShowRecent: preferences.overviewShowRecent,
    overviewShowAllConnections: preferences.overviewShowAllConnections,
    overviewShowQuickActions: preferences.overviewShowQuickActions,
    overviewSectionOrder: preferences.overviewSectionOrder
  }
}

function isUploadPermissionFailure(transfer: TransferTask) {
  if (transfer.direction !== 'upload' || !['failed', 'paused', 'interrupted'].includes(transfer.status)) {
    return false
  }

  return /permission[\s_-]*denied|access[\s_-]*denied|operation[\s_-]*not[\s_-]*permitted|not[\s_-]*permitted|authorization[\s_-]*failed|\b(?:eacces|eperm)\b|权限不足|没有权限|无权|拒绝访问/i.test(
    transfer.message ?? ''
  )
}

function isRootUploadCommandFailure(transfer: TransferTask) {
  if (transfer.direction !== 'upload' || !['failed', 'paused', 'interrupted'].includes(transfer.status)) {
    return false
  }

  return /root\s+(?:文件|上传|写入)|(?:^|\b)(?:su|sudo)\s+|密码|password/i.test(transfer.message ?? '')
}

export function uploadFailureBanner(transfer: TransferTask) {
  if (
    transfer.direction === 'upload' &&
    ['failed', 'paused', 'interrupted'].includes(transfer.status) &&
    /SFTP REMOVE backup/.test(transfer.message ?? '') &&
    /目标已更新/.test(transfer.message ?? '')
  ) {
    return transfer.message?.replace(/^command error:\s*/i, '').trim() ?? null
  }
  if (
    transfer.direction === 'upload' &&
    ['failed', 'paused', 'interrupted'].includes(transfer.status) &&
    /禁止删除模式/.test(transfer.message ?? '')
  ) {
    return `${t.uploadFailed}: ${transfer.message?.replace(/^command error:\s*/i, '').trim()}`
  }
  if (isUploadPermissionFailure(transfer)) {
    const detail = transfer.message?.replace(/^command error:\s*/i, '').trim()
    return detail ? `${t.uploadPermissionDenied} ${detail}` : t.uploadPermissionDenied
  }
  if (isRootUploadCommandFailure(transfer)) {
    const detail = transfer.message?.replace(/^command error:\s*/i, '').trim()
    return detail ? `${t.uploadFailed}: ${detail}` : t.uploadFailed
  }
  return null
}

export type { SshConnectionDefaults }
