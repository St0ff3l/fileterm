import addIcon from '../../../../../../assets/ui/icons/actions/material-add.svg?raw'
import addCommentIcon from '../../../../../../assets/ui/icons/actions/material-add_comment.svg?raw'
import adminPanelSettingsIcon from '../../../../../../assets/ui/icons/security/material-admin_panel_settings.svg?raw'
import appsIcon from '../../../../../../assets/ui/icons/navigation/material-apps.svg?raw'
import arrowBackIcon from '../../../../../../assets/ui/icons/navigation/material-arrow_back.svg?raw'
import arrowForwardIcon from '../../../../../../assets/ui/icons/navigation/material-arrow_forward.svg?raw'
import autoAwesomeIcon from '../../../../../../assets/ui/icons/system/material-auto_awesome.svg?raw'
import checkIcon from '../../../../../../assets/ui/icons/actions/material-check.svg?raw'
import chevronRightIcon from '../../../../../../assets/ui/icons/navigation/material-chevron_right.svg?raw'
import closeFullscreenIcon from '../../../../../../assets/ui/icons/navigation/close_fullscreen.svg?raw'
import closeIcon from '../../../../../../assets/ui/icons/navigation/material-close.svg?raw'
import cloudIcon from '../../../../../../assets/ui/icons/network/material-cloud.svg?raw'
import cloudSyncIcon from '../../../../../../assets/ui/icons/network/material-cloud_sync.svg?raw'
import dashboardIcon from '../../../../../../assets/ui/icons/navigation/material-dashboard.svg?raw'
import deleteIcon from '../../../../../../assets/ui/icons/actions/material-delete.svg?raw'
import deleteSweepIcon from '../../../../../../assets/ui/icons/actions/material-delete_sweep.svg?raw'
import descriptionIcon from '../../../../../../assets/ui/icons/files/material-description.svg?raw'
import dnsIcon from '../../../../../../assets/ui/icons/network/material-dns.svg?raw'
import downloadIcon from '../../../../../../assets/ui/icons/files/material-download.svg?raw'
import downloadingIcon from '../../../../../../assets/ui/icons/files/material-downloading.svg?raw'
import dragIndicatorIcon from '../../../../../../assets/ui/icons/actions/material-drag_indicator.svg?raw'
import editIcon from '../../../../../../assets/ui/icons/actions/material-edit.svg?raw'
import editNoteIcon from '../../../../../../assets/ui/icons/actions/material-edit_note.svg?raw'
import errorIcon from '../../../../../../assets/ui/icons/system/material-error.svg?raw'
import fingerprintIcon from '../../../../../../assets/ui/icons/security/material-fingerprint.svg?raw'
import fitScreenIcon from '../../../../../../assets/ui/icons/actions/material-fit_screen.svg?raw'
import folderIcon from '../../../../../../assets/ui/icons/files/material-folder.svg?raw'
import folderOpenIcon from '../../../../../../assets/ui/icons/files/material-folder_open.svg?raw'
import folderSharedIcon from '../../../../../../assets/ui/icons/files/material-folder_shared.svg?raw'
import forumIcon from '../../../../../../assets/ui/icons/system/material-forum.svg?raw'
import historyIcon from '../../../../../../assets/ui/icons/system/material-history.svg?raw'
import homeIcon from '../../../../../../assets/ui/icons/navigation/material-home.svg?raw'
import openInFullIcon from '../../../../../../assets/ui/icons/navigation/open_in_full.svg?raw'
import infoIcon from '../../../../../../assets/ui/icons/system/material-info.svg?raw'
import keyIcon from '../../../../../../assets/ui/icons/security/material-key.svg?raw'
import keyOffIcon from '../../../../../../assets/ui/icons/security/material-key_off.svg?raw'
import lockIcon from '../../../../../../assets/ui/icons/security/material-lock.svg?raw'
import moreHorizIcon from '../../../../../../assets/ui/icons/actions/material-more_horiz.svg?raw'
import openInNewIcon from '../../../../../../assets/ui/icons/navigation/material-open_in_new.svg?raw'
import paletteIcon from '../../../../../../assets/ui/icons/system/material-palette.svg?raw'
import previewIcon from '../../../../../../assets/ui/icons/system/material-preview.svg?raw'
import progressActivityIcon from '../../../../../../assets/ui/icons/system/material-progress_activity.svg?raw'
import refreshIcon from '../../../../../../assets/ui/icons/actions/material-refresh.svg?raw'
import restartAltIcon from '../../../../../../assets/ui/icons/actions/material-restart_alt.svg?raw'
import saveIcon from '../../../../../../assets/ui/icons/actions/material-save.svg?raw'
import saveAsIcon from '../../../../../../assets/ui/icons/actions/material-save_as.svg?raw'
import searchIcon from '../../../../../../assets/ui/icons/actions/material-search.svg?raw'
import settingsIcon from '../../../../../../assets/ui/icons/system/material-settings.svg?raw'
import settingsEthernetIcon from '../../../../../../assets/ui/icons/network/material-settings_ethernet.svg?raw'
import settingsSuggestIcon from '../../../../../../assets/ui/icons/system/material-settings_suggest.svg?raw'
import shieldIcon from '../../../../../../assets/ui/icons/security/material-shield.svg?raw'
import starIcon from '../../../../../../assets/ui/icons/system/material-star.svg?raw'
import stopIcon from '../../../../../../assets/ui/icons/actions/material-stop.svg?raw'
import systemUpdateAltIcon from '../../../../../../assets/ui/icons/system/material-system_update_alt.svg?raw'
import terminalIcon from '../../../../../../assets/ui/icons/network/material-terminal.svg?raw'
import translateIcon from '../../../../../../assets/ui/icons/system/material-translate.svg?raw'
import tuneIcon from '../../../../../../assets/ui/icons/system/material-tune.svg?raw'
import uploadFileIcon from '../../../../../../assets/ui/icons/files/material-upload_file.svg?raw'
import usbIcon from '../../../../../../assets/ui/icons/network/material-usb.svg?raw'
import visibilityIcon from '../../../../../../assets/ui/icons/security/material-visibility.svg?raw'
import visibilityOffIcon from '../../../../../../assets/ui/icons/security/material-visibility_off.svg?raw'
import { parseSvgIconAsset } from './svg-icon-asset'

