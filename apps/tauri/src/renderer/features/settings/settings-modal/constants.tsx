import { useEffect, useState } from 'react'
import type { MaterialIconName } from '../../../components/common/material-icon/material-icon'
import {
  type AiProviderDraft,
  type AiProviderKind,
  type AiProviderSummary,
  type ConnectionProfile,
  type LocalTerminalPlatform,
  type LocalTerminalShellOption,
  type OverviewSectionId,
  type TerminalAnsiColorName
} from '@fileterm/core'
export {
  THEME_PRESETS,
  findMatchingThemePreset,
  sameThemeConfig,
  findSavedThemeForConfig,
  themeBaseIdForConfig,
  type ThemePresetFamily,
  type ThemePresetVariant
} from '../../../app/theme-presets'
import { type LocaleMessages } from '../../../i18n'
import { type WebLoginStatus } from '../../../../bridge/web-login'
import { type AppIconName } from '../../common/app-icon'

export type SettingsTab =
  | 'web-login'
  | 'ai'
  | 'agent'
  | 'connections'
  | 'interface'
  | 'workspace-mode'
  | 'local-terminal'
  | 'shortcuts'
  | 'security'
  | 'sync'
  | 'updates'
  | 'logs'
  | 'language'
  | 'about'

export function isWebLoginTabAvailable(isDesktop: boolean, webLoginStatus: WebLoginStatus | null): boolean {
  return !isDesktop && webLoginStatus !== null
}

export type SyncFeedback = {
  kind: 'success' | 'error'
  message: string
}

export type AiFeedback = {
  kind: 'success' | 'error'
  message: string
}

export type SettingsSidebarItem = {
  tab: SettingsTab
  labelKey: keyof LocaleMessages
} & ({ materialIcon: MaterialIconName; appIcon?: never } | { appIcon: AppIconName; materialIcon?: never })

export const SETTINGS_SIDEBAR_ITEMS: SettingsSidebarItem[] = [
  { tab: 'web-login', labelKey: 'webLoginSettings', appIcon: 'shield-check' },
  { tab: 'interface', labelKey: 'interfaceSettings', materialIcon: 'palette' },
  { tab: 'workspace-mode', labelKey: 'workspaceMode', appIcon: 'workspace-mode' },
  { tab: 'local-terminal', labelKey: 'terminalSettings', appIcon: 'terminal-file' },
  { tab: 'shortcuts', labelKey: 'shortcutSettings', appIcon: 'keyboard' },
  { tab: 'ai', labelKey: 'aiSettings', materialIcon: 'auto_awesome' },
  { tab: 'agent', labelKey: 'agentMcpSettings', appIcon: 'terminal-file' },
  { tab: 'connections', labelKey: 'connectionDefaults', materialIcon: 'settings_ethernet' },
  { tab: 'security', labelKey: 'securitySettings', appIcon: 'shield-check' },
  { tab: 'sync', labelKey: 'configSync', materialIcon: 'cloud_sync' },
  { tab: 'updates', labelKey: 'appUpdates', materialIcon: 'system_update_alt' },
  { tab: 'logs', labelKey: 'logsSettings', appIcon: 'log' },
  { tab: 'language', labelKey: 'languageSidebarLabel', materialIcon: 'translate' },
  { tab: 'about', labelKey: 'aboutSettings', materialIcon: 'info' }
]

