import type { WorkspaceTab } from '@fileterm/core'
import { t } from '../../i18n'
import { ContextMenu } from '../common/context-menu'

export function TabContextMenu({
  canConnectAll,
  canReopen,
  canCloseAll,
  canCloseCurrent,
  canCloseOthers,
  canSaveSessionLog,
  isSessionTab,
  onAction,
  onClose,
  position,
  tabStatus
}: {
  canConnectAll: boolean
  canReopen: boolean
  canCloseAll: boolean
  canCloseCurrent: boolean
  canCloseOthers: boolean
  canSaveSessionLog: boolean
  isSessionTab: boolean
  onAction(
    action:
      | 'copy'
      | 'clone'
      | 'connect'
      | 'connectAll'
      | 'disconnect'
      | 'saveSessionLog'
      | 'close'
      | 'closeOthers'
      | 'closeAll'
  ): void
  onClose(): void
  position: { x: number; y: number }
  tabStatus: WorkspaceTab['status'] | null
}) {
  const canDisconnect = isSessionTab && tabStatus === 'connected'
  const canConnect = canReopen && (tabStatus === 'idle' || tabStatus === 'error' || tabStatus === 'closed')

  return (
    <ContextMenu
      className="tab-context-menu"
      items={[
        { label: t.copyTab, action: () => onAction('copy') },
        { label: t.cloneTab, disabled: !canReopen, action: () => onAction('clone') },
        { separator: true },
        { label: t.connect, disabled: !canConnect, action: () => onAction('connect') },
        { label: t.connectAll, disabled: !isSessionTab || !canConnectAll, action: () => onAction('connectAll') },
        { separator: true },
        { label: t.disconnect, disabled: !canDisconnect, action: () => onAction('disconnect') },
        { separator: true },
        { label: t.saveSessionLog, disabled: !canSaveSessionLog, action: () => onAction('saveSessionLog') },
        { separator: true },
        { label: t.closeTab, disabled: !canCloseCurrent, action: () => onAction('close') },
        { separator: true },
        { label: t.closeOthers, disabled: !canCloseOthers, action: () => onAction('closeOthers') },
        { label: t.closeAll, disabled: !canCloseAll, action: () => onAction('closeAll') }
      ]}
      onClose={onClose}
      position={position}
    />
  )
}
