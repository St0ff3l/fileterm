import type { SerialTransferProgress } from '@fileterm/core'

export function matchesSerialTransferScope(progress: SerialTransferProgress, tabId: string, revision?: string) {
  return progress.tabId === tabId && (progress.sessionRevision === undefined || progress.sessionRevision === revision)
}
