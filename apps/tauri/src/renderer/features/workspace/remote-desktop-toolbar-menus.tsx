import { useEffect, useState } from 'react'
import {
  DESKTOP_FRAME_RATES,
  RDP_DESKTOP_SCALES,
  type DesktopClipboardState,
  type DesktopFrameRate,
  type DesktopViewMode,
  type RdpMonitorLayoutMode,
  type RdpSharedFolder
} from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { DropdownSelect } from '../../components/common/dropdown-select/dropdown-select'
import { Input } from '../../components/common/input/input'
import { ToggleSwitch } from '../../components/common/toggle-switch/toggle-switch'
import { formatMessage, t } from '../../i18n'
import { AppIcon, type AppIconName } from '../common/app-icon'

export type DesktopComboSpec = {
  id: string
  label: string
  hint?: string
  icon: AppIconName
  keys: ReadonlyArray<{ code: string; key: string }>
}

export const DESKTOP_KEY_COMBOS: readonly DesktopComboSpec[] = [
  {
    id: 'ctrl-alt-del',
    label: 'Ctrl + Alt + Del',
    hint: 'Security',
    icon: 'shield',
    keys: [
      { code: 'ControlLeft', key: 'Control' },
      { code: 'AltLeft', key: 'Alt' },
      { code: 'Delete', key: 'Delete' }
    ]
  },
  { id: 'win', label: 'Win', hint: 'Start', icon: 'win-key', keys: [{ code: 'MetaLeft', key: 'Meta' }] },
  {
    id: 'win-r',
    label: 'Win + R',
    hint: 'Run',
    icon: 'terminal-box',
    keys: [
      { code: 'MetaLeft', key: 'Meta' },
      { code: 'KeyR', key: 'r' }
    ]
  },
  {
    id: 'win-e',
    label: 'Win + E',
    hint: 'Explorer',
    icon: 'folder',
    keys: [
      { code: 'MetaLeft', key: 'Meta' },
      { code: 'KeyE', key: 'e' }
    ]
  },
  {
    id: 'win-d',
    label: 'Win + D',
    hint: 'Desktop',
    icon: 'monitor',
    keys: [
      { code: 'MetaLeft', key: 'Meta' },
      { code: 'KeyD', key: 'd' }
    ]
  },
  {
    id: 'win-l',
    label: 'Win + L',
    hint: 'Lock',
    icon: 'lock',
    keys: [
      { code: 'MetaLeft', key: 'Meta' },
      { code: 'KeyL', key: 'l' }
    ]
  },
  {
    id: 'alt-tab',
    label: 'Alt + Tab',
    hint: 'Switch',
    icon: 'layers',
    keys: [
      { code: 'AltLeft', key: 'Alt' },
      { code: 'Tab', key: 'Tab' }
    ]
  },
  {
    id: 'alt-f4',
    label: 'Alt + F4',
    hint: 'Close',
    icon: 'circle-x',
    keys: [
      { code: 'AltLeft', key: 'Alt' },
      { code: 'F4', key: 'F4' }
    ]
  },
  {
    id: 'ctrl-shift-esc',
    label: 'Ctrl + Shift + Esc',
    hint: 'Task Mgr',
    icon: 'activity',
    keys: [
      { code: 'ControlLeft', key: 'Control' },
      { code: 'ShiftLeft', key: 'Shift' },
      { code: 'Escape', key: 'Escape' }
    ]
  },
  {
    id: 'printscreen',
    label: 'PrintScreen',
    icon: 'camera',
    keys: [{ code: 'PrintScreen', key: 'PrintScreen' }]
  }
]

export const DESKTOP_DISPLAY_PRESETS = [
  [2560, 1440],
  [1920, 1080],
  [1600, 900],
  [1440, 900],
  [1366, 768],
  [1280, 800],
  [1280, 720]
] as const

