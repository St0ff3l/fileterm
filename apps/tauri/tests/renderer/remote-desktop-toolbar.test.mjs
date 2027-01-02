import assert from 'node:assert/strict'
import { existsSync, readFileSync } from 'node:fs'
import { dirname, resolve } from 'node:path'
import test from 'node:test'
import { fileURLToPath } from 'node:url'
import vm from 'node:vm'
import * as filetermCore from '@fileterm/core'
import * as React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as jsxRuntime from 'react/jsx-runtime'
import ts from 'typescript'

const rendererRoot = fileURLToPath(new URL('../../src/renderer/', import.meta.url))
const cache = new Map()

function resolveRendererFile(fromDir, specifier) {
  const candidates = [
    resolve(fromDir, specifier),
    resolve(fromDir, `${specifier}.tsx`),
    resolve(fromDir, `${specifier}.ts`)
  ]
  const found = candidates.find((candidate) => existsSync(candidate))
  assert.ok(found, `Missing renderer file for ${specifier} from ${fromDir}`)
  return found
}

function loadRendererModule(fileOrRel, overrides = {}) {
  const file = fileOrRel.startsWith('/') ? fileOrRel : resolve(rendererRoot, fileOrRel)
  if (!Object.keys(overrides).length && cache.has(file)) return cache.get(file)
  const moduleExports = {}
  if (!Object.keys(overrides).length) cache.set(file, moduleExports)
  const compiled = ts.transpileModule(readFileSync(file, 'utf8'), {
    compilerOptions: {
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022,
      jsx: ts.JsxEmit.ReactJSX
    }
  }).outputText

  vm.runInNewContext(compiled, {
    exports: moduleExports,
    performance,
    window: globalThis,
    require(name) {
      if (name in overrides) return overrides[name]
      if (name === 'react') return React
      if (name === 'react/jsx-runtime') return jsxRuntime
      if (name === '@fileterm/core') return filetermCore
      if (name.endsWith('.css')) return {}
      if (name.endsWith('.svg?raw')) {
        return { __esModule: true, default: readFileSync(resolve(dirname(file), name.slice(0, -4)), 'utf8') }
      }
      if (name.startsWith('.')) {
        return loadRendererModule(resolveRendererFile(dirname(file), name), overrides)
      }
      throw new Error(`Unexpected module dependency: ${name} (from ${file})`)
    }
  })
  return moduleExports
}

