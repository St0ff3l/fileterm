import {
  DESKTOP_FRAME_RATES,
  RDP_DESKTOP_SCALES,
  RDP_GRAPHICS_MODES,
  type DesktopFrameRate,
  type RdpGraphicsMode
} from '@fileterm/core'
import { DropdownSelect } from '../../components/common/dropdown-select/dropdown-select'
import { ToggleSwitch } from '../../components/common/toggle-switch/toggle-switch'
import { formatMessage, t } from '../../i18n'
import { AppIcon } from '../common/app-icon'

/**
 * Compact settings popover panel for remote desktop input, scaling, graphics mode, and frame rate.
 */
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
  graphicsModeBusy,
  frameRateBusy,
  rdpScale,
  graphicsMode,
  frameRate,
  resizeWaiting,
  hasDisplaySettings,
  onToggleReadOnly,
  onToggleRetina,
  onToggleMapCmdToCtrl,
  onSelectRdpScale,
  onSelectGraphicsMode,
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
  graphicsModeBusy: boolean
  frameRateBusy: boolean
  rdpScale: number
  graphicsMode?: RdpGraphicsMode
  frameRate: DesktopFrameRate
  resizeWaiting: boolean
  hasDisplaySettings: boolean
  onToggleReadOnly: (next: boolean) => void
  onToggleRetina: (next: boolean) => void
  onToggleMapCmdToCtrl: (next: boolean) => void
  onSelectRdpScale: (scale: number) => void
  onSelectGraphicsMode: (mode: RdpGraphicsMode) => void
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
            <span>{t.desktopRemoteScale}</span>
            <DropdownSelect
              ariaLabel={t.desktopRemoteScale}
              portalContainer={portalContainer}
              menuWidth="auto"
              disabled={!hasDisplaySettings || rdpScaleBusy || readOnly || resizeWaiting || (connected && !ready)}
              value={String(rdpScale)}
              options={[
                { value: '0', label: t.desktopRemoteScaleDefault },
                ...RDP_DESKTOP_SCALES.map((scale) => ({
                  value: String(scale),
                  label: formatMessage(t.desktopRemoteScalePercent, { scale: String(scale) })
                }))
              ]}
              onChange={(value) => onSelectRdpScale(Number(value))}
            />
          </>
        )}
        {isRdp && graphicsMode && (
          <>
            <span>{t.desktopGraphicsMode}</span>
            <DropdownSelect
              ariaLabel={t.desktopGraphicsMode}
              portalContainer={portalContainer}
              menuWidth="auto"
              disabled={!hasDisplaySettings || graphicsModeBusy}
              value={graphicsMode}
              options={RDP_GRAPHICS_MODES.map((mode) => ({
                value: mode,
                label: mode === 'smooth' ? t.desktopGraphicsModeSmooth : t.desktopGraphicsModeQuality
              }))}
              onChange={(value) => {
                if (value === 'quality' || value === 'smooth') onSelectGraphicsMode(value)
              }}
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