export function SendKeysMenu({
  disabled,
  clipboardBusy,
  onSendCombo,
  onTypeClipboard
}: {
  disabled: boolean
  clipboardBusy: boolean
  onSendCombo: (combo: DesktopComboSpec) => void
  onTypeClipboard: () => void
}) {
  return (
    <div className="remote-desktop-menu-card remote-desktop-keys-card">
      <div className="remote-desktop-popover-header">
        <AppIcon name="command" size={14} />
        <span>{t.desktopCommonCombos}</span>
      </div>
      <div className="remote-desktop-menu-list">
        {DESKTOP_KEY_COMBOS.map((combo) => (
          <button
            key={combo.id}
            type="button"
            className="remote-desktop-menu-item"
            disabled={disabled}
            onClick={() => onSendCombo(combo)}
          >
            <span className="remote-desktop-menu-item-icon">
              <AppIcon name={combo.icon} size={14} />
            </span>
            <span className="remote-desktop-menu-item-label">{combo.label}</span>
            {combo.hint && <span className="remote-desktop-menu-item-hint">{combo.hint}</span>}
          </button>
        ))}
      </div>
      <div className="remote-desktop-menu-divider" />
      <button
        type="button"
        className="remote-desktop-menu-item"
        disabled={disabled || clipboardBusy}
        onClick={onTypeClipboard}
      >
        <span className="remote-desktop-menu-item-icon">
          <AppIcon name="clipboard" size={14} />
        </span>
        <span className="remote-desktop-menu-item-label">{t.desktopTypeClipboard}</span>
      </button>
      <p className="remote-desktop-menu-note">{t.desktopSendKeysReservedHint}</p>
    </div>
  )
}