export const SETTINGS_TAB_SEARCH_TERMS: Record<SettingsTab, string> = {
  'web-login': 'docker web login username password 登录 账号 用户名 密码',
  interface:
    'appearance theme follow system 跟随系统 浅色 深色 color font ui window startup size menu bar tray icon macos layout tab tabs host group row compact height titlebar file panel file icon theme fileterm monochrome jetbrains version control git svn 外观 界面 主题 颜色 字体 窗口 启动 大小 菜单栏 托盘 图标 布局 标签 标签页 二级 主机 分组 单行 紧凑 高度 标题栏 文件区域 文件图标主题 版本控制 版本控制图标主题 单色 彩色',
  'workspace-mode':
    'work mode workspace mode standard mode server management multi-server overview recent connections quick actions 默认模式 多服务器管理模式 概览内容 连接统计 最近使用 所有连接 快速操作',
  'local-terminal':
    'terminal display renderer dom webgl font weight zoom scrollback unlimited mouse copy on select right-click paste local shell powershell pwsh bash zsh fish nushell 终端显示 渲染器 字重 终端缩放 回看行数 不限行数 鼠标 左键 选中复制 右键粘贴 本地终端 本地 Shell',
  shortcuts:
    'shortcuts keyboard hotkeys tab close quit copy paste split zoom cmd ctrl 快捷键 键盘 切换 标签页 终端 新建 关闭 退出 分屏 缩放 复制 粘贴 查找',
  ai: 'ai provider model api key openai anthropic 模型 服务 密钥',
  agent: 'agent mcp cli command tool automation 代理 命令 工具',
  connections:
    'autocomplete completion suggestions 命令 补全 候选 connection ssh sftp ftp telnet reconnect resource monitor sftp download sftp read-ahead concurrent 连接 默认值 重连 监控 下载 sftp 并发预读',
  security: 'security session lock password backup credentials safe 安全 会话 锁屏 密码 备份 凭据',
  sync: 'sync webdav s3 backup cloud configuration 同步 备份 云端',
  updates: 'update release version beta stable route proxy mirror 更新 版本 发布 线路 代理 测速',
  logs: 'log diagnostics category performance ssh monitoring transfer 日志 诊断 分类 开关 性能 监控 传输',
  language: 'language locale chinese english 中文 英文 语言',
  about: 'about fileterm system platform version license open source fig 关于 系统 平台 版本 许可 开源'
}

export const THEME_HEX_COLOR_PATTERN = /^#(?:[\da-f]{3,4}|[\da-f]{6}|[\da-f]{8})$/i
export const FILETERM_CLI_SKILL_URL = 'https://github.com/St0ff3l/fileterm/blob/main/docs/fileterm-cli.md'

export const ANSI_COLOR_NAMES: TerminalAnsiColorName[] = [
  'black',
  'red',
  'green',
  'yellow',
  'blue',
  'magenta',
  'cyan',
  'white',
  'brightBlack',
  'brightRed',
  'brightGreen',
  'brightYellow',
  'brightBlue',
  'brightMagenta',
  'brightCyan',
  'brightWhite'
]

export const ANSI_COLOR_LABELS: Record<TerminalAnsiColorName, string> = {
  black: 'Black',
  red: 'Red',
  green: 'Green',
  yellow: 'Yellow',
  blue: 'Blue',
  magenta: 'Magenta',
  cyan: 'Cyan',
  white: 'White',
  brightBlack: 'Bright Black',
  brightRed: 'Bright Red',
  brightGreen: 'Bright Green',
  brightYellow: 'Bright Yellow',
  brightBlue: 'Bright Blue',
  brightMagenta: 'Bright Magenta',
  brightCyan: 'Bright Cyan',
  brightWhite: 'Bright White'
}

export const LOCAL_TERMINAL_SHELL_CONFIGS: Array<{
  platform: LocalTerminalPlatform
  labelKey: 'localTerminalShellWindows' | 'localTerminalShellMacos' | 'localTerminalShellLinux'
  hintKey: 'localTerminalShellWindowsHint' | 'localTerminalShellMacosHint' | 'localTerminalShellLinuxHint'
  placeholder: string
}> = [
  {
    platform: 'win32',
    labelKey: 'localTerminalShellWindows',
    hintKey: 'localTerminalShellWindowsHint',
    placeholder: 'pwsh.exe'
  },
  {
    platform: 'darwin',
    labelKey: 'localTerminalShellMacos',
    hintKey: 'localTerminalShellMacosHint',
    placeholder: '/bin/zsh'
  },
  {
    platform: 'linux',
    labelKey: 'localTerminalShellLinux',
    hintKey: 'localTerminalShellLinuxHint',
    placeholder: '/bin/bash'
  }
]

export function localTerminalShellOptionsFor(detectedOptions: LocalTerminalShellOption[]) {
  const options = detectedOptions.map((option) => ({
    shell: option.shell,
    label: `${option.label} · ${option.path}`
  }))
  const seen = new Set<string>()
  return options
    .filter((option) => {
      if (seen.has(option.shell)) return false
      seen.add(option.shell)
      return true
    })
    .map((option) => ({ value: option.shell, label: option.label }))
}

export function createCustomThemeId() {
  const randomId = typeof crypto !== 'undefined' && typeof crypto.randomUUID === 'function' ? crypto.randomUUID() : null
  return `custom-${randomId ?? `${Date.now()}-${Math.random().toString(36).slice(2, 10)}`}`
}