const sources = {
  add: addIcon,
  add_comment: addCommentIcon,
  admin_panel_settings: adminPanelSettingsIcon,
  apps: appsIcon,
  arrow_back: arrowBackIcon,
  arrow_forward: arrowForwardIcon,
  auto_awesome: autoAwesomeIcon,
  check: checkIcon,
  chevron_right: chevronRightIcon,
  close: closeIcon,
  close_fullscreen: closeFullscreenIcon,
  cloud: cloudIcon,
  cloud_sync: cloudSyncIcon,
  dashboard: dashboardIcon,
  delete: deleteIcon,
  delete_sweep: deleteSweepIcon,
  description: descriptionIcon,
  dns: dnsIcon,
  download: downloadIcon,
  downloading: downloadingIcon,
  drag_indicator: dragIndicatorIcon,
  edit: editIcon,
  edit_note: editNoteIcon,
  error: errorIcon,
  fingerprint: fingerprintIcon,
  fit_screen: fitScreenIcon,
  folder: folderIcon,
  folder_open: folderOpenIcon,
  folder_shared: folderSharedIcon,
  forum: forumIcon,
  history: historyIcon,
  home: homeIcon,
  info: infoIcon,
  key: keyIcon,
  key_off: keyOffIcon,
  lock: lockIcon,
  more_horiz: moreHorizIcon,
  open_in_full: openInFullIcon,
  open_in_new: openInNewIcon,
  palette: paletteIcon,
  preview: previewIcon,
  progress_activity: progressActivityIcon,
  refresh: refreshIcon,
  restart_alt: restartAltIcon,
  save: saveIcon,
  save_as: saveAsIcon,
  search: searchIcon,
  settings: settingsIcon,
  settings_ethernet: settingsEthernetIcon,
  settings_suggest: settingsSuggestIcon,
  shield: shieldIcon,
  star: starIcon,
  stop: stopIcon,
  system_update_alt: systemUpdateAltIcon,
  terminal: terminalIcon,
  translate: translateIcon,
  tune: tuneIcon,
  upload_file: uploadFileIcon,
  usb: usbIcon,
  visibility: visibilityIcon,
  visibility_off: visibilityOffIcon
} as const

export type MaterialIconName = keyof typeof sources

export const MATERIAL_ICON_ASSETS = Object.fromEntries(
  Object.entries(sources).map(([name, source]) => [name, parseSvgIconAsset(source)])
) as Record<MaterialIconName, { viewBox: string; content: string }>