const i18nStub = {
  t: {
    desktopFit: '适应窗口',
    desktopActual: '原大小（100%）',
    desktopActualShort: '原大小',
    desktopStretch: '拉伸铺满窗口',
    desktopStretchShort: '拉伸铺满',
    desktopDisplayMode: '本地缩放',
    desktopRemoteResolution: '远端分辨率',
    desktopKeepResolution: '保持当前分辨率',
    desktopFollowWindow: '随窗口改分辨率',
    desktopRemoteScale: '远端界面缩放',
    desktopRemoteScaleDefault: '自动',
    desktopRemoteScalePercent: '{scale}%',
    desktopFrameRate: '画面刷新上限',
    desktopFrameRateLimit: '最多 {rate} FPS',
    desktopGraphicsMode: '画质与帧率',
    desktopGraphicsModeQuality: '高清画质（清晰文字）',
    desktopGraphicsModeSmooth: '流畅优先（H.264 高帧率）',
    desktopControlCenter: '控制中心',
    desktopSessionStats: '会话统计',
    desktopStatsFrameRate: '画面更新帧率',
    desktopStatsFrameData: '本地画面数据量',
    desktopStatsFrameRead: '本地取帧耗时',
    desktopStatsFrameDraw: '本地绘制耗时',
    desktopClipboardMenu: '剪贴板',
    desktopSendText: '发送剪贴板文本',
    desktopReceiveText: '接收剪贴板文本',
    desktopTlsEncrypted: 'TLS 加密连接',
    desktopDisconnectedBadge: '未连接',
    desktopDisplayStatus: '远端 {size} · 窗口缩放 {scale}',
    desktopViewOnly: '只读',
    desktopTypeText: '输入文本',
    desktopShortcutsLocal: '快捷键：本地',
    desktopShortcutsRemote: '快捷键：远端',
    desktopShortcutsRemoteHint: '快捷键已转发至远程桌面。',
    desktopSendKeys: '发送按键',
    desktopCommonCombos: '常用组合键',
    desktopTypeClipboard: '将剪贴板按键输入',
    desktopSendKeysReservedHint: '系统保留组合键会被本机拦截。',
    desktopDynamicResize: '动态自适应',
    desktopFitResolutionOnReconnect: '按窗口分辨率重连',
    desktopActual1to1: '1:1 原始尺寸',
    desktopStretchFill: '拉伸填充',
    desktopResolutionPresets: '分辨率预设',
    desktopResolutionPresetsOnReconnect: '分辨率预设（重连应用）',
    desktopApply: '应用',
    desktopRetinaScale: 'Retina 高清缩放',
    desktopMultiMonitorLayout: '多显示器布局',
    desktopMonitorSingle: '单显示器',
    desktopMonitorDual: '双屏并排',
    desktopMonitorMatchLocal: '匹配本机显示器',
    desktopRdpAudio: 'RDP 音频',
    desktopMute: '静音',
    desktopUnmute: '取消静音',
    desktopSyncClipboard: '同步剪贴板',
    desktopPushLocalClipboard: '立即推送本机剪贴板',
    desktopRdpClipboardFiles: 'RDP 剪贴板文件',
    desktopChooseLocalFiles: '选择本地文件发送...',
    desktopClipboardFilesHint: '在远程复制文件后可在此下载。',
    desktopClipboardFilesReady: '已准备 {count} 个文件',
    desktopDownloadFile: '下载',
    desktopSharedFolders: '共享文件夹 (RDPDR)',
    desktopShareReadOnly: '只读',
    desktopShareAccepted: '服务端已接受',
    desktopShareRejected: '服务端拒绝 (0x{code})',
    desktopAddFolder: '添加文件夹',
    desktopRemoveFolder: '移除文件夹',
    desktopSharedFoldersEmpty: '将本机文件夹挂载为远程 Windows 桌面上的虚拟磁盘。',
    desktopSharedFoldersFooter: 'Windows：此电脑 → FileTerm 上的 <文件夹>。',
    desktopScreenshot: '截图',
    desktopCopyScreenshotPng: '复制 PNG 到剪贴板',
    desktopSaveScreenshotPng: '保存 PNG 截图',
    desktopReadOnlyMode: '只读模式',
    desktopMapCmdToCtrl: 'Cmd 映射为 Ctrl',
    desktopSettingsMenu: '设置',
    desktopFullscreen: '全屏',
    desktopExitFullscreen: '退出全屏',
    desktopReconnect: '重连',
    desktopDisconnect: '断开'
  },
  formatMessage: (template, values) => template.replace(/\{(\w+)\}/g, (_, key) => String(values[key] ?? ''))
}

const dropdownStub = {
  DropdownSelect: ({ ariaLabel, value, disabled }) =>
    React.createElement('span', { 'data-dropdown': ariaLabel, 'data-disabled': disabled ? 'true' : 'false' }, value)
}

const popoverMod = loadRendererModule('features/workspace/remote-desktop-toolbar-popover.tsx', {
  '../../i18n': i18nStub
})
const toolbarMod = loadRendererModule('features/workspace/remote-desktop-toolbar.tsx', {
  '../../i18n': i18nStub,
  '../../components/common/dropdown-select/dropdown-select': dropdownStub
})

const { RemoteDesktopToolbar } = toolbarMod
const { DesktopSessionStats, formatDesktopDataRate } = popoverMod

