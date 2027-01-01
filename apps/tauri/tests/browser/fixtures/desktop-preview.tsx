import React from 'react'
import { InlineNotice } from '../../../src/renderer/components/common/inline-notice/inline-notice'
import { MaterialIcon } from '../../../src/renderer/components/common/material-icon/material-icon'
import { localizeRemoteDesktopErrorText, t } from '../../../src/renderer/i18n'
import { RemoteDesktopToolbar } from '../../../src/renderer/features/workspace/remote-desktop-toolbar'
import '../../../src/renderer/features/workspace/remote-desktop-workspace.css'

export function DesktopPreview({ id }) {
  const busy = id.endsWith('reconnecting')
  const vnc = id.startsWith('desktop-vnc')
  const folders = id.includes('folders')
  const counters = React.useRef({ generation: 1, frames: 0, bytes: 0, readMs: null, drawMs: null })
  const textTrigger = React.useRef(null)
  const screenshot = id.includes('screenshot')
  const display = id.endsWith('-status-display')
  const stats = id.includes('stats')
  const audio = id.includes('audio')
  const retry = id.endsWith('-status-retry')
  const state = display || retry || id.endsWith('-status-stats') ? 'disconnected' : id.split('-status-')[1]
  const connected = !state || state === 'waiting'
  const failed = state === 'refused' || state === 'certificate'
  const status = connected ? 'connected' : failed ? 'error' : state
  const summary =
    state === 'refused' ? 'Remote desktop connect failed: Connection refused' : 'RDP certificate was not trusted'
  const panel = display
    ? 'display'
    : state
      ? null
      : screenshot
        ? 'screenshot'
        : folders
          ? 'folders'
          : busy
            ? null
            : 'clipboard'
  const [open, setOpen] = React.useState(
    id.includes('settings') ? 'controls' : audio ? 'audio' : stats ? 'stats' : panel
  )
  return (
    <div
      className="remote-desktop"
      style={{
        width: 1060,
        height: display ? 680 : 340,
        flex: 'none',
        background: state ? undefined : 'var(--surface-canvas)'
      }}
    >
      <RemoteDesktopToolbar
        {...({
          tab: {
            id: 'terminal-demo',
            profileId: 'id0',
            title: 'Demo',
            sessionType: vnc ? 'vnc' : 'rdp',
            status
          },
          session: { connected, rdpStandardSecurity: id.endsWith('-standard') },
          active: true,
          ready: !busy && !state,
          busyActions: new Set(
            busy
              ? ['connection']
              : id.includes('clipboard-')
                ? [id.slice('desktop-rdp-'.length)]
                : id.endsWith('busy')
                  ? [screenshot ? 'screenshot' : 'shared-folders']
                  : []
          ),
          readOnly: id.endsWith('readonly'),
          displaySettings: { desktopViewMode: 'fit', desktopResolution: 'keep' },
          displayMode: 'fit',
          resolutionMode: 'keep',
          frameRate: 60,
          graphicsMode: 'quality',
          retinaScale: true,
          mapCmdToCtrl: true,
          monitorLayout: state === 'waiting' ? 'dual' : 'single',
          selectedMonitor: state === 'waiting' ? '2' : 'all',
          resizeWaiting: false,
          remote: state ? { width: 0, height: 0 } : { width: 1280, height: 720 },
          remoteSize: '1280 × 720',
          displayScale: '100%',
          fullscreenLabel: '全屏',
          isFullscreen: false,
          captureShortcuts: false,
          showShortcutHint: false,
          hostLatencyMs: null,
          audioVolume: audio ? (id.endsWith('-zero') ? 0 : 63) : 100,
          audioMuted: id.endsWith('-muted'),
          syncClipboard: true,
          clipboardState: id.endsWith('-download')
            ? {
                files: [
                  { index: 0, name: 'archive.zip', size: 1073741824, isDirectory: false },
                  { index: 1, name: 'Projects', size: 0, isDirectory: true }
                ]
              }
            : null,
          sharedFolders: id.endsWith('empty')
            ? []
            : [{ id: 'folder', name: 'Projects', path: '/demo/Projects', shortName: 'Projects', readOnly: true }],
          shareStatus: [],
          showTextInput: false,
          textFormId: 'preview',
          textTrigger,
          counters,
          openPanel: open,
          setOpenPanel: setOpen
        } as React.ComponentProps<typeof RemoteDesktopToolbar>)}
      />
      {retry && (
        <InlineNotice className="remote-desktop-notice" role="alert" tone="error">
          Reconnect failed: Connection refused
        </InlineNotice>
      )}
      {state && (
        <div className="remote-desktop-viewport">
          {connected || status === 'connecting' ? (
            <div className="remote-desktop-status" role="status">
              {connected ? t.desktopWaitingFrame : t.desktopConnecting}
            </div>
          ) : (
            <div className="remote-desktop-status is-disconnected" role="alert">
              <div className="remote-desktop-disconnect-card">
                <MaterialIcon name="error" className="remote-desktop-disconnect-icon" />
                <div className="remote-desktop-disconnect-copy">
                  <strong>{failed ? t.desktopConnectionFailedTitle : t.desktopDisconnectedTitle}</strong>
                  <p>
                    {failed
                      ? localizeRemoteDesktopErrorText(summary, 'demo.example:3389')
                      : t.desktopDisconnectedDescription}
                  </p>
                </div>
              </div>
            </div>
          )}
        </div>
      )}
    </div>
  )
}