export function DisplayMenu({
  isRdp,
  disabled,
  resizeDisabled,
  displayMode,
  resolutionMode,
  remote,
  retinaScale,
  retinaBusy,
  displayModeBusy,
  resolutionBusy,
  monitorLayoutBusy,
  monitorLayout,
  onSelectMode,
  onSelectResolution,
  onApplyCustomResolution,
  onToggleRetina,
  onSelectMonitorLayout
}: {
  isRdp: boolean
  disabled: boolean
  resizeDisabled: boolean
  displayMode: DesktopViewMode
  resolutionMode: string
  remote: { width: number; height: number }
  retinaScale: boolean
  retinaBusy: boolean
  displayModeBusy: boolean
  resolutionBusy: boolean
  monitorLayoutBusy: boolean
  monitorLayout: RdpMonitorLayoutMode
  onSelectMode: (mode: DesktopViewMode) => void
  onSelectResolution: (resolution: string) => void
  onApplyCustomResolution: (width: number, height: number) => void
  onToggleRetina: (next: boolean) => void
  onSelectMonitorLayout: (mode: RdpMonitorLayoutMode) => void
}) {
  const [customWidth, setCustomWidth] = useState(String(remote.width || 1920))
  const [customHeight, setCustomHeight] = useState(String(remote.height || 1080))
  useEffect(() => {
    if (remote.width > 0 && remote.height > 0) {
      setCustomWidth(String(remote.width))
      setCustomHeight(String(remote.height))
    }
  }, [remote.width, remote.height])

  const isFollow = resolutionMode === 'follow'
  const currentResLabel = remote.width > 0 ? `${remote.width}×${remote.height}` : '—'

  return (
    <div className="remote-desktop-menu-card remote-desktop-display-card">
      <div className="remote-desktop-menu-list">
        <button
          type="button"
          className={`remote-desktop-menu-item${isFollow ? ' is-selected' : ''}`}
          disabled={resizeDisabled || resolutionBusy}
          onClick={() => onSelectResolution('follow')}
        >
          <span className="remote-desktop-menu-item-icon">
            <AppIcon name="display-adapt" size={14} />
          </span>
          <span className="remote-desktop-menu-item-label">{t.desktopDynamicResize}</span>
          {isFollow && <AppIcon name="check" size={13} className="remote-desktop-menu-check" />}
        </button>
        {(
          [
            { value: 'fit', label: t.desktopFit, icon: 'fit-window' },
            { value: 'actual', label: t.desktopActual1to1, icon: 'actual-size' },
            { value: 'stretch', label: t.desktopStretchFill, icon: 'stretch-fill' }
          ] as const
        ).map((item) => {
          const selected = !isFollow && displayMode === item.value
          return (
            <button
              key={item.value}
              type="button"
              className={`remote-desktop-menu-item${selected ? ' is-selected' : ''}`}
              disabled={disabled || displayModeBusy}
              onClick={() => {
                if (isFollow) onSelectResolution('keep')
                onSelectMode(item.value)
              }}
            >
              <span className="remote-desktop-menu-item-icon">
                <AppIcon name={item.icon} size={14} />
              </span>
              <span className="remote-desktop-menu-item-label">{item.label}</span>
              {selected && <AppIcon name="check" size={13} className="remote-desktop-menu-check" />}
            </button>
          )
        })}
      </div>

      <div className="remote-desktop-menu-divider" />
      <div className="remote-desktop-section-header">
        <span>{t.desktopResolutionPresets}</span>
        <span className="remote-desktop-section-meta">{currentResLabel}</span>
      </div>
      <div className="remote-desktop-preset-grid">
        {DESKTOP_DISPLAY_PRESETS.map(([width, height]) => {
          const value = `${width}x${height}`
          const active = resolutionMode === value || (remote.width === width && remote.height === height && !isFollow)
          return (
            <button
              key={value}
              type="button"
              className={`remote-desktop-preset-chip${active ? ' is-selected' : ''}`}
              disabled={resizeDisabled || resolutionBusy}
              onClick={() => onSelectResolution(value)}
            >
              {width}×{height}
            </button>
          )
        })}
      </div>
      <form
        className="remote-desktop-custom-res-row"
        onSubmit={(event) => {
          event.preventDefault()
          const parsedW = Math.floor(Number(customWidth) / 2) * 2
          const parsedH = Math.round(Number(customHeight))
          if (parsedW >= 320 && parsedW <= 8192 && parsedH >= 200 && parsedH <= 4320) {
            onApplyCustomResolution(parsedW, parsedH)
          }
        }}
      >
        <Input
          sizeVariant="sm"
          type="number"
          min={320}
          max={8192}
          step={2}
          aria-label="Width"
          value={customWidth}
          disabled={resizeDisabled || resolutionBusy}
          onChange={(event) => setCustomWidth(event.target.value)}
        />
        <span className="remote-desktop-custom-res-sep">×</span>
        <Input
          sizeVariant="sm"
          type="number"
          min={200}
          max={4320}
          aria-label="Height"
          value={customHeight}
          disabled={resizeDisabled || resolutionBusy}
          onChange={(event) => setCustomHeight(event.target.value)}
        />
        <Button size="sm" variant="secondary" type="submit" disabled={resizeDisabled || resolutionBusy}>
          {t.desktopApply}
        </Button>
      </form>

      <div className="remote-desktop-menu-divider" />
      <div className="remote-desktop-switch-row">
        <span className="remote-desktop-switch-label">{t.desktopRetinaScale}</span>
        <ToggleSwitch
          checked={retinaScale}
          disabled={disabled || retinaBusy}
          label={t.desktopRetinaScale}
          onChange={onToggleRetina}
        />
      </div>

      {isRdp && (
        <>
          <div className="remote-desktop-menu-divider" />
          <div className="remote-desktop-section-header">
            <span>{t.desktopMultiMonitorLayout}</span>
          </div>
          <div className="remote-desktop-menu-list">
            {(
              [
                { value: 'single', label: t.desktopMonitorSingle, icon: 'monitor' },
                { value: 'dual', label: t.desktopMonitorDual, icon: 'dual-monitors' },
                { value: 'match-local', label: t.desktopMonitorMatchLocal, icon: 'match-monitors' }
              ] as const
            ).map((item) => {
              const selected = monitorLayout === item.value
              return (
                <button
                  key={item.value}
                  type="button"
                  className={`remote-desktop-menu-item${selected ? ' is-selected' : ''}`}
                  disabled={resizeDisabled || monitorLayoutBusy}
                  onClick={() => onSelectMonitorLayout(item.value)}
                >
                  <span className="remote-desktop-menu-item-icon">
                    <AppIcon name={item.icon} size={14} />
                  </span>
                  <span className="remote-desktop-menu-item-label">{item.label}</span>
                  {selected && <AppIcon name="check" size={13} className="remote-desktop-menu-check" />}
                </button>
              )
            })}
          </div>
        </>
      )}
    </div>
  )
}

