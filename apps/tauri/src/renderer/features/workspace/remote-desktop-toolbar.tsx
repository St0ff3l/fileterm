import { AlignedLabel } from '../../components/common/icon-label/icon-label'
import type { RefObject } from 'react'
import type {
  DesktopClipboardState,
  DesktopFrameRate,
  DesktopViewMode,
  RdpGraphicsMode,
  RdpMonitorLayoutMode,
  RdpSharedFolder,
  RdpShareStatus,
  RemoteDesktopProfile,
  SessionSnapshot,
  WorkspaceTab
} from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { SegmentedControl } from '../../components/common/segmented-control/segmented-control'
import { formatMessage, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'
import {
  AudioMenu,
  ClipboardMenu,
  DisplayMenu,
  ScreenshotMenu,
  SendKeysMenu,
  SettingsMenu,
  SharedFoldersMenu,
  type DesktopComboSpec
} from './remote-desktop-toolbar-menus'
import {
  DesktopSessionStats,
  DesktopSignalBars,
  DesktopToolbarPopover,
  useDesktopLiveStats,
  type DesktopFrameCounters
} from './remote-desktop-toolbar-popover'

export type DesktopToolbarPanel =
  'keys' | 'display' | 'stats' | 'folders' | 'audio' | 'clipboard' | 'controls' | 'screenshot' | null
export type DesktopMonitorView = 'all' | '1' | '2'

export type RemoteDesktopToolbarAction =
  | 'display-mode'
  | 'display-resolution'
  | 'retina-scale'
  | 'monitor-layout'
  | 'rdp-scale'
  | 'graphics-mode'
  | 'frame-rate'
  | 'map-cmd-to-ctrl'
  | 'clipboard-text'
  | 'clipboard-push'
  | 'clipboard-receive'
  | 'clipboard-files'
  | 'clipboard-download'
  | 'shared-folders'
  | 'screenshot'
  | 'fullscreen'
  | 'connection'

export type RemoteDesktopToolbarProps = {
  tab: WorkspaceTab
  session: SessionSnapshot
  active: boolean
  ready: boolean
  busyActions: ReadonlySet<RemoteDesktopToolbarAction>
  readOnly: boolean
  displaySettings: Pick<
    RemoteDesktopProfile,
    | 'desktopViewMode'
    | 'desktopResolution'
    | 'rdpStandardSecurity'
    | 'rdpDesktopScale'
    | 'desktopFrameRate'
    | 'desktopRetinaScale'
    | 'desktopMapCmdToCtrl'
    | 'rdpMonitorLayout'
    | 'rdpGraphicsMode'
  > | null
  displayMode: DesktopViewMode
  resolutionMode: string
  frameRate: DesktopFrameRate
  graphicsMode: RdpGraphicsMode
  retinaScale: boolean
  mapCmdToCtrl: boolean
  monitorLayout: RdpMonitorLayoutMode
  selectedMonitor: DesktopMonitorView
  resizeWaiting: boolean
  remote: { width: number; height: number }
  remoteSize: string
  displayScale: string
  fullscreenLabel: string
  isFullscreen: boolean
  captureShortcuts: boolean
  showShortcutHint: boolean
  hostLatencyMs: number | null
  audioVolume: number
  audioMuted: boolean
  syncClipboard: boolean
  clipboardState: DesktopClipboardState | null
  sharedFolders: RdpSharedFolder[]
  shareStatus: RdpShareStatus[]
  showTextInput: boolean
  textFormId: string
  textTrigger: RefObject<HTMLButtonElement | null>
  counters: RefObject<DesktopFrameCounters>
  openPanel: DesktopToolbarPanel
  setOpenPanel: (updater: DesktopToolbarPanel | ((previous: DesktopToolbarPanel) => DesktopToolbarPanel)) => void
  onToggleShortcutCapture: () => void
  onDismissShortcutHint: () => void
  onSendCombo: (combo: DesktopComboSpec) => void
  onTypeClipboard: () => void
  onSelectDisplayMode: (mode: DesktopViewMode) => void
  onSelectResolution: (resolution: string) => void
  onApplyCustomResolution: (width: number, height: number) => void
  onToggleRetina: (next: boolean) => void
  onSelectMonitorLayout: (mode: RdpMonitorLayoutMode) => void
  onSelectMonitorView: (view: DesktopMonitorView) => void
  onSelectRdpScale: (scale: number) => void
  onSelectGraphicsMode: (mode: RdpGraphicsMode) => void
  onSelectFrameRate: (rate: DesktopFrameRate) => void
  onChangeAudioVolume: (value: number) => void
  onToggleAudioMute: () => void
  onToggleSyncClipboard: (next: boolean) => void
  onSendClipboard: () => void
  onReceiveClipboard: () => void
  onPickClipboardFiles: () => void
  onDownloadClipboardFile: (index: number) => void
  onAddSharedFolder: () => void
  onRemoveSharedFolder: (folderId: string) => void
  onSetSharedFolderReadOnly: (folderId: string, next: boolean) => void
  onCopyScreenshot: () => void
  onSaveScreenshot: () => void
  onToggleFullscreen: () => void
  onToggleReadOnly: (next: boolean) => void
  onToggleMapCmdToCtrl: (next: boolean) => void
  onToggleTextInput: () => void
  onReconnect: () => void
  onDisconnect: () => void
}

/**
 * Single-row remote desktop toolbar with shortcut capture, key combos, display controls, and utilities.
 */
export function RemoteDesktopToolbar({
  tab,
  session,
  active,
  ready,
  busyActions,
  readOnly,
  displaySettings,
  displayMode,
  resolutionMode,
  frameRate,
  graphicsMode,
  retinaScale,
  mapCmdToCtrl,
  monitorLayout,
  selectedMonitor,
  resizeWaiting,
  remote,
  remoteSize,
  displayScale,
  fullscreenLabel,
  isFullscreen,
  captureShortcuts,
  showShortcutHint,
  hostLatencyMs,
  audioVolume,
  audioMuted,
  syncClipboard,
  clipboardState,
  sharedFolders,
  shareStatus,
  showTextInput,
  textFormId,
  textTrigger,
  counters,
  openPanel,
  setOpenPanel,
  onToggleShortcutCapture,
  onDismissShortcutHint,
  onSendCombo,
  onTypeClipboard,
  onSelectDisplayMode,
  onSelectResolution,
  onApplyCustomResolution,
  onToggleRetina,
  onSelectMonitorLayout,
  onSelectMonitorView,
  onSelectRdpScale,
  onSelectGraphicsMode,
  onSelectFrameRate,
  onChangeAudioVolume,
  onToggleAudioMute,
  onToggleSyncClipboard,
  onSendClipboard,
  onReceiveClipboard,
  onPickClipboardFiles,
  onDownloadClipboardFile,
  onAddSharedFolder,
  onRemoveSharedFolder,
  onSetSharedFolderReadOnly,
  onCopyScreenshot,
  onSaveScreenshot,
  onToggleFullscreen,
  onToggleReadOnly,
  onToggleMapCmdToCtrl,
  onToggleTextInput,
  onReconnect,
  onDisconnect
}: RemoteDesktopToolbarProps) {
  const isRdp = tab.sessionType === 'rdp'
  const standardRdp = isRdp && (session.rdpStandardSecurity ?? displaySettings?.rdpStandardSecurity) === true
  const isConnecting = tab.status === 'connecting' || (session.connected && !ready)
  const telemetryStateClass = session.connected && ready ? 'is-live' : isConnecting ? 'is-connecting' : 'is-offline'
  const liveStats = useDesktopLiveStats(counters, Boolean(active && session.connected && ready))

  const displayTriggerLabel =
    resolutionMode === 'follow'
      ? t.desktopDynamicResize
      : displayMode === 'actual'
        ? t.desktopActualShort
        : displayMode === 'stretch'
          ? t.desktopStretchShort
          : t.desktopFit

  const togglePanel = (panel: Exclude<DesktopToolbarPanel, null>) => (open: boolean) => {
    setOpenPanel((previous) => (open ? panel : previous === panel ? null : previous))
  }
  const interactionDisabled = !ready || !session.connected || readOnly

  return (
    <div className="remote-desktop-toolbar">
      <div className="remote-desktop-identity">
        <span className="remote-desktop-protocol-icon">
          <AppIcon name={isRdp ? 'rdp' : 'vnc'} size={14} />
        </span>
        <span className="remote-desktop-title" title={tab.title}>
          {tab.sessionType.toUpperCase()}
        </span>
        {isRdp && !standardRdp && (
          <span
            className={`remote-desktop-security-badge${session.connected ? ' is-active' : ''}`}
            title={t.desktopTlsEncrypted}
          >
            <AppIcon name="lock" size={12} />
          </span>
        )}
        {ready && remote.width > 0 && (
          <span
            className="remote-desktop-resolution"
            title={formatMessage(t.desktopDisplayStatus, { size: remoteSize, scale: displayScale })}
          >
            {remote.width}×{remote.height} · {displayScale}
          </span>
        )}
      </div>

      <span className="remote-desktop-toolbar-divider" aria-hidden="true" />

      <div className="remote-desktop-actions">
        <div className="remote-desktop-popover-anchor">
          <Button
            size="sm"
            variant="ghost"
            className="remote-desktop-shortcut-btn"
            aria-pressed={captureShortcuts}
            disabled={!ready || !session.connected || readOnly}
            icon={<AppIcon name="keyboard" size={14} />}
            onClick={onToggleShortcutCapture}
          >
            <AlignedLabel alignTo="button">
              {captureShortcuts ? t.desktopShortcutsRemote : t.desktopShortcutsLocal}
            </AlignedLabel>
            {captureShortcuts && <AppIcon name="lock" size={12} />}
          </Button>
          {captureShortcuts && showShortcutHint && (
            <div className="remote-desktop-shortcut-toast" role="status">
              <div className="remote-desktop-shortcut-toast-header">
                <strong>{t.desktopShortcutsRemote}</strong>
                <button
                  type="button"
                  className="remote-desktop-shortcut-toast-close"
                  aria-label={t.closeTab}
                  onClick={onDismissShortcutHint}
                >
                  <AppIcon name="close" size={12} />
                </button>
              </div>
              <p>{t.desktopShortcutsRemoteHint}</p>
            </div>
          )}
        </div>

        <DesktopToolbarPopover
          label={t.desktopSendKeys}
          icon={<AppIcon name="command" size={14} />}
          disabled={interactionDisabled}
          open={openPanel === 'keys'}
          setOpen={togglePanel('keys')}
        >
          {() => (
            <SendKeysMenu
              disabled={interactionDisabled}
              clipboardBusy={busyActions.has('clipboard-text')}
              onSendCombo={(combo) => {
                setOpenPanel(null)
                onSendCombo(combo)
              }}
              onTypeClipboard={() => {
                setOpenPanel(null)
                onTypeClipboard()
              }}
            />
          )}
        </DesktopToolbarPopover>

        <DesktopToolbarPopover
          label={t.desktopDisplayMode}
          triggerContent={displayTriggerLabel}
          icon={
            <AppIcon
              name={
                resolutionMode === 'follow'
                  ? 'display-adapt'
                  : displayMode === 'actual'
                    ? 'actual-size'
                    : displayMode === 'stretch'
                      ? 'stretch-fill'
                      : 'fit-window'
              }
              size={14}
            />
          }
          disabled={!displaySettings}
          open={openPanel === 'display'}
          setOpen={togglePanel('display')}
        >
          {() => (
            <DisplayMenu
              isRdp={isRdp}
              disabled={!displaySettings}
              resizeDisabled={!displaySettings || readOnly || resizeWaiting}
              displayMode={displayMode}
              resolutionMode={resolutionMode}
              resizeOnReconnect={Boolean(session.rdpResizeOnReconnect)}
              remote={remote}
              retinaScale={retinaScale}
              retinaBusy={busyActions.has('retina-scale')}
              displayModeBusy={busyActions.has('display-mode')}
              resolutionBusy={busyActions.has('display-resolution')}
              monitorLayoutBusy={busyActions.has('monitor-layout')}
              monitorLayout={monitorLayout}
              onSelectMode={(mode) => {
                setOpenPanel(null)
                onSelectDisplayMode(mode)
              }}
              onSelectResolution={(value) => {
                setOpenPanel(null)
                onSelectResolution(value)
              }}
              onApplyCustomResolution={(w, h) => {
                setOpenPanel(null)
                onApplyCustomResolution(w, h)
              }}
              onToggleRetina={onToggleRetina}
              onSelectMonitorLayout={(mode) => {
                setOpenPanel(null)
                onSelectMonitorLayout(mode)
              }}
            />
          )}
        </DesktopToolbarPopover>

        {isRdp && monitorLayout === 'dual' && (
          <SegmentedControl
            className="remote-desktop-monitor-view"
            variant="neutral"
            ariaLabel={t.desktopMonitorView}
            value={selectedMonitor}
            options={[
              { value: 'all', label: t.desktopMonitorAll },
              { value: '1', label: '1' },
              { value: '2', label: '2' }
            ]}
            onChange={onSelectMonitorView}
          />
        )}

        <Button
          ref={textTrigger}
          size="sm"
          variant="ghost"
          icon={<AppIcon name="square-pen" size={14} />}
          disabled={interactionDisabled}
          aria-expanded={showTextInput}
          aria-controls={showTextInput ? textFormId : undefined}
          onClick={onToggleTextInput}
        >
          {t.desktopTypeText}
        </Button>
      </div>

      <span className="remote-desktop-toolbar-spacer" />

      <div className="remote-desktop-utilities">
        <DesktopToolbarPopover
          label={t.desktopSessionStats}
          align="end"
          icon={<DesktopSignalBars className={telemetryStateClass} />}
          triggerContent={
            session.connected && ready
              ? hostLatencyMs !== null
                ? `${hostLatencyMs}ms`
                : '— ms'
              : t.desktopSessionStats
          }
          triggerClassName={`remote-desktop-telemetry-trigger ${telemetryStateClass}`}
          panelClassName="remote-desktop-stats-popover"
          open={openPanel === 'stats'}
          setOpen={togglePanel('stats')}
        >
          {() => (
            <DesktopSessionStats
              sample={liveStats}
              connected={Boolean(session.connected && ready)}
              protocol={isRdp ? 'rdp' : 'vnc'}
              standardRdp={standardRdp}
              resolution={remoteSize}
              scale={displayScale}
              limit={frameRate}
            />
          )}
        </DesktopToolbarPopover>

        {isRdp && !standardRdp && (
          <DesktopToolbarPopover
            label={t.desktopSharedFolders}
            iconOnly
            align="end"
            icon={<AppIcon name="hard-drive" size={14} />}
            triggerClassName="remote-desktop-tool"
            open={openPanel === 'folders'}
            setOpen={togglePanel('folders')}
          >
            {() => (
              <SharedFoldersMenu
                folders={sharedFolders}
                statuses={shareStatus}
                connected={Boolean(session.connected)}
                busy={busyActions.has('shared-folders')}
                onAddFolder={onAddSharedFolder}
                onRemoveFolder={onRemoveSharedFolder}
                onSetReadOnly={onSetSharedFolderReadOnly}
              />
            )}
          </DesktopToolbarPopover>
        )}

        {isRdp && !standardRdp && (
          <DesktopToolbarPopover
            label={t.desktopRdpAudio}
            iconOnly
            align="end"
            icon={<AppIcon name={audioMuted || audioVolume === 0 ? 'volume-off' : 'volume-up'} size={14} />}
            triggerClassName="remote-desktop-tool"
            open={openPanel === 'audio'}
            setOpen={togglePanel('audio')}
          >
            {() => (
              <AudioMenu
                volume={audioVolume}
                muted={audioMuted}
                onChangeVolume={onChangeAudioVolume}
                onToggleMute={onToggleAudioMute}
              />
            )}
          </DesktopToolbarPopover>
        )}

        {!standardRdp && (
          <DesktopToolbarPopover
            label={t.desktopClipboardMenu}
            iconOnly
            align="end"
            icon={<AppIcon name="clipboard" size={14} />}
            triggerClassName="remote-desktop-tool"
            disabled={!ready || !session.connected}
            open={openPanel === 'clipboard'}
            setOpen={togglePanel('clipboard')}
          >
            {() => (
              <ClipboardMenu
                isRdp={isRdp}
                disabled={!ready || !session.connected}
                pushBusy={busyActions.has('clipboard-push')}
                receiveBusy={busyActions.has('clipboard-receive')}
                filesBusy={busyActions.has('clipboard-files')}
                downloadBusy={busyActions.has('clipboard-download')}
                readOnly={readOnly}
                syncClipboard={syncClipboard}
                clipboardState={clipboardState}
                onToggleSync={onToggleSyncClipboard}
                onPushClipboard={onSendClipboard}
                onReceiveClipboard={onReceiveClipboard}
                onPickFiles={onPickClipboardFiles}
                onDownloadFile={onDownloadClipboardFile}
              />
            )}
          </DesktopToolbarPopover>
        )}

        <DesktopToolbarPopover
          label={t.desktopSettingsMenu}
          iconOnly
          align="end"
          icon={<AppIcon name="sliders" size={14} />}
          triggerClassName="remote-desktop-tool"
          open={openPanel === 'controls'}
          setOpen={togglePanel('controls')}
        >
          {(portalContainer) => (
            <SettingsMenu
              portalContainer={portalContainer}
              isRdp={isRdp}
              connected={Boolean(session.connected)}
              ready={ready}
              retinaBusy={busyActions.has('retina-scale')}
              mapCmdToCtrlBusy={busyActions.has('map-cmd-to-ctrl')}
              rdpScaleBusy={busyActions.has('rdp-scale')}
              graphicsModeBusy={busyActions.has('graphics-mode')}
              frameRateBusy={busyActions.has('frame-rate')}
              readOnly={readOnly}
              retinaScale={retinaScale}
              mapCmdToCtrl={mapCmdToCtrl}
              rdpScale={displaySettings?.rdpDesktopScale ?? 0}
              graphicsMode={standardRdp ? undefined : graphicsMode}
              frameRate={frameRate}
              resizeWaiting={resizeWaiting}
              hasDisplaySettings={Boolean(displaySettings)}
              onToggleReadOnly={onToggleReadOnly}
              onToggleRetina={onToggleRetina}
              onToggleMapCmdToCtrl={onToggleMapCmdToCtrl}
              onSelectRdpScale={onSelectRdpScale}
              onSelectGraphicsMode={onSelectGraphicsMode}
              onSelectFrameRate={onSelectFrameRate}
            />
          )}
        </DesktopToolbarPopover>

        <DesktopToolbarPopover
          label={t.desktopScreenshot}
          iconOnly
          align="end"
          icon={<AppIcon name="camera" size={14} />}
          triggerClassName="remote-desktop-tool"
          disabled={!ready || !session.connected}
          open={openPanel === 'screenshot'}
          setOpen={togglePanel('screenshot')}
        >
          {() => (
            <ScreenshotMenu
              disabled={!ready || !session.connected || busyActions.has('screenshot')}
              onCopyPng={() => {
                setOpenPanel(null)
                onCopyScreenshot()
              }}
              onSavePng={() => {
                setOpenPanel(null)
                onSaveScreenshot()
              }}
            />
          )}
        </DesktopToolbarPopover>

        <span className="remote-desktop-toolbar-divider" aria-hidden="true" />

        <Button
          size="sm"
          variant="ghost"
          className="remote-desktop-tool"
          aria-label={fullscreenLabel}
          title={fullscreenLabel}
          icon={<AppIcon name={isFullscreen ? 'minimize' : 'actual-size'} size={14} strokeWidth={2} />}
          disabled={!ready || busyActions.has('fullscreen')}
          onClick={onToggleFullscreen}
        />

        <Button
          size="sm"
          variant="ghost"
          className="remote-desktop-tool"
          aria-label={t.desktopReconnect}
          title={t.desktopReconnect}
          icon={<AppIcon name="rotate-ccw" size={14} strokeWidth={2} />}
          disabled={busyActions.has('connection') || tab.status === 'connecting'}
          onClick={onReconnect}
        />

        {session.connected && (
          <Button
            size="sm"
            variant="ghost"
            className="remote-desktop-tool remote-desktop-tool-danger"
            aria-label={t.desktopDisconnect}
            title={t.desktopDisconnect}
            icon={<AppIcon name="power" size={14} strokeWidth={2} />}
            disabled={busyActions.has('connection') || tab.status === 'connecting'}
            onClick={onDisconnect}
          />
        )}
      </div>
    </div>
  )
}
