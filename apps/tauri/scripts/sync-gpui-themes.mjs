import { writeFileSync } from 'node:fs'
import { createDefaultThemeConfig, createCodexThemeConfig } from '../../../packages/core/src/index.ts'

// Keep direct cargo builds independent of the renderer toolchain.
const presets = {}
for (const mode of ['dark', 'light']) {
  presets['fileterm-' + mode] = createDefaultThemeConfig(mode)
  presets['codex-' + mode] = createCodexThemeConfig(mode)
}
writeFileSync(new URL('../gpui/src/ui/defaults.json', import.meta.url), JSON.stringify(presets, null, 2) + '\n')