export function AudioMenu({
  volume,
  muted,
  onChangeVolume,
  onToggleMute
}: {
  volume: number
  muted: boolean
  onChangeVolume: (value: number) => void
  onToggleMute: () => void
}) {
  return (
    <div className="remote-desktop-menu-card remote-desktop-audio-card">
      <div className="remote-desktop-audio-header">
        <span className="remote-desktop-audio-title">
          <AppIcon name={muted || volume === 0 ? 'volume-off' : 'volume-up'} size={15} />
          <span>{t.desktopRdpAudio}</span>
        </span>
        <span className="remote-desktop-section-meta">{muted ? '0%' : `${volume}%`}</span>
      </div>
      <input
        type="range"
        min={0}
        max={100}
        value={muted ? 0 : volume}
        aria-label={t.desktopRdpAudio}
        className="remote-desktop-audio-slider"
        onChange={(event) => onChangeVolume(Number(event.target.value))}
      />
      <div className="remote-desktop-audio-actions">
        <Button
          size="sm"
          variant={muted ? 'primary' : 'secondary'}
          icon={<AppIcon name={muted ? 'volume-up' : 'volume-off'} size={13} />}
          onClick={onToggleMute}
        >
          {muted ? t.desktopUnmute : t.desktopMute}
        </Button>
      </div>
    </div>
  )
}

function formatByteSize(bytes: number): string {
  if (bytes >= 1024 * 1024) return `${(bytes / (1024 * 1024)).toFixed(1)} MB`
  if (bytes >= 1024) return `${(bytes / 1024).toFixed(1)} KB`
  return `${bytes} B`
}

export function ClipboardMenu({
  isRdp,
  disabled,
  pushBusy,
  receiveBusy,
  filesBusy,
  downloadBusy,
  readOnly,
  syncClipboard,
  clipboardState,
  onToggleSync,
  onPushClipboard,
  onReceiveClipboard,
  onPickFiles,
  onDownloadFile
}: {
  isRdp: boolean
  disabled: boolean
  pushBusy: boolean
  receiveBusy: boolean
  filesBusy: boolean
  downloadBusy: boolean
  readOnly: boolean
  syncClipboard: boolean
  clipboardState: DesktopClipboardState | null
  onToggleSync: (next: boolean) => void
  onPushClipboard: () => void
  onReceiveClipboard: () => void
  onPickFiles: () => void
  onDownloadFile: (index: number) => void
}) {
  const remoteFiles = clipboardState?.files ?? []
  const offeredCount = clipboardState?.offeredLocalFiles ?? 0

  return (
    <div className="remote-desktop-menu-card remote-desktop-clipboard-card">
      <div className="remote-desktop-switch-row">
        <span className="remote-desktop-switch-label-group">
          <AppIcon name="clipboard" size={14} />
          <span>{t.desktopSyncClipboard}</span>
        </span>
        <ToggleSwitch
          checked={syncClipboard}
          disabled={disabled}
          label={t.desktopSyncClipboard}
          onChange={onToggleSync}
        />
      </div>
      <div className="remote-desktop-clipboard-actions">
        <Button
          size="sm"
          variant="secondary"
          icon={<AppIcon name="clipboard" size={13} />}
          disabled={disabled || pushBusy || readOnly}
          onClick={onPushClipboard}
        >
          {t.desktopPushLocalClipboard}
        </Button>
        <Button
          size="sm"
          variant="secondary"
          icon={<AppIcon name="download" size={13} />}
          disabled={disabled || receiveBusy}
          onClick={onReceiveClipboard}
        >
          {t.desktopReceiveText}
        </Button>
      </div>

      {isRdp && (
        <>
          <div className="remote-desktop-menu-divider" />
          <div className="remote-desktop-section-header">
            <span className="remote-desktop-switch-label-group">
              <AppIcon name="file" size={13} />
              <span>{t.desktopRdpClipboardFiles}</span>
            </span>
            <Button
              size="sm"
              variant="secondary"
              icon={<AppIcon name="upload" size={12} />}
              disabled={disabled || filesBusy || readOnly}
              onClick={onPickFiles}
            >
              {t.desktopChooseLocalFiles}
            </Button>
          </div>
          {offeredCount > 0 && (
            <div className="remote-desktop-clipboard-status">
              {formatMessage(t.desktopClipboardFilesReady, { count: String(offeredCount) })}
            </div>
          )}
          {remoteFiles.length > 0 ? (
            <div className="remote-desktop-file-list">
              {remoteFiles.map((file) => (
                <div key={file.index} className="remote-desktop-file-row">
                  <span className="remote-desktop-file-name" title={file.name}>
                    {file.name}
                  </span>
                  <span className="remote-desktop-file-size">{formatByteSize(file.size)}</span>
                  {!file.isDirectory && (
                    <Button
                      size="sm"
                      variant="ghost"
                      disabled={disabled || downloadBusy}
                      onClick={() => onDownloadFile(file.index)}
                    >
                      {t.desktopDownloadFile}
                    </Button>
                  )}
                </div>
              ))}
            </div>
          ) : (
            <p className="remote-desktop-menu-note">{t.desktopClipboardFilesHint}</p>
          )}
        </>
      )}
    </div>
  )
}