function createProps(overrides = {}) {
  return {
    tab: {
      id: 'tab-1',
      profileId: 'prof-1',
      title: 'Windows-Prod',
      sessionType: 'rdp',
      status: 'connected'
    },
    session: {
      connected: true,
      summary: '10.0.0.8'
    },
    active: true,
    ready: true,
    busyActions: new Set(),
    readOnly: false,
    displaySettings: {
      desktopViewMode: 'fit',
      desktopResolution: 'keep',
      rdpDesktopScale: 0,
      desktopFrameRate: 60,
      desktopRetinaScale: true,
      desktopMapCmdToCtrl: true,
      rdpMonitorLayout: 'single',
      rdpGraphicsMode: 'quality'
    },
    displayMode: 'fit',
    resolutionMode: 'keep',
    frameRate: 60,
    graphicsMode: 'quality',
    retinaScale: true,
    mapCmdToCtrl: true,
    monitorLayout: 'single',
    resizeWaiting: false,
    remote: { width: 2560, height: 1440 },
    remoteSize: '2560 × 1440',
    displayScale: '50%',
    fullscreenLabel: '全屏',
    isFullscreen: false,
    captureShortcuts: false,
    showShortcutHint: false,
    hostLatencyMs: 12,
    audioVolume: 100,
    audioMuted: false,
    syncClipboard: true,
    clipboardState: null,
    sharedFolders: [],
    shareStatus: [],
    showTextInput: false,
    textFormId: 'text-form-1',
    textTrigger: { current: null },
    counters: { current: { generation: 1, frames: 0, bytes: 0, readMs: null, drawMs: null } },
    openPanel: null,
    setOpenPanel: () => {},
    onToggleShortcutCapture: () => {},
    onDismissShortcutHint: () => {},
    onSendCombo: () => {},
    onTypeClipboard: () => {},
    onSelectDisplayMode: () => {},
    onSelectResolution: () => {},
    onApplyCustomResolution: () => {},
    onToggleRetina: () => {},
    onSelectMonitorLayout: () => {},
    onSelectRdpScale: () => {},
    onSelectGraphicsMode: () => {},
    onSelectFrameRate: () => {},
    onChangeAudioVolume: () => {},
    onToggleAudioMute: () => {},
    onToggleSyncClipboard: () => {},
    onSendClipboard: () => {},
    onReceiveClipboard: () => {},
    onPickClipboardFiles: () => {},
    onDownloadClipboardFile: () => {},
    onAddSharedFolder: () => {},
    onRemoveSharedFolder: () => {},
    onSetSharedFolderReadOnly: () => {},
    onCopyScreenshot: () => {},
    onSaveScreenshot: () => {},
    onToggleFullscreen: () => {},
    onToggleReadOnly: () => {},
    onToggleMapCmdToCtrl: () => {},
    onToggleTextInput: () => {},
    onReconnect: () => {},
    onDisconnect: () => {},
    ...overrides
  }
}

function namedButton(html, label) {
  const escapedLabel = label.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')
  const match = html.match(new RegExp(`<button(?=[^>]*aria-label="${escapedLabel}")[^>]*>`))
  assert.ok(match, `Missing button with aria-label ${label}`)
  return match[0]
}

function buttonContainingText(html, text) {
  const match = [...html.matchAll(/<button\b[^>]*>[\s\S]*?<\/button>/g)].find(([markup]) => markup.includes(text))
  assert.ok(match, `Missing button containing ${text}`)
  return match[0].slice(0, match[0].indexOf('>') + 1)
}

function menuButtonContainingText(html, text) {
  const match = [...html.matchAll(/<button\b[^>]*>[\s\S]*?<\/button>/g)].find(
    ([markup]) => markup.includes(text) && /<button\b[^>]*class="[^"]*remote-desktop-menu-item/.test(markup)
  )
  assert.ok(match, `Missing menu button containing ${text}`)
  return match[0].slice(0, match[0].indexOf('>') + 1)
}

function isDisabled(buttonMarkup) {
  return /\sdisabled(?:=|\s|>)/.test(buttonMarkup)
}

