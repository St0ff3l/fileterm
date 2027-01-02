import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)

test('FileTerm navigation colors leave presets and custom themes on their own hover surfaces', () => {
  const tokens = (name) =>
    readFileSync(new URL(`../../../../assets/styles/tokens/${name}.css`, import.meta.url), 'utf8')
  for (const variant of ['light', 'dark']) {
    const css = tokens(`fileterm-${variant}`)
    const rules = css.split('}').filter((rule) => rule.includes('--ref-sidebar-navigation-highlight:'))
    assert.equal(rules.length, 1)
    const selector = rules[0].split('{')[0].replace(/\s/g, '')
    assert.ok(selector.includes(':not([data-theme-preset])'))
    assert.ok(selector.includes(":not([data-theme-custom='true'])"))
  }
  assert.match(
    readFileSync(new URL('../../src/renderer/styles/tokens/semantic.css', import.meta.url), 'utf8'),
    /--sidebar-navigation-highlight: var\(--ref-sidebar-navigation-highlight, var\(--surface-hover\)\)/
  )
})

function loadTsModule(relativePath, dependencies = {}) {
  const source = readFileSync(new URL(relativePath, import.meta.url), 'utf8')
  const output = ts.transpileModule(source, {
    compilerOptions: {
      jsx: ts.JsxEmit.ReactJSX,
      module: ts.ModuleKind.CommonJS,
      target: ts.ScriptTarget.ES2022
    }
  }).outputText
  const exports = {}
  vm.runInNewContext(output, {
    exports,
    module: { exports },
    document: dependencies.document,
    window: dependencies.window,
    require: (name) => {
      if (name in dependencies) {
        return dependencies[name]
      }
      if (name === '@fileterm/core') {
        return require('../../../../packages/core/dist/index.js')
      }
      throw new Error(`Unexpected import ${name}`)
    }
  })
  return exports
}

test('DEFAULT_PILL_BUTTONS defaults to false and normalizes/applies data-button-shape attribute', () => {
  const core = require('../../../../packages/core/dist/index.js')
  assert.equal(core.DEFAULT_PILL_BUTTONS, false)

  const fakeDocument = {
    documentElement: {
      dataset: {}
    }
  }
  const mod = loadTsModule('../../src/renderer/features/layout/use-pill-buttons.ts', {
    document: fakeDocument,
    react: {
      useEffect: () => {},
      useState: (initial) => [typeof initial === 'function' ? initial() : initial, () => {}]
    }
  })

  assert.equal(mod.normalizePillButtons(undefined), false)
  assert.equal(mod.normalizePillButtons(null), false)
  assert.equal(mod.normalizePillButtons(true), true)
  assert.equal(mod.normalizePillButtons(false), false)

  mod.applyButtonShapeAttribute(true)
  assert.equal(fakeDocument.documentElement.dataset.buttonShape, 'pill')

  mod.applyButtonShapeAttribute(false)
  assert.equal(fakeDocument.documentElement.dataset.buttonShape, 'classic')
})

test('usePillButtons reloads preferences and ignores missing button shape values', async () => {
  const fakeDocument = {
    documentElement: {
      dataset: { buttonShape: 'classic' }
    }
  }
  let stateValue
  let listener = null
  let getUiPreferencesCalls = 0
  let persisted = {}
  const effects = []
  const mod = loadTsModule('../../src/renderer/features/layout/use-pill-buttons.ts', {
    document: fakeDocument,
    react: {
      useRef: (value) => ({ current: value }),
      useCallback: (fn) => fn,
      useEffect: (fn) => {
        effects.push(fn)
      },
      useState: (initial) => {
        stateValue = typeof initial === 'function' ? initial() : initial
        const setState = (next) => {
          stateValue = typeof next === 'function' ? next(stateValue) : next
        }
        return [stateValue, setState]
      }
    }
  })

  const desktopApi = {
    getUiPreferences: async () => {
      getUiPreferencesCalls += 1
      return persisted
    },
    onUiPreferencesChanged: (cb) => {
      listener = cb
      return () => {}
    }
  }

  mod.usePillButtons(desktopApi, false)
  for (const effect of effects) {
    effect()
  }
  await Promise.resolve()

  assert.equal(getUiPreferencesCalls, 0)
  assert.equal(stateValue, false)
  assert.equal(fakeDocument.documentElement.dataset.buttonShape, 'classic')

  listener({})
  await Promise.resolve()
  assert.equal(stateValue, false)

  persisted = { pillButtons: true }
  listener({ pillButtons: false })
  await Promise.resolve()
  assert.equal(stateValue, true)
})