export function toColorInputValue(value: unknown) {
  if (typeof value !== 'string') return '#000000'
  const normalized = value.trim()
  if (/^#[\da-f]{6}$/i.test(normalized)) return normalized
  if (/^#[\da-f]{8}$/i.test(normalized)) return normalized.slice(0, 7)
  if (/^#[\da-f]{3}$/i.test(normalized)) {
    return `#${normalized
      .slice(1)
      .split('')
      .map((part) => `${part}${part}`)
      .join('')}`
  }
  if (/^#[\da-f]{4}$/i.test(normalized)) {
    return `#${normalized
      .slice(1, 4)
      .split('')
      .map((part) => `${part}${part}`)
      .join('')}`
  }
  return '#000000'
}

export function ThemeColorField({
  label,
  value,
  onChange
}: {
  label: string
  value: string | undefined | null
  onChange(value: string): void
}) {
  const safeValue = typeof value === 'string' ? value : '#000000'
  const [draft, setDraft] = useState(safeValue)

  useEffect(() => {
    setDraft(safeValue)
  }, [safeValue])

  return (
    <label className="theme-color-field">
      <span className="theme-color-field-label">{label}</span>
      <span className="theme-color-field-control">
        <input
          aria-label={label}
          className="theme-color-picker"
          onChange={(event) => onChange(event.target.value.toUpperCase())}
          type="color"
          value={toColorInputValue(safeValue)}
        />
        <input
          aria-label={`${label} HEX`}
          className="theme-color-text"
          onBlur={() => setDraft(safeValue)}
          onChange={(event) => {
            const nextValue = event.target.value ?? ''
            setDraft(nextValue)
            if (THEME_HEX_COLOR_PATTERN.test(nextValue.trim())) {
              onChange(nextValue.trim().toUpperCase())
            }
          }}
          spellCheck={false}
          value={draft}
        />
      </span>
    </label>
  )
}

export function sameOverviewSectionOrder(left: OverviewSectionId[], right: OverviewSectionId[]) {
  return left.length === right.length && left.every((sectionId, index) => sectionId === right[index])
}

export const DEFAULT_MODELS_BY_KIND: Record<AiProviderKind, string[]> = {
  'openai-compatible-chat': [
    'deepseek-flash',
    'deepseek-v4-pro',
    'kimi-k3.1-pro',
    'kimi-k3.1-pro-highspeed',
    'kimi-k3',
    'glm-5.3-flash',
    'glm-5.3-flashx',
    'glm-5.2',
    'glm-5.1',
    'glm-5',
    'glm-4.7',
    'doubao-seed-evolving',
    'doubao-seed-2-1-pro-260915',
    'doubao-seed-2-1-lite-260915',
    'doubao-seed-2-1-turbo-260628'
  ],
  'openai-responses': [
    'gpt-6.2-astra',
    'gpt-6.2-sol',
    'gpt-6.1-terra',
    'gpt-6-luna',
    'gpt-5.6',
    'gpt-5.6-sol',
    'gpt-5.6-terra',
    'gpt-5.6-luna',
    'gpt-5.5',
    'gpt-5.5-pro',
    'gpt-5.4',
    'gpt-5.4-pro',
    'gpt-5.4-mini',
    'gpt-5.3-codex',
    'gpt-5.2'
  ],
  'anthropic-messages': [
    'claude-fable-5-2',
    'claude-opus-5-5',
    'claude-sonnet-5-5',
    'claude-haiku-5-5',
    'claude-fable-5',
    'claude-opus-5',
    'claude-opus-4-8',
    'claude-opus-4-7',
    'claude-opus-4-6',
    'claude-opus-4-5-20251101',
    'claude-sonnet-5',
    'claude-sonnet-4-6',
    'claude-sonnet-4-5-20250929',
    'claude-haiku-4-5-20251001'
  ]
}

export function createAiProviderDraft(isDefault = true): AiProviderDraft {
  return {
    name: '',
    kind: 'openai-compatible-chat',
    baseUrl: '',
    model: '',
    modelCapabilities: {},
    enabled: true,
    isDefault,
    allowNoAuth: false,
    allowInsecureHttp: false
  }
}

export type AiProviderPreset = {
  id: string
  // Stable translation key suffix, resolved via `t.aiSettingsPreset_<id>`.
  labelKey: keyof LocaleMessages
  draft: {
    name: string
    kind: AiProviderKind
    baseUrl: string
    model: string
    // When non-empty, the form offers these as suggestions while still keeping
    // manual model ID entry as the primary path.
    models?: string[]
    allowNoAuth: boolean
    allowInsecureHttp: boolean
  }
}

// Curated provider presets aligned with cc-switch's common defaults so users
// can fill the form with one click instead of looking up Base URL / model IDs.
export const AI_PROVIDER_PRESETS: AiProviderPreset[] = [
  {
    id: 'anthropic-official',
    labelKey: 'aiSettingsPreset_anthropicOfficial',
    draft: {
      name: 'Anthropic',
      kind: 'anthropic-messages',
      baseUrl: 'https://api.anthropic.com/v1',
      model: 'claude-opus-5-5',
      models: [
        'claude-fable-5-2',
        'claude-opus-5-5',
        'claude-sonnet-5-5',
        'claude-haiku-5-5',
        'claude-fable-5',
        'claude-opus-5',
        'claude-opus-4-8',
        'claude-opus-4-7',
        'claude-opus-4-6',
        'claude-opus-4-5-20251101',
        'claude-sonnet-5',
        'claude-sonnet-4-6',
        'claude-sonnet-4-5-20250929',
        'claude-haiku-4-5-20251001'
      ],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'openai-responses',
    labelKey: 'aiSettingsPreset_openaiResponses',
    draft: {
      name: 'OpenAI Responses',
      kind: 'openai-responses',
      baseUrl: 'https://api.openai.com/v1',
      model: 'gpt-6.2-sol',
      models: [
        'gpt-6.2-astra',
        'gpt-6.2-sol',
        'gpt-6.1-terra',
        'gpt-6-luna',
        'gpt-5.6',
        'gpt-5.6-sol',
        'gpt-5.6-terra',
        'gpt-5.6-luna',
        'gpt-5.5',
        'gpt-5.5-pro',
        'gpt-5.4',
        'gpt-5.4-pro',
        'gpt-5.4-mini',
        'gpt-5.3-codex',
        'gpt-5.2',
        'o3'
      ],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'deepseek-chat',
    labelKey: 'aiSettingsPreset_deepseekChat',
    draft: {
      name: 'DeepSeek',
      kind: 'openai-compatible-chat',
      baseUrl: 'https://api.deepseek.com',
      model: 'deepseek-flash',
      models: ['deepseek-flash', 'deepseek-v4-pro'],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'kimi-moonshot',
    labelKey: 'aiSettingsPreset_kimiMoonshot',
    draft: {
      name: 'Kimi (Moonshot)',
      kind: 'openai-compatible-chat',
      baseUrl: 'https://api.moonshot.ai/v1',
      model: 'kimi-k3.1-pro',
      models: ['kimi-k3.1-pro', 'kimi-k3.1-pro-highspeed', 'kimi-k3'],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'glm-zhipu',
    labelKey: 'aiSettingsPreset_glmZhipu',
    draft: {
      name: 'GLM (智谱)',
      kind: 'openai-compatible-chat',
      baseUrl: 'https://open.bigmodel.cn/api/paas/v4',
      model: 'glm-5.3-flash',
      models: [
        'glm-5.3-flash',
        'glm-5.3-flashx',
        'glm-5.2',
        'glm-5.1',
        'glm-5-turbo',
        'glm-5',
        'glm-5v-turbo',
        'glm-4.7',
        'glm-4.6',
        'glm-4.6v',
        'glm-4.6v-flash',
        'glm-4.1v-thinking-flashx',
        'glm-4.1v-thinking-flash',
        'glm-4.5-air',
        'glm-4.5-airx',
        'glm-4.5-flash',
        'glm-4v-flash',
        'glm-ocr'
      ],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'volcengine-ark',
    labelKey: 'aiSettingsPreset_volcengineArk',
    draft: {
      name: '火山方舟 (Ark)',
      kind: 'openai-compatible-chat',
      baseUrl: 'https://ark.cn-beijing.volces.com/api/v3',
      model: 'doubao-seed-2-1-pro-260915',
      models: [
        'doubao-seed-evolving',
        'doubao-seed-2-1-pro-260915',
        'doubao-seed-2-1-lite-260915',
        'doubao-seed-2-1-pro-260628',
        'doubao-seed-2-1-turbo-260628',
        'doubao-seed-2-0-lite-260428'
      ],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'siliconflow',
    labelKey: 'aiSettingsPreset_siliconflow',
    draft: {
      name: '硅基流动 (SiliconFlow)',
      kind: 'openai-compatible-chat',
      baseUrl: 'https://api.siliconflow.cn/v1',
      // SiliconFlow's model directory changes independently of FileTerm.
      // Keep these as suggestions only; the input above accepts any current ID.
      model: 'deepseek-ai/DeepSeek-V4.1-Flash',
      models: [
        'deepseek-ai/DeepSeek-V4.1-Flash',
        'deepseek-ai/DeepSeek-V3.2',
        'deepseek-ai/DeepSeek-V3.1-Terminus',
        'deepseek-ai/DeepSeek-R1',
        'moonshotai/Kimi-K2.7-Code',
        'moonshotai/Kimi-K2.6',
        'zai-org/GLM-5.1',
        'Qwen/Qwen3-VL-235B-A22B-Instruct'
      ],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'aiapi-network',
    labelKey: 'aiSettingsPreset_aiapiNetwork',
    draft: {
      name: 'AI API (aiapi.network)',
      kind: 'openai-compatible-chat',
      baseUrl: 'https://api.aiapi.network/v1',
      model: 'glm-5.3-flash',
      models: ['glm-5.3-flash', 'glm-5.4', 'gpt-6.1-terra'],
      allowNoAuth: false,
      allowInsecureHttp: false
    }
  },
  {
    id: 'ollama-local',
    labelKey: 'aiSettingsPreset_ollamaLocal',
    draft: {
      name: 'Ollama (本地)',
      kind: 'openai-compatible-chat',
      baseUrl: 'http://127.0.0.1:11434/v1',
      model: '',
      allowNoAuth: true,
      allowInsecureHttp: true
    }
  },
  {
    id: 'lm-studio-local',
    labelKey: 'aiSettingsPreset_lmStudioLocal',
    draft: {
      name: 'LM Studio (本地)',
      kind: 'openai-compatible-chat',
      baseUrl: 'http://127.0.0.1:1234/v1',
      model: '',
      allowNoAuth: true,
      allowInsecureHttp: true
    }
  }
]

const MANUAL_CAPABILITY_PRESET_IDS = new Set(['ollama-local', 'lm-studio-local'])

/** Local and custom sources keep the detailed per-model capability editor. */
export function isAiManualCapabilityProvider(draft: Pick<AiProviderDraft, 'name' | 'baseUrl'>) {
  const normalizedName = draft.name.trim().toLowerCase()
  const normalizedBaseUrl = draft.baseUrl.trim()
  const preset = AI_PROVIDER_PRESETS.find(
    (candidate) =>
      candidate.draft.baseUrl === normalizedBaseUrl || candidate.draft.name.toLowerCase() === normalizedName
  )
  return !preset || MANUAL_CAPABILITY_PRESET_IDS.has(preset.id)
}

export function aiProviderToDraft(provider: AiProviderSummary): AiProviderDraft {
  return {
    id: provider.id,
    name: provider.name,
    kind: provider.kind,
    baseUrl: provider.baseUrl,
    model: provider.model,
    models: provider.models,
    modelCapabilities: provider.modelCapabilities,
    enabled: provider.enabled,
    isDefault: provider.isDefault,
    allowNoAuth: provider.allowNoAuth,
    allowInsecureHttp: provider.allowInsecureHttp
  }
}

export function aiProviderRequestUrlPreview(draft: AiProviderDraft) {
  const endpoint =
    draft.kind === 'openai-compatible-chat'
      ? '/chat/completions'
      : draft.kind === 'openai-responses'
        ? '/responses'
        : '/messages'
  try {
    const url = new URL(draft.baseUrl.trim())
    // Keep this preview safe even while a user is correcting an invalid draft.
    // The Rust validator rejects credentials, queries and fragments on save.
    url.username = ''
    url.password = ''
    url.search = ''
    url.hash = ''
    return `${url.toString().replace(/\/+$/, '')}${endpoint}`
  } catch {
    return null
  }
}

export function maskAgentProfileHost(host: string) {
  const value = host.trim()
  if (!value) return ''
  if (value.length <= 4) return `•••${value.slice(-1)}`
  return `${value.slice(0, 2)}…${value.slice(-2)}`
}

export function agentProfileTarget(profile: ConnectionProfile) {
  if (profile.type === 'serial') return profile.devicePath
  const host = maskAgentProfileHost(profile.host)
  return host ? `${host}:${profile.port}` : profile.type.toUpperCase()
}
