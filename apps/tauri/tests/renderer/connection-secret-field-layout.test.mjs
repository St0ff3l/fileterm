import assert from 'node:assert/strict'
import { readFileSync } from 'node:fs'
import test from 'node:test'
import vm from 'node:vm'
import React from 'react'
import { renderToStaticMarkup } from 'react-dom/server'
import * as jsx from 'react/jsx-runtime'
import ts from 'typescript'

const i18nStub = {
  t: {
    password: '密码',
    optionalField: '(可选)',
    clearSavedSecret: '清除已保存的{label}',
    clearSavedSecretCompact: '清除已保存',
    secretMarkedForClear: '保存时将清除已保存的{label}',
    secretMarkedForClearCompact: '保存时清除',
    undoClearSavedPassword: '撤销',
    savedSecretPlaceholder: '留空保留已保存的{label}',
    secretPlaceholder: '输入{label}',
    hideSecret: '隐藏{label}',
    showSecret: '显示{label}',
    desktopUsername: '用户名',
    desktopDomain: '域',
    desktopRdpSecurity: '安全模式',
    rdpStandardHint: '请在远端登录',
    desktopFingerprint: '证书 SHA-256 指纹',
    desktopClipboard: '启用文本剪贴板',
    desktopRdpTrustHint: 'rdp hint',
    desktopVncTrustHint: 'vnc hint',
    method: '认证方式',
    privateKey: '私钥',
    keyboardInteractiveAuth: '键盘交互',
    jumpServerKokoMfaAuth: 'JumpServer',
    kubernetesAuth: 'Kubernetes',
    systemSshAuth: '系统 SSH',
    username: '用户名',
    usernamePlaceholder: '输入用户名',
    sshConfigUsernamePlaceholder: 'alias user',
    sshUsernameOnConnectHint: 'ask user',
    sshUsernameRequiredHint: 'req user',
    sshPasswordOnConnectHint: 'ask pass',
    sshCredentialAskAnnotation: 'ask',
    sshCredentialRequiredAnnotation: 'req',
    sshSavedPasswordAnnotation: 'saved',
    sshEmptyPasswordAnnotation: 'empty',
    sshConfigUsernameAnnotation: 'config',
    sudoPassword: 'sudo 密码',
    suPassword: 'su 密码',
    sshSecondFactor: '二次认证',
    otpSecret: 'OTP 密钥',
    otpPrompt: 'OTP 提示',
    otpPromptPlaceholder: 'prompt',
    otpSecretHint: 'otp hint'
  }
}

function loadTsxModule(relativePath, dependencies) {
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
    require: (name) => {
      if (name === '../../components/common/icon-label/icon-label') return { AlignedLabel: ({ children }) => children }
      if (name === '../../components/common/input/password-toggle')
        return loadTsxModule('../../src/renderer/components/common/input/password-toggle.tsx', {
          '../../../features/common/app-icon': dependencies['../common/app-icon'],
          'react/jsx-runtime': jsx
        })
      if (name === '../../components/common/input/input')
        return loadTsxModule('../../src/renderer/components/common/input/input.tsx', {
          'react/jsx-runtime': jsx,
          './input.css': {}
        })
      if (name === '../../components/common/inline-notice/inline-notice')
        return loadTsxModule('../../src/renderer/components/common/inline-notice/inline-notice.tsx', {
          'react/jsx-runtime': jsx,
          './inline-notice.css': {}
        })
      if (name in dependencies) {
        return dependencies[name]
      }
      throw new Error(`Unexpected import ${name}`)
    }
  })
  return exports
}

test('embedded fields preserve native filtering, numeric drafts and validation without a wrapper', () => {
  const { Input } = loadTsxModule('../../src/renderer/components/common/input/input.tsx', {
    'react/jsx-runtime': jsx,
    './input.css': {}
  })
  const render = (props) => renderToStaticMarkup(React.createElement(Input, { sizeVariant: 'embedded', ...props }))
  const draft = render({ inputMode: 'numeric', maxLength: 4, defaultValue: '0755', isError: true })
  assert.match(draft, /^<input /)
  assert.match(draft, /value="0755"/)
  assert.match(draft, /aria-invalid="true"/)
  const port = render({ type: 'number', min: 1, max: 65535, defaultValue: '' })
  assert.match(port, /min="1"/)
  assert.match(port, /max="65535"/)
  assert.match(port, /value=""/)
  const filter = render({ type: 'search', disabled: true, className: 'pane-filter', 'aria-label': 'Filter' })
  assert.match(filter, /class="ft-input-embedded pane-filter"/)
  assert.match(filter, /aria-label="Filter"/)
  assert.match(filter, /disabled=""/)
})