test('an in-flight toolbar action disables only its own control and keeps peer buttons stable', () => {
  const controlsHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'controls', busyActions: new Set(['retina-scale']) })
    )
  )
  assert.equal(isDisabled(namedButton(controlsHtml, 'Retina 高清缩放')), true)
  assert.equal(isDisabled(namedButton(controlsHtml, 'Cmd 映射为 Ctrl')), false)
  assert.equal(isDisabled(namedButton(controlsHtml, '重连')), false)
  assert.equal(isDisabled(namedButton(controlsHtml, '断开')), false)
  assert.match(controlsHtml, /data-dropdown="远端界面缩放" data-disabled="false"/)
  assert.match(controlsHtml, /data-dropdown="画质与帧率" data-disabled="false"/)
  assert.match(controlsHtml, /data-dropdown="画面刷新上限" data-disabled="false"/)

  const graphicsModeHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'controls', busyActions: new Set(['graphics-mode']) })
    )
  )
  assert.match(graphicsModeHtml, /data-dropdown="画质与帧率" data-disabled="true"/)
  assert.match(graphicsModeHtml, /data-dropdown="画面刷新上限" data-disabled="false"/)

  const scaleHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'controls', busyActions: new Set(['rdp-scale']) })
    )
  )
  assert.match(scaleHtml, /data-dropdown="远端界面缩放" data-disabled="true"/)
  assert.match(scaleHtml, /data-dropdown="画面刷新上限" data-disabled="false"/)
  assert.equal(isDisabled(namedButton(scaleHtml, '重连')), false)

  const frameRateHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'controls', busyActions: new Set(['frame-rate']) })
    )
  )
  assert.match(frameRateHtml, /data-dropdown="远端界面缩放" data-disabled="false"/)
  assert.match(frameRateHtml, /data-dropdown="画面刷新上限" data-disabled="true"/)
  assert.equal(isDisabled(namedButton(frameRateHtml, '重连')), false)

  const cmdHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'controls', busyActions: new Set(['map-cmd-to-ctrl']) })
    )
  )
  assert.equal(isDisabled(namedButton(cmdHtml, 'Cmd 映射为 Ctrl')), true)
  assert.equal(isDisabled(namedButton(cmdHtml, 'Retina 高清缩放')), false)
  assert.equal(isDisabled(namedButton(cmdHtml, '重连')), false)

  const resolutionHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'display', busyActions: new Set(['display-resolution']) })
    )
  )
  assert.equal(isDisabled(buttonContainingText(resolutionHtml, '1920×1080')), true)
  assert.equal(isDisabled(buttonContainingText(resolutionHtml, '适应窗口')), false)
  assert.equal(isDisabled(buttonContainingText(resolutionHtml, '双屏并排')), false)
  assert.equal(isDisabled(namedButton(resolutionHtml, '重连')), false)

  const displayModeHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'display', busyActions: new Set(['display-mode']) })
    )
  )
  assert.equal(isDisabled(menuButtonContainingText(displayModeHtml, '适应窗口')), true)
  assert.equal(isDisabled(buttonContainingText(displayModeHtml, '1920×1080')), false)
  assert.equal(isDisabled(menuButtonContainingText(displayModeHtml, '双屏并排')), false)

  const monitorLayoutHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'display', busyActions: new Set(['monitor-layout']) })
    )
  )
  assert.equal(isDisabled(menuButtonContainingText(monitorLayoutHtml, '双屏并排')), true)
  assert.equal(isDisabled(menuButtonContainingText(monitorLayoutHtml, '适应窗口')), false)
  assert.equal(isDisabled(buttonContainingText(monitorLayoutHtml, '1920×1080')), false)

  const fullscreenHtml = renderToStaticMarkup(
    React.createElement(RemoteDesktopToolbar, createProps({ busyActions: new Set(['fullscreen']) }))
  )
  assert.equal(isDisabled(namedButton(fullscreenHtml, '全屏')), true)
  assert.equal(isDisabled(namedButton(fullscreenHtml, '重连')), false)

  const screenshotHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'screenshot', busyActions: new Set(['screenshot']) })
    )
  )
  assert.match(screenshotHtml, /复制 PNG 到剪贴板/)
  assert.equal((screenshotHtml.match(/class="remote-desktop-menu-item" disabled=""/g) ?? []).length, 2)
  assert.equal(isDisabled(namedButton(screenshotHtml, '截图')), false)
  assert.equal(isDisabled(namedButton(screenshotHtml, '重连')), false)

  const foldersHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'folders', busyActions: new Set(['shared-folders']) })
    )
  )
  assert.equal(isDisabled(buttonContainingText(foldersHtml, '添加文件夹')), true)
  assert.equal(isDisabled(namedButton(foldersHtml, '共享文件夹 (RDPDR)')), false)

  const clipboardHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'clipboard', busyActions: new Set(['clipboard-push']) })
    )
  )
  assert.equal(isDisabled(buttonContainingText(clipboardHtml, '立即推送本机剪贴板')), true)
  assert.equal(isDisabled(buttonContainingText(clipboardHtml, '接收剪贴板文本')), false)
  assert.equal(isDisabled(namedButton(clipboardHtml, '同步剪贴板')), false)
  assert.equal(isDisabled(namedButton(clipboardHtml, '截图')), false)

  const typeClipboardHtml = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({ openPanel: 'keys', busyActions: new Set(['clipboard-text']) })
    )
  )
  assert.equal(isDisabled(buttonContainingText(typeClipboardHtml, 'Ctrl + Alt + Del')), false)
  assert.equal(isDisabled(buttonContainingText(typeClipboardHtml, '将剪贴板按键输入')), true)

  const connectionHtml = renderToStaticMarkup(
    React.createElement(RemoteDesktopToolbar, createProps({ busyActions: new Set(['connection']) }))
  )
  assert.equal(isDisabled(namedButton(connectionHtml, '重连')), true)
  assert.equal(isDisabled(namedButton(connectionHtml, '断开')), true)
  assert.equal(isDisabled(namedButton(connectionHtml, '剪贴板')), false)
})

