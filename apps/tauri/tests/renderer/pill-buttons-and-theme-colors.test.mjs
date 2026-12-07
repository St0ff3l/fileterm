import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import { createRequire } from 'node:module'

const require = createRequire(import.meta.url)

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

test('usePillButtons ignores preference events missing a boolean pillButtons field', async () => {
  const fakeDocument = {
    documentElement: {
      dataset: { buttonShape: 'classic' }
    }
  }
  let stateValue
  let listener = null
  let getUiPreferencesCalls = 0
  const effects = []
  const mod = loadTsModule('../../src/renderer/features/layout/use-pill-buttons.ts', {
    document: fakeDocument,
    react: {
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
      return {}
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
  assert.equal(stateValue, false)

  listener({ pillButtons: true })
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
    new URL('../../src/renderer/styles/tokens/fileterm-dark.css', import.meta.url),
    'utf8'
  )
  assert.match(darkTokens, /--ref-status-success:\s*#34d399;/)
  assert.match(darkTokens, /--ref-status-danger:\s*#ff5f57;/)
  assert.match(darkTokens, /--ref-action-primary-bg:\s*#276bcc;/)
  assert.match(darkTokens, /--ref-action-danger-bg:\s*#c93b3b;/)

  const lightTokens = readFileSync(
    new URL('../../src/renderer/styles/tokens/fileterm-light.css', import.meta.url),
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