export function SharedFoldersMenu({
  folders,
  busy,
  onAddFolder,
  onRemoveFolder
}: {
  folders: RdpSharedFolder[]
  busy: boolean
  onAddFolder: () => void
  onRemoveFolder: (folderId: string) => void
}) {
  return (
    <div className="remote-desktop-menu-card remote-desktop-folders-card">
      <div className="remote-desktop-section-header">
        <span className="remote-desktop-switch-label-group">
          <AppIcon name="hard-drive" size={14} />
          <span>{t.desktopSharedFolders}</span>
        </span>
        <Button
          size="sm"
          variant="secondary"
          icon={<AppIcon name="plus" size={12} />}
          disabled={busy}
          onClick={onAddFolder}
        >
          {t.desktopAddFolder}
        </Button>
      </div>
      {folders.length === 0 ? (
        <div className="remote-desktop-folders-empty">{t.desktopSharedFoldersEmpty}</div>
      ) : (
        <div className="remote-desktop-folder-list">
          {folders.map((folder) => (
            <div key={folder.id} className="remote-desktop-folder-row">
              <div className="remote-desktop-folder-copy">
                <strong>{folder.name}</strong>
                <span title={folder.path}>{folder.path}</span>
              </div>
              <Button
                size="sm"
                variant="ghost"
                aria-label={t.desktopRemoveFolder}
                title={t.desktopRemoveFolder}
                icon={<AppIcon name="trash" size={13} />}
                disabled={busy}
                onClick={() => onRemoveFolder(folder.id)}
              />
            </div>
          ))}
        </div>
      )}
      <div className="remote-desktop-menu-divider" />
      <p className="remote-desktop-menu-note">{t.desktopSharedFoldersFooter}</p>
    </div>
  )
}

export function ScreenshotMenu({
  disabled,
  onCopyPng,
  onSavePng
}: {
  disabled: boolean
  onCopyPng: () => void
  onSavePng: () => void
}) {
  return (
    <div className="remote-desktop-menu-card remote-desktop-screenshot-card">
      <div className="remote-desktop-menu-list">
        <button type="button" className="remote-desktop-menu-item" disabled={disabled} onClick={onCopyPng}>
          <span className="remote-desktop-menu-item-icon">
            <AppIcon name="copy" size={14} />
          </span>
          <span className="remote-desktop-menu-item-label">{t.desktopCopyScreenshotPng}</span>
        </button>
        <button type="button" className="remote-desktop-menu-item" disabled={disabled} onClick={onSavePng}>
          <span className="remote-desktop-menu-item-icon">
            <AppIcon name="download" size={14} />
          </span>
          <span className="remote-desktop-menu-item-label">{t.desktopSaveScreenshotPng}</span>
        </button>
      </div>
    </div>
  )
}

