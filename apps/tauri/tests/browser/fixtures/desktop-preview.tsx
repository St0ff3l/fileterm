import React from 'react'
import { RemoteDesktopToolbar } from '../../../src/renderer/features/workspace/remote-desktop-toolbar'
import '../../../src/renderer/features/workspace/remote-desktop-workspace.css'

export function DesktopPreview({ id }) {
  const busy = id.endsWith('reconnecting')
  const vnc = id.startsWith('desktop-vnc')
  const folders = id.includes('folders')
  const counters = React.useRef({ generation: 1, frames: 0, bytes: 0, readMs: null, drawMs: null })
  const textTrigger = React.useRef(null)
  const screenshot = id.includes('screenshot')
  const panel = screenshot ? 'screenshot' : folders ? 'folders' : busy ? null : 'clipboard'
  const [open, setOpen] = React.useState(panel)
  return (
    <div
      className="remote-desktop"
      style={{ width: 1060, height: 340, flex: 'none', background: 'var(--surface-canvas)' }}
    >
      <RemoteDesktopToolbar
        {...({
          tab: {
            id: 'terminal-demo',
            profileId: 'id0',
            title: 'Demo',
            sessionType: vnc ? 'vnc' : 'rdp',
            status: 'connected'
          },
          session: { connected: true },
          active: true,
          ready: !busy,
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
          monitorLayout: 'single',
          resizeWaiting: false,
          remote: { width: 1280, height: 720 },
          remoteSize: '1280 × 720',
          displayScale: '100%',
          fullscreenLabel: '全屏',
          isFullscreen: false,
          captureShortcuts: false,
          showShortcutHint: false,
          hostLatencyMs: null,
          audioVolume: 100,
          audioMuted: false,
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
    </div>
  )
}