function loadConnectionSecretField() {
  return loadTsxModule('../../src/renderer/features/connections/connection-secret-field.tsx', {
    react: React,
    'react/jsx-runtime': jsx,
    '../../i18n': i18nStub,
    '../common/app-icon': {
      AppIcon: ({ name }) => React.createElement('span', { 'data-icon': name })
    },
    './connection-secret-field.css': {}
  }).ConnectionSecretField
}

test('ConnectionSecretField renders label and input side-by-side when inline is enabled', () => {
  const ConnectionSecretField = loadConnectionSecretField()

  const inlineEmpty = renderToStaticMarkup(
    React.createElement(ConnectionSecretField, {
      id: 'pw-inline',
      label: '密码',
      value: '',
      hasSavedValue: false,
      canClear: true,
      fullWidth: true,
      inline: true,
      optional: true,
      onChange: () => {},
      onClear: () => {},
      onUndo: () => {}
    })
  )
  assert.match(inlineEmpty, /ssh-secret-field span-2 ssh-secret-field--inline/)
  assert.match(inlineEmpty, /ssh-secret-field__label/)
  assert.match(inlineEmpty, /密码:<span class="ssh-secret-field__optional">\(可选\)<\/span>/)
  assert.match(inlineEmpty, /ssh-secret-field__control/)
  assert.doesNotMatch(inlineEmpty, /ssh-secret-field__header/)

  const inlineCleared = renderToStaticMarkup(
    React.createElement(ConnectionSecretField, {
      id: 'pw-cleared',
      label: '密码',
      value: null,
      hasSavedValue: true,
      canClear: true,
      fullWidth: true,
      inline: true,
      onChange: () => {},
      onClear: () => {},
      onUndo: () => {}
    })
  )
  assert.match(
    inlineCleared,
    /ssh-secret-field__control[\s\S]*ssh-secret-field__input-wrap[\s\S]*ssh-secret-field__cleared/
  )
  assert.match(inlineCleared, /placeholder="保存时将清除已保存的密码"/)
  assert.match(inlineCleared, /ssh-secret-field__cleared"[^>]*>保存时清除/)

  const unsavedNull = renderToStaticMarkup(
    React.createElement(ConnectionSecretField, {
      id: 'pw-unsaved-null',
      label: '密码',
      value: null,
      hasSavedValue: false,
      canClear: false,
      onChange: () => {},
      onClear: () => {},
      onUndo: () => {}
    })
  )
  assert.doesNotMatch(unsavedNull, /ssh-secret-field__cleared/)
  assert.doesNotMatch(unsavedNull, /disabled=""/)

  const stacked = renderToStaticMarkup(
    React.createElement(ConnectionSecretField, {
      id: 'pw-stacked',
      label: '密码',
      value: '',
      hasSavedValue: false,
      canClear: false,
      onChange: () => {},
      onClear: () => {},
      onUndo: () => {}
    })
  )
  assert.doesNotMatch(stacked, /ssh-secret-field--inline/)
  assert.match(stacked, /ssh-secret-field__header/)
})

test('RDP, VNC, Telnet, and Serial use inline full-width password fields while SSH keeps stacked layout', () => {
  const ConnectionSecretField = loadConnectionSecretField()

  let security
  const { ConnectionDesktopSection, ConnectionRdpAdvancedSection } = loadTsxModule(
    '../../src/renderer/features/connections/connection-desktop-section.tsx',
    {
      'react/jsx-runtime': jsx,
      '../../components/common/button/button': { Button: () => React.createElement('button') },
      '../../i18n': i18nStub,
      '../common/selection-control': {
        SelectionControl: (props) => React.createElement('input', props)
      },
      '../common/dropdown-select': {
        DropdownSelect: (props) => {
          security = props
          return null
        }
      },
      './connection-secret-field': { ConnectionSecretField }
    }
  )

  const fingerprint = 'a1'.repeat(32)
  for (const type of ['rdp', 'vnc']) {
    const html = renderToStaticMarkup(
      React.createElement(ConnectionDesktopSection, {
        form: {
          type,
          host: 'host',
          port: type === 'rdp' ? 3389 : 5900,
          username: '',
          password: null,
          rdpFingerprint: type === 'rdp' ? fingerprint : undefined
        },
        setForm: () => {},
        hasSavedPassword: true
      })
    )
    assert.match(html, /ssh-secret-field span-2 ssh-secret-field--inline/, `${type} should render inline password`)
    assert.doesNotMatch(html, /证书 SHA-256 指纹/)
    assert.ok(!html.includes(fingerprint))
  }

  const advanced = renderToStaticMarkup(
    React.createElement(ConnectionRdpAdvancedSection, {
      form: { type: 'rdp', rdpFingerprint: fingerprint },
      setForm: () => {}
    })
  )
  assert.ok(advanced.includes(fingerprint))
  assert.doesNotMatch(advanced, /<input/)
  assert.equal(security.options.find((option) => option.value === 'standard').disabled, true)
  let form = { type: 'rdp', rdpTlsOnly: true, rdpPromptForLogin: true, desktopClipboard: true }
  const setForm = (update) => {
    form = update(form)
  }
  renderToStaticMarkup(React.createElement(ConnectionRdpAdvancedSection, { form, setForm }))
  assert.equal(security.options.find((option) => option.value === 'standard').disabled, false)
  security.onChange('standard')
  assert.equal(form.rdpStandardSecurity, true)
  assert.equal(form.rdpTlsOnly, undefined)
  assert.equal(form.rdpPromptForLogin, undefined)
  const legacy = renderToStaticMarkup(
    React.createElement(ConnectionDesktopSection, { form, setForm, hasSavedPassword: true })
  )
  assert.match(legacy, /请在远端登录/)
  assert.doesNotMatch(legacy, /<input|密码|剪贴板/)
  security.onChange('auto')
  assert.equal(form.rdpStandardSecurity, undefined)

  const { ConnectionSshAuthSection } = loadTsxModule(
    '../../src/renderer/features/connections/connection-ssh-auth-section.tsx',
    {
      'react/jsx-runtime': jsx,
      '../../components/common/material-icon/material-icon': {
        MaterialIcon: () => React.createElement('span')
      },
      '../../i18n': i18nStub,
      '../common/app-icon': {
        AppIcon: () => React.createElement('span')
      },
      '../common/dropdown-select': {
        DropdownSelect: () => React.createElement('div')
      },
      './connection-secret-field': { ConnectionSecretField },
      './ssh-private-key-field': {
        SshPrivateKeyField: () => React.createElement('div')
      },
      './connection-modal-utils': {
        effectiveConnectionSetting: (_form, _defaults, key) => (key === 'useEmptyPassword' ? false : undefined)
      }
    }
  )

  for (const type of ['telnet', 'serial']) {
    const html = renderToStaticMarkup(
      React.createElement(ConnectionSshAuthSection, {
        connectionDefaults: {},
        form: { type, host: '', port: type === 'telnet' ? 23 : 0, username: '', authType: 'password', password: null },
        hasSavedPassword: true,
        hasSavedOtpSecret: false,
        hasSavedSuPassword: false,
        hasSavedSudoPassword: false,
        isNetworkDevice: false,
        mode: 'edit',
        setForm: () => {}
      })
    )
    assert.match(html, /ssh-secret-field span-2 ssh-secret-field--inline/, `${type} should render inline password`)
  }

  const sshHtml = renderToStaticMarkup(
    React.createElement(ConnectionSshAuthSection, {
      connectionDefaults: {},
      form: { type: 'ssh', host: 'example.com', port: 22, username: 'root', authType: 'password', password: '' },
      hasSavedPassword: false,
      hasSavedOtpSecret: false,
      hasSavedSuPassword: false,
      hasSavedSudoPassword: false,
      isNetworkDevice: false,
      mode: 'create',
      setForm: () => {}
    })
  )
  assert.doesNotMatch(sshHtml, /ssh-secret-field--inline/, 'ssh should keep stacked password layout')
})