test('foundations.css switches button radius tokens via data-button-shape="pill" while keeping hero and server profile actions fixed', () => {
  const foundations = readFileSync(new URL('../../src/renderer/styles/tokens/foundations.css', import.meta.url), 'utf8')
  assert.match(foundations, /--button-radius:\s*var\(--radius-sm\)/)
  assert.match(foundations, /--button-radius-icon:\s*var\(--radius-sm\)/)
  assert.match(foundations, /--hero-button-radius:\s*0px/)
  assert.match(
    foundations,
    /:root\[data-button-shape='pill'\]\s*\{[\s\S]*--button-radius:\s*var\(--radius-full\)[\s\S]*--button-radius-sm:\s*var\(--radius-full\)[\s\S]*--button-radius-icon:\s*12px[\s\S]*\}/
  )
  assert.doesNotMatch(foundations, /:root\[data-button-shape='pill'\][\s\S]*--hero-button-radius/)

  const overviewCss = readFileSync(new URL('../../src/renderer/styles/features/overview.css', import.meta.url), 'utf8')
  assert.match(overviewCss, /\.hero-btn\s*\{[\s\S]*border-radius:\s*0;/)

  const serverProfileActionsCss = readFileSync(
    new URL('../../src/renderer/features/server-management/server-profile-actions.css', import.meta.url),
    'utf8'
  )
  assert.match(
    serverProfileActionsCss,
    /\.server-profile-actions \.ft-btn\s*\{[\s\S]*border-radius:\s*var\(--radius-sm\);/
  )
})

test('default FileTerm theme keeps OKLCH blue ramp and restores v2.3.3 red/green colors', () => {
  const core = require('../../../../packages/core/dist/index.js')

  const dark = core.createDefaultThemeConfig('dark')
  assert.equal(dark.theme.accent, '#276bcc')
  assert.equal(dark.theme.semanticColors.primaryAction, '#276bcc')
  assert.equal(dark.theme.semanticColors.secondary, '#80b0f6')
  assert.equal(dark.theme.semanticColors.error, '#ff5f57')
  assert.equal(dark.theme.semanticColors.success, '#34d399')
  assert.equal(dark.theme.semanticColors.dangerAction, '#c93b3b')

  const light = core.createDefaultThemeConfig('light')
  assert.equal(light.theme.accent, '#165ec2')
  assert.equal(light.theme.ink, '#2e2e32')
  assert.equal(light.theme.surface, '#FAFAFA')
  assert.equal(light.theme.surfaceSidebar, '#F0F0F2')
  assert.equal(light.theme.semanticColors.primaryAction, '#165ec2')
  assert.equal(light.theme.semanticColors.secondary, '#165ec2')
  assert.equal(light.theme.semanticColors.textSecondary, '#5e5e61')
  assert.equal(light.theme.semanticColors.error, '#d94e4e')
  assert.equal(light.theme.semanticColors.success, '#168a53')
  assert.equal(light.theme.semanticColors.dangerAction, '#d32f2f')

  const darkTokens = readFileSync(
    new URL('../../../../assets/styles/tokens/fileterm-dark.css', import.meta.url),
    'utf8'
  )
  assert.match(darkTokens, /--ref-status-success:\s*#34d399;/)
  assert.match(darkTokens, /--ref-status-danger:\s*#ff5f57;/)
  assert.match(darkTokens, /--ref-action-primary-bg:\s*#276bcc;/)
  assert.match(darkTokens, /--ref-action-danger-bg:\s*#c93b3b;/)

  const lightTokens = readFileSync(
    new URL('../../../../assets/styles/tokens/fileterm-light.css', import.meta.url),
    'utf8'
  )
  assert.match(lightTokens, /--ref-surface-canvas:\s*#fafafa;/)
  assert.match(lightTokens, /--ref-surface-sidebar:\s*#f0f0f2;/)
  assert.match(lightTokens, /--ref-sidebar-navigation-highlight:\s*#e7e7ea;/)
  assert.match(lightTokens, /--ref-text-primary:\s*#2e2e32;/)
  assert.match(lightTokens, /--ref-text-secondary:\s*#5e5e61;/)
  assert.match(lightTokens, /--ref-status-success:\s*#168a53;/)
  assert.match(lightTokens, /--ref-status-danger:\s*#d94e4e;/)
  assert.match(lightTokens, /--ref-action-primary-bg:\s*#165ec2;/)
  assert.match(lightTokens, /--ref-action-secondary-bg:\s*#f1f2f4;/)
  assert.match(lightTokens, /--ref-action-secondary-border:\s*transparent;/)
  assert.match(lightTokens, /--ref-action-danger-bg:\s*#d32f2f;/)
})

test('sidebar shield, history and transfer AppIcon call sites use strokeWidth 1.4', () => {
  const homeWorkspace = readFileSync(
    new URL('../../src/renderer/features/workspace/home-workspace.tsx', import.meta.url),
    'utf8'
  )
  assert.match(homeWorkspace, /<AppIcon name="shield" size=\{18\} strokeWidth=\{1\.4\} \/>/)
  assert.match(homeWorkspace, /<AppIcon name="history" size=\{18\} strokeWidth=\{1\.4\} \/>/)
  assert.match(homeWorkspace, /<AppIcon name="transfer" size=\{18\} strokeWidth=\{1\.4\} \/>/)

  const serverSidebar = readFileSync(
    new URL('../../src/renderer/features/server-management/server-management-sidebar.tsx', import.meta.url),
    'utf8'
  )
  assert.match(serverSidebar, /<AppIcon name="history" size=\{18\} strokeWidth=\{1\.4\} \/>/)
})

test('the system UI font survives a theme round trip separately from the platform default', () => {
  const { createDefaultThemeConfig, normalizeThemeConfig } = require('../../../../packages/core/dist/index.js')
  const { SYSTEM_UI_FONT, configuredFontStack } = loadTsModule('../../src/renderer/app/font-stacks.ts')
  const config = createDefaultThemeConfig()
  config.theme.fonts.ui = SYSTEM_UI_FONT
  const restored = normalizeThemeConfig(JSON.parse(JSON.stringify(config)))
  assert.equal(restored.theme.fonts.ui, SYSTEM_UI_FONT)
  assert.equal(restored.theme.fonts.code, null)
  assert.match(configuredFontStack('system-ui', 'ui'), /^"system-ui",/)
  restored.theme.fonts.ui = null
  assert.equal(normalizeThemeConfig(restored).theme.fonts.ui, null)
})

test('following the OS preserves the chosen preset, fonts and saved custom light palette', () => {
  const core = require('../../../../packages/core/dist/index.js')
  const variants = loadTsModule('../../src/renderer/app/theme-variant.ts')
  const presets = loadTsModule('../../src/renderer/app/theme-presets.ts', { './theme-config': variants })
  const media = new EventTarget()
  media.matches = false
  const { resolveAppearance, systemThemeVariant, subscribeToSystemTheme } = loadTsModule(
    '../../src/renderer/app/theme-appearance.ts',
    {
      './theme-variant': variants,
      './theme-presets': presets,
      window: {
        matchMedia: (query) => {
          assert.equal(query, '(prefers-color-scheme: dark)')
          return media
        }
      }
    }
  )
  const config = core.createCodexThemeConfig('dark')
  config.theme.fonts = { ...config.theme.fonts, terminal: 'My Mono' }
  const light = resolveAppearance('codex-dark', config, [], systemThemeVariant())
  assert.equal(light.themeMode, 'codex-light')
  assert.equal(light.themeConfig.theme.fonts.terminal, 'My Mono')
  assert.equal(config.variant, 'dark')
  assert.equal(resolveAppearance('codex-dark', config, []).themeConfig, config)
  const darkCustom = { ...config, codeThemeId: 'custom' }
  const lightCustom = { ...core.createCodexThemeConfig('light'), codeThemeId: 'custom' }
  lightCustom.theme.accent = '#3366CC'
  const saved = [{ config: darkCustom, variants: { dark: darkCustom, light: lightCustom } }]
  assert.equal(
    resolveAppearance('codex-dark', darkCustom, saved, 'light').themeConfig.theme.accent,
    lightCustom.theme.accent
  )
  const updates = []
  const unsubscribe = subscribeToSystemTheme(() => updates.push(systemThemeVariant()))
  media.matches = true
  media.dispatchEvent(new Event('change'))
  unsubscribe()
  media.matches = false
  media.dispatchEvent(new Event('change'))
  assert.deepEqual(updates, ['dark'])
})

test('file icons default to FileTerm and version control defaults to JetBrains', () => {
  const react = require('react')
  const { renderToStaticMarkup } = require('react-dom/server')
  const {
    FileIconThemeProvider,
    VersionControlFileIconThemeProvider,
    VersionControlFileIconScope,
    resolveFileIconTheme,
    useFileIconTheme
  } = loadTsModule('../../src/renderer/app/file-icon-theme.ts', { react })
  const View = () => useFileIconTheme()
  const render = (theme, variant, fallback) =>
    renderToStaticMarkup(
      react.createElement(
        FileIconThemeProvider,
        { value: resolveFileIconTheme(theme, variant, fallback) },
        react.createElement(View)
      )
    )
  const renderScoped = (fileTheme, vcTheme, variant) =>
    renderToStaticMarkup(
      react.createElement(
        FileIconThemeProvider,
        { value: resolveFileIconTheme(fileTheme, variant, 'fileterm') },
        react.createElement(
          VersionControlFileIconThemeProvider,
          { value: vcTheme === null ? undefined : resolveFileIconTheme(vcTheme, variant, 'jetbrains') },
          react.createElement(VersionControlFileIconScope, null, react.createElement(View))
        )
      )
    )
  assert.equal(renderToStaticMarkup(react.createElement(View)), 'fileterm')
  assert.equal(render(undefined, 'dark'), 'fileterm')
  assert.equal(render('fileterm', 'light'), 'fileterm')
  assert.equal(render('unknown', 'dark'), 'fileterm')
  assert.equal(render('jetbrains', 'light'), 'jetbrains-light')
  assert.equal(render('jetbrains', 'dark'), 'jetbrains-dark')
  assert.equal(render(undefined, 'dark', 'jetbrains'), 'jetbrains-dark')
  assert.equal(render(undefined, 'light', 'jetbrains'), 'jetbrains-light')
  assert.equal(render('fileterm', 'dark', 'jetbrains'), 'fileterm')
  assert.equal(renderScoped('fileterm', undefined, 'dark'), 'jetbrains-dark')
  assert.equal(renderScoped('jetbrains', 'fileterm', 'dark'), 'fileterm')
  assert.equal(renderScoped('fileterm', null, 'light'), 'fileterm')
})

test('file icon selection only saves each scope theme and a rejected save restores the previous choice', async () => {
  const writes = []
  let savedPreferences = { fileIconTheme: 'fileterm', versionControlFileIconTheme: 'jetbrains' }
  const slots = []
  let cursor = 0
  const { useSettingsPreferencesController } = loadTsModule(
    '../../src/renderer/features/settings/settings-modal/controller/preferences.ts',
    {
      window: { setTimeout },
      react: {
        useRef: () => ({ current: null }),
        useState: (initial) => {
          const index = cursor++
          if (!(index in slots)) slots[index] = typeof initial === 'function' ? initial() : initial
          return [
            slots[index],
            (next) => {
              slots[index] = typeof next === 'function' ? next(slots[index]) : next
            }
          ]
        }
      },
      '../../../../i18n': {
        t: {
          fileIconThemeSaveFailed: 'save failed',
          versionControlFileIconThemeSaveFailed: 'vc save failed'
        }
      },
      '../../../../app/terminal-renderer-preference': {},
      '../constants': { LOCAL_TERMINAL_SHELL_CONFIGS: [] }
    }
  )
  const state = {
    preferenceSync: { current: { pending: 0, revision: 0, refresh() {} } },
    fileIconTheme: 'fileterm',
    fileIconThemeError: null,
    versionControlFileIconTheme: 'jetbrains',
    versionControlFileIconThemeError: null,
    setFileIconTheme(value) {
      state.fileIconTheme = value
    },
    setFileIconThemeError(value) {
      state.fileIconThemeError = value
    },
    setVersionControlFileIconTheme(value) {
      state.versionControlFileIconTheme = value
    },
    setVersionControlFileIconThemeError(value) {
      state.versionControlFileIconThemeError = value
    },
    desktopApi: {
      getUiPreferences: async () => savedPreferences,
      setUiPreferences(input) {
        return new Promise((resolve, reject) =>
          writes.push({
            input: { ...input },
            resolve: (value) => {
              savedPreferences = { ...savedPreferences, ...value }
              resolve(value)
            },
            reject
          })
        )
      }
    }
  }
  const render = () => {
    cursor = 0
    return useSettingsPreferencesController({ state })
  }
  await render().setFileIconThemePreference('fileterm')
  assert.equal(writes.length, 0)
  const save = render().setFileIconThemePreference('jetbrains')
  assert.equal(render().fileIconTheme, 'jetbrains')
  assert.equal(render().isSavingFileIconTheme, true)
  assert.deepEqual(writes[0].input, { fileIconTheme: 'jetbrains' })
  await render().setFileIconThemePreference('jetbrains')
  assert.equal(writes.length, 1)
  writes[0].reject(new Error('unable to write'))
  await save
  assert.equal(render().fileIconTheme, 'fileterm')
  assert.equal(render().fileIconThemeError, 'save failed')
  const retry = render().setFileIconThemePreference('jetbrains')
  writes[1].resolve({ fileIconTheme: 'jetbrains' })
  await retry
  assert.equal(render().fileIconTheme, 'jetbrains')
  assert.equal(render().isSavingFileIconTheme, false)
  assert.equal(render().fileIconThemeError, null)

  await render().setVersionControlFileIconThemePreference('jetbrains')
  assert.equal(writes.length, 2)
  const vcSave = render().setVersionControlFileIconThemePreference('fileterm')
  assert.equal(render().versionControlFileIconTheme, 'fileterm')
  assert.equal(render().isSavingVersionControlFileIconTheme, true)
  assert.deepEqual(writes[2].input, { versionControlFileIconTheme: 'fileterm' })
  writes[2].reject(new Error('unable to write'))
  await vcSave
  assert.equal(render().versionControlFileIconTheme, 'jetbrains')
  assert.equal(render().versionControlFileIconThemeError, 'vc save failed')
  const vcRetry = render().setVersionControlFileIconThemePreference('fileterm')
  writes[3].resolve({ versionControlFileIconTheme: 'fileterm' })
  await vcRetry
  assert.equal(render().versionControlFileIconTheme, 'fileterm')
  assert.equal(render().isSavingVersionControlFileIconTheme, false)
  assert.equal(render().versionControlFileIconThemeError, null)
})

test('app icon selection stays on the latest click while native saves settle and recovers on failure', async () => {
  let pending = null
  const requested = { current: null }
  const writes = []
  let savedPreferences = { appIcon: 'glass-light' }
  const { useSettingsPreferencesController } = loadTsModule(
    '../../src/renderer/features/settings/settings-modal/controller/preferences.ts',
    {
      window: { setTimeout },
      react: {
        useRef: () => requested,
        useState: () => [
          pending,
          (value) => {
            pending = value
          }
        ]
      },
      '../../../../i18n': { t: { appIconPreferenceSaveFailed: 'save failed' } },
      '../../../../app/terminal-renderer-preference': {},
      '../constants': { LOCAL_TERMINAL_SHELL_CONFIGS: [] }
    }
  )
  const state = {
    preferenceSync: { current: { pending: 0, revision: 0, refresh() {} } },
    appIcon: 'glass-light',
    appIconPreferenceError: null,
    setAppIcon(value) {
      state.appIcon = value
    },
    setAppIconPreferenceError(value) {
      state.appIconPreferenceError = value
    },
    desktopApi: {
      platform: 'darwin',
      getUiPreferences: async () => savedPreferences,
      setUiPreferences({ appIcon }) {
        return new Promise((resolve, reject) =>
          writes.push({
            appIcon,
            resolve: (value) => {
              savedPreferences = value
              resolve(value)
            },
            reject
          })
        )
      }
    }
  }
  const render = () => useSettingsPreferencesController({ state })
  const saving = render().setAppIconPreference('folder-parallel')
  await render().setAppIconPreference('folder-pocket')
  await render().setAppIconPreference('classic')
  assert.equal(writes.length, 1)
  state.setAppIcon('folder-parallel')
  assert.equal(render().appIcon, 'classic')
  writes[0].resolve({ appIcon: 'folder-parallel' })
  await new Promise((resolve) => setImmediate(resolve))
  assert.deepEqual(
    writes.map((write) => write.appIcon),
    ['folder-parallel', 'classic']
  )
  assert.equal(render().appIcon, 'classic')
  writes[1].reject(new Error('unavailable'))
  await saving
  assert.equal(render().appIcon, 'folder-parallel')
  assert.equal(render().isSavingAppIcon, false)
  assert.equal(render().appIconPreferenceError, 'save failed')
  const retry = render().setAppIconPreference('classic')
  writes[2].resolve({ appIcon: 'classic' })
  await retry
  assert.equal(render().appIcon, 'classic')
  assert.equal(render().appIconPreferenceError, null)
})

test('monochrome file categories and JetBrains name, suffix and folder matches remain distinct', () => {
  const { monochromeFileIcon } = loadTsModule('../../src/renderer/features/files/file-kind.ts', { '../../i18n': {} })
  const { jetBrainsFileIcon } = loadTsModule('../../src/renderer/features/files/jetbrains-file-icon.ts', {
    '../../../../../../assets/ui/file-icons/jetbrains.json': require('../../../../assets/ui/file-icons/jetbrains.json')
  })
  for (const name of ['login.spec.ts', 'App.tsx', 'Dockerfile', 'deploy.sh', '.gitignore', 'config.yaml']) {
    assert.equal(monochromeFileIcon(name), 'FileCode')
  }
  assert.equal(monochromeFileIcon('video.mp4'), 'FileVideo')
  assert.equal(monochromeFileIcon('release.tar.gz'), 'FileZip')
  assert.equal(monochromeFileIcon('README.md'), 'FileDocument')
  assert.equal(jetBrainsFileIcon('vite.config.ts', false, 'jetbrains-light'), 'file/vite.svg')
  assert.equal(jetBrainsFileIcon('LOGIN.TEST.TS', false, 'jetbrains-dark'), 'file/tsTest_dark.svg')
  assert.equal(jetBrainsFileIcon('src', true, 'jetbrains-light'), 'folder/folder_project_light.svg')
  assert.equal(jetBrainsFileIcon('src', false, 'jetbrains-dark'), undefined)
  assert.equal(jetBrainsFileIcon('build.ts', true, 'jetbrains-dark'), 'folder/folder_dark.svg')
  for (const name of ['video.mp4', 'constructor', '__proto__', 'file.constructor']) {
    assert.equal(jetBrainsFileIcon(name, false, 'jetbrains-dark'), undefined)
  }
})