export function SettingsMenu({
  portalContainer,
  isRdp,
  connected,
  ready,
  readOnly,
  retinaScale,
  mapCmdToCtrl,
  retinaBusy,
  mapCmdToCtrlBusy,
  rdpScaleBusy,
  frameRateBusy,
  rdpScale,
  frameRate,
  resizeWaiting,
  hasDisplaySettings,
  onToggleReadOnly,
  onToggleRetina,
  onToggleMapCmdToCtrl,
  onSelectRdpScale,
  onSelectFrameRate
}: {
  portalContainer: HTMLElement | null
  isRdp: boolean
  connected: boolean
  ready: boolean
  readOnly: boolean
  retinaScale: boolean
  mapCmdToCtrl: boolean
  retinaBusy: boolean
  mapCmdToCtrlBusy: boolean
  rdpScaleBusy: boolean
  frameRateBusy: boolean
  rdpScale: number
  frameRate: DesktopFrameRate
  resizeWaiting: boolean
  hasDisplaySettings: boolean
  onToggleReadOnly: (next: boolean) => void
  onToggleRetina: (next: boolean) => void
  onToggleMapCmdToCtrl: (next: boolean) => void
  onSelectRdpScale: (scale: number) => void
  onSelectFrameRate: (rate: DesktopFrameRate) => void
}) {
  return (
    <div className="remote-desktop-menu-card remote-desktop-settings-card">
      <div className="remote-desktop-switch-row">
        <span className="remote-desktop-switch-label-group">
          <AppIcon name="eye" size={14} />
          <span>{t.desktopReadOnlyMode}</span>
        </span>
        <ToggleSwitch checked={readOnly} label={t.desktopReadOnlyMode} onChange={onToggleReadOnly} />
      </div>
      <div className="remote-desktop-menu-divider" />
      <div className="remote-desktop-switch-row">
        <span className="remote-desktop-switch-label-group">
          <AppIcon name="monitor" size={14} />
          <span>{t.desktopRetinaScale}</span>
        </span>
        <ToggleSwitch
          checked={retinaScale}
          disabled={!hasDisplaySettings || retinaBusy}
          label={t.desktopRetinaScale}
          onChange={onToggleRetina}
        />
      </div>
      <div className="remote-desktop-menu-divider" />
      <div className="remote-desktop-switch-row">
        <span className="remote-desktop-switch-label-group">
          <AppIcon name="keyboard" size={14} />
          <span>{t.desktopMapCmdToCtrl}</span>
        </span>
        <ToggleSwitch
          checked={mapCmdToCtrl}
          disabled={!hasDisplaySettings || mapCmdToCtrlBusy}
          label={t.desktopMapCmdToCtrl}
          onChange={onToggleMapCmdToCtrl}
        />
      </div>
      <div className="remote-desktop-menu-divider" />
      <div className="remote-desktop-display-controls">
        {isRdp && (
          <>
            <span>{t.desktopWindowsScale}</span>
            <DropdownSelect
              ariaLabel={t.desktopWindowsScale}
              portalContainer={portalContainer}
              menuWidth="auto"
              disabled={!hasDisplaySettings || rdpScaleBusy || readOnly || resizeWaiting || (connected && !ready)}
              value={String(rdpScale)}
              options={[
                { value: '0', label: t.desktopWindowsScaleDefault },
                ...RDP_DESKTOP_SCALES.map((scale) => ({
                  value: String(scale),
                  label: formatMessage(t.desktopWindowsScalePercent, { scale: String(scale) })
                }))
              ]}
              onChange={(value) => onSelectRdpScale(Number(value))}
            />
          </>
        )}
        <span>{t.desktopFrameRate}</span>
        <DropdownSelect
          ariaLabel={t.desktopFrameRate}
          portalContainer={portalContainer}
          menuWidth="auto"
          disabled={!hasDisplaySettings || frameRateBusy}
          value={String(frameRate)}
          options={DESKTOP_FRAME_RATES.map((rate) => ({
            value: String(rate),
            label: formatMessage(t.desktopFrameRateLimit, { rate: String(rate) })
          }))}
          onChange={(value) => {
            const rate = DESKTOP_FRAME_RATES.find((option) => String(option) === value)
            if (rate) onSelectFrameRate(rate)
          }}
        />
      </div>
    </div>
  )
}
