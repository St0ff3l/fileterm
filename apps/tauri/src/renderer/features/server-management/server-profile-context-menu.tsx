import { useRef, useState } from 'react'
import { isDesktopOnlySession, type ConnectionProfile, type SessionSnapshot, type WorkspaceTab } from '@fileterm/core'
import { ConfirmActionDialog } from '../../components/common/confirm-action-dialog/confirm-action-dialog'
import { connectionProfileSummary } from '../../app/connection-profile-summary'
import { formatMessage, t } from '../../i18n'
import { ContextMenu, type ContextMenuEntry } from '../common/context-menu'
import { statusForProfile } from './server-profile-status'

export function ServerProfileContextMenu({
  pendingDeleteProfile,
  position,
  profile,
  sessions,
  workspaceTabs,
  onActivateSession,
  onCloseDelete,
  onCloseMenu,
  onConnectProfile,
  onDeleteConnection,
  onDisconnectSession,
  onEditConnection,
  onRequestDelete
}: {
  pendingDeleteProfile: ConnectionProfile | null
  position: { x: number; y: number } | null
  profile: ConnectionProfile | null
  sessions: Record<string, SessionSnapshot>
  workspaceTabs: WorkspaceTab[]
  onActivateSession(tabId: string): void
  onCloseDelete(): void
  onCloseMenu(): void
  onConnectProfile(profileId: string): void
  onDeleteConnection(profileId: string): Promise<boolean> | boolean | void
  onDisconnectSession(tabId: string): void | Promise<void>
  onEditConnection(profile: ConnectionProfile): void
  onRequestDelete(profile: ConnectionProfile): void
}) {
  const [isDeleting, setIsDeleting] = useState(false)
  const [deleteError, setDeleteError] = useState<string | null>(null)
  const deleteInFlightRef = useRef(false)
  const status = profile ? statusForProfile(profile.id, workspaceTabs, sessions) : null
  const sessionTab = status?.tab ?? null
  const sessionConnected = Boolean(sessionTab && sessions[sessionTab.id]?.connected)
  const desktopProtocol = isDesktopOnlySession(profile?.type)

  const items: ContextMenuEntry[] = profile
    ? [
        sessionConnected && sessionTab
          ? { label: t.disconnect, action: () => void onDisconnectSession(sessionTab.id) }
          : {
              label: status?.status === 'connecting' ? t.serverDashboardConnecting : t.connect,
              disabled: status?.status === 'connecting',
              action: () => onConnectProfile(profile.id)
            },
        {
          label:
            profile.type === 'svn'
              ? t.svnRepository
              : desktopProtocol
                ? t.serverInspectorDesktop
                : t.serverInspectorTerminal,
          disabled: !desktopProtocol && (!sessionConnected || !sessionTab),
          action: () => {
            if (sessionTab && (sessionConnected || (desktopProtocol && status?.status === 'connecting'))) {
              onActivateSession(sessionTab.id)
            } else if (desktopProtocol) {
              onConnectProfile(profile.id)
            }
          }
        },
        { separator: true },
        { label: t.edit, action: () => onEditConnection(profile) },
        {
          label: t.serverTopologyCopyAddress,
          action: () => void navigator.clipboard?.writeText(connectionProfileSummary(profile))
        },
        { separator: true },
        { label: t.deleteConnection, danger: true, action: () => onRequestDelete(profile) }
      ]
    : []

  const confirmDelete = () => {
    if (!pendingDeleteProfile || deleteInFlightRef.current) return
    const target = pendingDeleteProfile
    deleteInFlightRef.current = true
    setIsDeleting(true)
    setDeleteError(null)
    void Promise.resolve()
      .then(() => onDeleteConnection(target.id))
      .then((result) => {
        if (result !== false) onCloseDelete()
      })
      .catch((error: unknown) => setDeleteError(error instanceof Error ? error.message : String(error)))
      .finally(() => {
        deleteInFlightRef.current = false
        setIsDeleting(false)
      })
  }

  return (
    <>
      {profile && position ? (
        <ContextMenu autoFocus={false} items={items} onClose={onCloseMenu} position={position} />
      ) : null}
      {pendingDeleteProfile ? (
        <ConfirmActionDialog
          confirmLabel={t.deleteConnection}
          description={formatMessage(t.deleteConnectionConfirm, { name: pendingDeleteProfile.name })}
          errorMessage={deleteError}
          isSubmitting={isDeleting}
          onClose={() => {
            if (deleteInFlightRef.current) return
            setDeleteError(null)
            onCloseDelete()
          }}
          onConfirm={confirmDelete}
          title={t.deleteConnection}
        />
      ) : null}
    </>
  )
}
