import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import ts from 'typescript'
import { createElement } from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as jsxRuntime from 'react/jsx-runtime'
import { DEFAULT_OVERVIEW_SECTION_ORDER, isDesktopOnlySession } from '@fileterm/core'
import * as connectionModalUtils from '../../src/renderer/features/connections/connection-modal-utils.ts'

const exports = {}
vm.runInNewContext(
  ts.transpileModule(
    readFileSync(new URL('../../src/renderer/app/connection-profile-summary.ts', import.meta.url), 'utf8'),
    {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022 }
    }
  ).outputText,
  { exports }
)
const summary = exports.connectionProfileSummary

test('serial summaries include the device, baud rate and every supported parity tag', () => {
  for (const [parity, tag] of Object.entries({ none: 'N', odd: 'O', even: 'E', mark: 'M', space: 'S' })) {
    assert.equal(
      summary({ type: 'serial', devicePath: 'COM3', baudRate: 9600, dataBits: 7, parity, stopBits: 2 }),
      `COM3 · 9600 baud · 7${tag}2`
    )
  }
  assert.equal(summary({ type: 'serial', devicePath: '/dev/cu.usbserial' }), '/dev/cu.usbserial · 115200 baud · 8N1')
})

test('network connection summaries retain their user and host', () => {
  for (const type of ['ssh', 'ftp', 'telnet']) {
    assert.equal(summary({ type, username: 'lab', host: 'example.test' }), 'lab@example.test')
  }
})

test('SVN connection summaries distinguish repositories sharing one host', () => {
  const repo = { type: 'svn', username: '', host: 'repo.test', port: 443, remotePath: 'https://repo.test/trunk' }
  assert.equal(summary(repo), repo.remotePath)
  assert.equal(summary(repo, true), repo.remotePath)
  const address = 'https://repo.test/%E7%A0%94%20A%2FB%25/%ff'
  assert.equal(summary({ ...repo, remotePath: address }), 'https://repo.test/研 A%2FB%25/%ff')
})

function loadComponent(path, dependencies, platform) {
  const moduleExports = {}
  vm.runInNewContext(
    ts.transpileModule(readFileSync(new URL(path, import.meta.url), 'utf8'), {
      compilerOptions: { module: ts.ModuleKind.CommonJS, target: ts.ScriptTarget.ES2022, jsx: ts.JsxEmit.ReactJSX }
    }).outputText,
    {
      exports: moduleExports,
      window: { fileterm: { platform } },
      require(name) {
        if (name === 'react/jsx-runtime') return jsxRuntime
        if (name.endsWith('.css')) return {}
        assert.ok(name in dependencies, `Unexpected dependency: ${name}`)
        return dependencies[name]
      }
    }
  )
  return moduleExports
}

test('new SVN connections are available in the desktop Other menu and absent on Web', () => {
  for (const platform of ['win32', 'darwin', 'linux', 'browser']) {
    let options
    const { ConnectionProtocolSection } = loadComponent(
      '../../src/renderer/features/connections/connection-protocol-section.tsx',
      {
        '../../i18n': { t: { svnRepositoryConnection: 'SVN repository' } },
        '../../components/common/segmented-control/segmented-control': { SegmentedControl: () => null },
        '../common/app-icon': { AppIcon: () => null },
        '../common/dropdown-select': {
          DropdownSelect: (props) => {
            options = props.options
            return null
          }
        },
        './connection-modal-utils': connectionModalUtils
      },
      platform
    )
    renderToStaticMarkup(createElement(ConnectionProtocolSection, { form: { type: 'ftp' } }))
    assert.equal(
      options.some(({ value, label }) => value === 'svn' && label === 'SVN repository'),
      platform !== 'browser'
    )
  }
})

test('recent and all-connection cards display serial framing instead of network credentials', () => {
  const tree = loadComponent('../../src/renderer/features/connections/connection-tree.ts', {})
  const { OverviewPage } = loadComponent('../../src/renderer/features/workspace/overview-page.tsx', {
    '@fileterm/core': { DEFAULT_OVERVIEW_SECTION_ORDER, isDesktopOnlySession },
    '../../i18n': { t: new Proxy({}, { get: (_target, key) => key }) },
    '../../app/connection-profile-summary': exports,
    '../../app/device-role': { deviceRoleIcon: () => 'server' },
    '../common/app-icon': { AppIcon: () => null },
    '../connections/connection-tree': tree,
    '../../components/common/icon-label/icon-label': { AlignedLabel: ({ children }) => children },
    '../../components/common/material-icon/material-icon': { MaterialIcon: () => null }
  })
  const profile = {
    id: 'serial-1',
    name: 'Console',
    type: 'serial',
    devicePath: 'COM3',
    baudRate: 9600,
    dataBits: 7,
    parity: 'mark',
    stopBits: 2,
    lastUsedAt: 1,
    username: 'ignored-user',
    host: 'ignored-host'
  }
  const html = renderToStaticMarkup(
    createElement(OverviewPage, {
      profiles: [profile],
      sectionOrder: ['recent', 'allConnections'],
      showRecent: true,
      showAllConnections: true,
      showStats: false,
      showQuickActions: false
    })
  )
  assert.equal((html.match(/>COM3 · 9600 baud · 7M2<\/span>/g) ?? []).length, 2)
  assert.doesNotMatch(html, /ignored-user@ignored-host|undefined@undefined/)
})