test('shared folders show separate server replies, xrdp aliases, and per-folder read-only switches', () => {
  const html = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({
        openPanel: 'folders',
        sharedFolders: [
          { id: '1', name: 'Projects', shortName: 'PROJECT', path: '/a/Projects', readOnly: true },
          { id: '2', name: 'Projects_2', shortName: 'S000001', path: '/b/Projects', readOnly: false }
        ],
        shareStatus: [
          { folderId: '1', state: 'accepted', code: null },
          { folderId: '2', state: 'rejected', code: 0xc0000022 }
        ]
      })
    )
  )
  assert.match(html, /服务端已接受/)
  assert.match(html, /服务端拒绝 \(0xC0000022\)/)
  assert.match(html, /xrdp: PROJECT/)
  assert.match(html, /xrdp: S000001/)
  assert.match(namedButton(html, '只读: Projects'), /aria-checked="true"/)
  assert.match(namedButton(html, '只读: Projects_2'), /aria-checked="false"/)
})

test('connected RDP toolbar renders grouped identity, shortcut capture, menus, and right utility icons', () => {
  const html = renderToStaticMarkup(React.createElement(RemoteDesktopToolbar, createProps()))
  assert.doesNotMatch(html, /remote-desktop-status-dot/)
  assert.match(html, /app-icon-rdp/)
  assert.match(html, />RDP</)
  assert.doesNotMatch(html, />Windows-Prod</)
  assert.match(html, /app-icon-lock/)
  assert.match(html, /2560×1440 · 50%/)
  assert.match(html, /快捷键：本地/)
  assert.match(html, /发送按键/)
  assert.match(html, /输入文本/)
  assert.match(html, /remote-desktop-telemetry-trigger is-live/)
  assert.match(html, /12ms/)
  assert.match(html, /aria-label="共享文件夹 \(RDPDR\)"/)
  assert.match(html, /aria-label="RDP 音频"/)
  assert.match(html, /aria-label="剪贴板"/)
  assert.match(html, /aria-label="设置"/)
  assert.match(html, /aria-label="截图"/)
  assert.match(html, /aria-label="全屏"/)
  assert.match(html, /aria-label="重连"/)
  assert.match(html, /app-icon-power/)
})

test('a connected Standard RDP session never claims TLS or offers redirection after a profile edit', () => {
  const session = { connected: true, rdpStandardSecurity: true }
  const render = (openPanel) =>
    renderToStaticMarkup(React.createElement(RemoteDesktopToolbar, createProps({ session, openPanel })))
  const stats = render('stats')
  assert.match(stats, />RC4</)
  assert.doesNotMatch(stats, /TLS|app-icon-lock|aria-label="(?:剪贴板|共享文件夹 \(RDPDR\)|RDP 音频)"/)
  assert.doesNotMatch(render('controls'), /data-dropdown="画质与帧率"/)
  const tls = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({
        session: { connected: true, rdpStandardSecurity: false },
        displaySettings: { rdpStandardSecurity: true },
        openPanel: 'stats'
      })
    )
  )
  assert.match(tls, /TLS/)
  assert.doesNotMatch(tls, /RC4/)
})

test('VNC toolbar omits TLS lock, shared folders, and RDP audio while keeping clipboard and screenshot', () => {
  const html = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({
        tab: { id: 'tab-2', profileId: 'prof-2', title: 'mac-mini-vnc', sessionType: 'vnc', status: 'connected' }
      })
    )
  )
  assert.match(html, /app-icon-vnc/)
  assert.match(html, />VNC</)
  assert.doesNotMatch(html, /app-icon-lock/)
  assert.doesNotMatch(html, /aria-label="共享文件夹 \(RDPDR\)"/)
  assert.doesNotMatch(html, /aria-label="RDP 音频"/)
  assert.match(html, /aria-label="剪贴板"/)
  assert.match(html, /aria-label="截图"/)
})

