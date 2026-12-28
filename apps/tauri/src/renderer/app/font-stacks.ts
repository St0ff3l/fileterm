export const MONO_FONT_FALLBACK = '"JetBrains Mono", "Noto Sans SC", Menlo, Consolas, "Liberation Mono", monospace'
export const UI_FONT_FALLBACK = '"Inter", "Noto Sans SC", -apple-system, BlinkMacSystemFont, "Segoe UI", sans-serif'
// Imported family names lose trailing dots, keeping this preference distinct from a font file.
export const SYSTEM_UI_FONT = 'FileTerm.SystemUI.'

export const SYSTEM_FONT_CANDIDATES = {
  'SF Mono': ['SF Mono', 'SFMono-Regular'],
  'SF Pro Text': ['SF Pro Text', 'SFProText-Regular']
} as const

/** Settings store a family name, including imported names containing commas.
 * Quote it as one CSS family and always retain local, bundled fallbacks. */
export function configuredFontStack(
  family: string,
  kind: 'code' | 'ui',
  platform = typeof window === 'undefined' ? undefined : window.fileterm?.platform
) {
  if (kind === 'ui' && family === SYSTEM_UI_FONT) {
    const cjk = platform === 'win32' ? '"Microsoft YaHei UI", "Microsoft YaHei"' : '"Noto Sans CJK SC"'
    return `system-ui, ${cjk}, ${UI_FONT_FALLBACK}`
  }
  // Apple's protected UI fonts are exposed through generic system families,
  // not necessarily by their public marketing names or local() font faces.
  if (platform === 'darwin' && family === 'SF Mono') return `ui-monospace, ${MONO_FONT_FALLBACK}`
  if (platform === 'darwin' && family === 'SF Pro Text') return `system-ui, ${UI_FONT_FALLBACK}`
  if (kind === 'ui' && family === 'HarmonyOS Sans') return `"HarmonyOS Sans", "HarmonyOS Sans SC", ${UI_FONT_FALLBACK}`
  const candidates = SYSTEM_FONT_CANDIDATES[family as keyof typeof SYSTEM_FONT_CANDIDATES] ?? [family]
  return `${candidates.map((name) => JSON.stringify(name)).join(', ')}, ${kind === 'code' ? MONO_FONT_FALLBACK : UI_FONT_FALLBACK}`
}

/** System generic font access is available on macOS without a local() face. */
export function systemFontAvailability(platform: string | undefined) {
  return { 'SF Mono': platform === 'darwin', 'SF Pro Text': platform === 'darwin' }
}

export function applyConfiguredFonts(
  root: HTMLElement,
  fonts: { ui: string | null; code: string | null },
  applied: Set<string>
) {
  for (const kind of ['ui', 'code'] as const) {
    if (!fonts[kind]) continue
    const name = kind === 'ui' ? '--font-ui' : '--font-mono'
    root.style.setProperty(name, configuredFontStack(fonts[kind], kind))
    applied.add(name)
  }
}