test('all toolbar popovers render their expected controls and menus when opened', () => {
  const statsHtml = renderToStaticMarkup(React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'stats' })))
  assert.match(statsHtml, /remote-desktop-popover is-align-end remote-desktop-stats-popover/)
  assert.match(statsHtml, /remote-desktop-stats-card/)

  const keysHtml = renderToStaticMarkup(React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'keys' })))
  assert.match(keysHtml, /Ctrl \+ Alt \+ Del/)
  assert.match(keysHtml, /PrintScreen/)
  assert.match(keysHtml, /将剪贴板按键输入/)

  const displayHtml = renderToStaticMarkup(
    React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'display' }))
  )
  assert.match(displayHtml, /动态自适应/)
  assert.match(displayHtml, /2560×1440/)
  assert.match(displayHtml, /多显示器布局/)

  const audioHtml = renderToStaticMarkup(React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'audio' })))
  assert.match(audioHtml, /RDP 音频/)
  assert.match(audioHtml, /静音/)

  const foldersHtml = renderToStaticMarkup(
    React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'folders' }))
  )
  assert.match(foldersHtml, /共享文件夹 \(RDPDR\)/)
  assert.match(foldersHtml, /添加文件夹/)

  const clipboardHtml = renderToStaticMarkup(
    React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'clipboard' }))
  )
  assert.match(clipboardHtml, /同步剪贴板/)
  assert.match(clipboardHtml, /立即推送本机剪贴板/)
  assert.match(clipboardHtml, /选择本地文件发送/)

  const controlsHtml = renderToStaticMarkup(
    React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'controls' }))
  )
  assert.match(controlsHtml, /只读模式/)
  assert.match(controlsHtml, /Retina 高清缩放/)
  assert.match(controlsHtml, /Cmd 映射为 Ctrl/)

  const screenshotHtml = renderToStaticMarkup(
    React.createElement(RemoteDesktopToolbar, createProps({ openPanel: 'screenshot' }))
  )
  assert.match(screenshotHtml, /复制 PNG 到剪贴板/)
  assert.match(screenshotHtml, /保存 PNG 截图/)
})

test('TLS compatibility shows that resolution is applied by reconnecting', () => {
  const html = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({
        openPanel: 'display',
        resolutionMode: 'keep',
        session: { connected: true, rdpResizeOnReconnect: true }
      })
    )
  )
  assert.match(html, /按窗口分辨率重连/)
  assert.match(html, /分辨率预设（重连应用）/)
  assert.doesNotMatch(html, /动态自适应/)
})

test('disconnected toolbar renders standalone ghost reconnect icon button without disconnect power trigger', () => {
  const html = renderToStaticMarkup(
    React.createElement(
      RemoteDesktopToolbar,
      createProps({
        tab: { id: 'tab-1', profileId: 'prof-1', title: 'Windows-Prod', sessionType: 'rdp', status: 'disconnected' },
        session: { connected: false, summary: '' },
        ready: false
      })
    )
  )
  assert.match(html, /remote-desktop-tool/)
  assert.match(html, /aria-label="重连"/)
  assert.doesNotMatch(html, /ft-btn--primary/)
  assert.doesNotMatch(html, /remote-desktop-reconnect-btn/)
  assert.doesNotMatch(html, /app-icon-power/)
})

test('DesktopSessionStats and formatDesktopDataRate format throughput, fps, latencies, and protocol badge', () => {
  assert.equal(formatDesktopDataRate(512.34), '512.3 KiB/s')
  assert.equal(formatDesktopDataRate(2048), '2.0 MiB/s')

  const html = renderToStaticMarkup(
    React.createElement(DesktopSessionStats, {
      sample: { fps: 59.84, kibPerSecond: 1536, readMs: 1.2, drawMs: 3.4 },
      connected: true,
      protocol: 'rdp',
      resolution: '2560 × 1440',
      scale: '100%',
      limit: 60
    })
  )
  assert.match(html, /59\.8 FPS/)
  assert.match(html, /1\.5 MiB\/s/)
  assert.match(html, /1\.2 ms/)
  assert.match(html, /3\.4 ms/)
  assert.match(html, /RDP · 60 FPS/)
  assert.match(html, /app-icon-lock/)
})

test('the native RDP folder picker receives the originating tab and profile', async () => {
  const calls = []
  const { addRdpSharedFolder } = loadRendererModule('../bridge/tauri-api.ts', {
    '@tauri-apps/api/core': { invoke: (command, args) => calls.push([command, { ...args }]) },
    '@tauri-apps/api/window': {},
    './events/subscriptions': {},
    './events/terminal-output': {},
    './runtime-metadata': {},
    './shared-api': {}
  })
  await addRdpSharedFolder('profile-1', 'desk-2')
  assert.deepEqual(calls, [['app_add_rdp_shared_folder', { profileId: 'profile-1', tabId: 'desk-2' }]])
})
