/* global window, document */
import assert from 'node:assert/strict'
import { mkdtempSync, rmSync, writeFileSync } from 'node:fs'
import { createRequire } from 'node:module'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'
import react from '@vitejs/plugin-react'
import { build, preview } from 'vite'

const require = createRequire(import.meta.url)
const { chromium } = require(process.env.PLAYWRIGHT_MODULE_PATH || 'playwright')
const directory = mkdtempSync(fileURLToPath(new URL('../../../../.svn-ui-', import.meta.url)))
const shots = process.env.SVN_PREVIEW_DIR
let server
let browser
try {
  writeFileSync(
    join(directory, 'index.html'),
    '<html><head><style>html,body,#root{height:100%;margin:0}</style></head><body><div id="root"></div><script type="module" src="/fixture.tsx"></script></body></html>'
  )
  writeFileSync(
    join(directory, 'fixture.tsx'),
    `
    import React, { useState } from 'react'
    import { createRoot } from 'react-dom/client'
    import { DEFAULT_SSH_CONNECTION_DEFAULTS } from '@fileterm/core'
    import { defaultForm } from '../apps/tauri/src/renderer/app/app-data'
    import { setLocale } from '../apps/tauri/src/renderer/i18n'
    import {
      FileIconThemeProvider,
      VersionControlFileIconThemeProvider,
      resolveFileIconTheme
    } from '../apps/tauri/src/renderer/app/file-icon-theme'
    import { applyThemeVariables } from '../apps/tauri/src/renderer/app/theme-config'
    import { ConnectionModal } from '../apps/tauri/src/renderer/features/connections/connection-modal'
    import { FileManagerToolbar } from '../apps/tauri/src/renderer/features/files/file-manager-toolbar'
    import { VersionControlWorkspace } from '../apps/tauri/src/renderer/features/version-control/version-control-workspace'
    import { SvnWorkspace } from '../apps/tauri/src/renderer/features/svn/svn-workspace'
    import '../apps/tauri/src/renderer/styles/index.css'
    const root=createRoot(document.getElementById('root'))
    const profile={ ...defaultForm, id:'app', type:'svn', name:'Atlas', group:'Projects',username:'lin', host:'svn.example.org', port:443, remotePath:'https://svn.example.org/atlas/trunk' }
    function Form() {
      const [form,setForm] = useState(profile)
      return <ConnectionModal mode="create" form={form} setForm={setForm} connectionDefaults={DEFAULT_SSH_CONNECTION_DEFAULTS} groupOptions={['Projects']} onClose={()=>{}} onSubmit={()=>{}} onTestConnection={async()=>true} />
    }
    window.show = (kind, theme='light', language='zhCN', icons='fileterm', vcIcons)=>{
      document.documentElement.dataset.platform='win32'
      setLocale(language)
      applyThemeVariables('fileterm-'+theme)
      const remote = kind.startsWith('ssh')
      const emptyLocal = kind === 'localEmpty'
      const directory = kind.endsWith('Git') ? 'Atlas' : 'Atlas-SVN'
      const vc = kind.startsWith('local') || remote
      if(kind==='files') return root.render(
        <div className="file-manager">
          <FileManagerToolbar activeTab={{sessionType:'ssh',status:'connected'}} activeView="file" canManageTunnels isSshSession
            activeSession={{connected:true,remotePath:'/srv/projects/Atlas',sshConnectionId:'rev-7'}} selectedRemoteItems={[]}
            canUseRemoteFiles leftPaneMode="local" onOpenVersionControl={()=>window.show('sshGit')}/>
        </div>)
      const content = vc ? <VersionControlWorkspace key={kind} isActive isConnected={!window.disconnected}
        remoteTabId={remote?'ssh-7':undefined} hostName={remote?'lin@dev.example.org:22':undefined}
        expectedSessionRevision={remote?'rev-7':undefined} maskConnectionAddresses={!!window.mask}
        initialPath={emptyLocal?'D:/Users/demo':(remote?'/srv/projects/':'D:/Projects/')+directory+'/src'} svnProfiles={[profile]}
        onCreateSvn={()=>window.newSvn=true} onOpenSvn={(p)=>window.openSvn=p.id}
        onBackToHome={emptyLocal?()=>window.backedHome=true:undefined} /> : kind==='form'? <Form/> : <SvnWorkspace tabId="tab" status={kind==='missing'?'error':'connected'} isActive profile={profile}
          maskConnectionAddresses={!!window.mask} summary={kind==='missing'?'svn.exe not found.':window.address || profile.remotePath} onReconnect={()=>{}} />
      root.render(<FileIconThemeProvider value={resolveFileIconTheme(icons,theme)}>{vcIcons === undefined ? content : <VersionControlFileIconThemeProvider value={resolveFileIconTheme(vcIcons,theme,'jetbrains')}>{content}</VersionControlFileIconThemeProvider>}</FileIconThemeProvider>)
    }
    window.show('workspace')
  `
  )
  const config = {
    root: directory,
    resolve: { alias: { './dompurify/dompurify.js': fileURLToPath(import.meta.resolve('dompurify')) } },
    configFile: false,
    logLevel: 'error'
  }
  await build({ ...config, plugins: [react()], build: { minify: false } })
  server = await preview({ ...config, preview: { host: '127.0.0.1', port: 0, open: false } })
  browser = await chromium.launch({ headless: true, executablePath: process.env.PLAYWRIGHT_EXECUTABLE_PATH })
  const page = await browser.newPage({ viewport: { width: 1140, height: 650 } })
  const errors = []
  page.setDefaultTimeout(15000)
  page.on('pageerror', (error) => {
    console.error(error)
    errors.push(error.message)
  })
  await page.addInitScript(() => {
    const logs = [
      '修正登录页在窄窗口下的布局',
      '更新构建脚本及部署说明',
      '为同步任务增加重试次数配置',
      '补充接口测试与示例数据',
      '整理客户端资源目录',
      '更新应用图标',
      '创建项目目录'
    ].map((message, index) => ({
      revision: 284 - index,
      author: ['lin', 'mira', 'alex'][index % 3],
      date: new Date(2026, 11, 28 - index, 15 - index, 12 + index).toISOString(),
      message
    }))
    const changes = [
      ['src/views/Login.vue', 'modified'],
      ['src/theme/layout.css', 'modified'],
      ['tests/login.spec.ts', 'added'],
      ['docs/notes.md', 'unversioned'],
      ['assets/legacy.svg', 'deleted']
    ].map(([path, status]) => ({ path, status, conflicted: false }))
    const original = [
      '<template>',
      '  <main class="login-panel">',
      '    <h1>Welcome back</h1>',
      '    <LoginForm @submit="signIn" />',
      '  </main>',
      '</template>',
      '',
      '<style scoped>',
      '.login-panel {',
      '  display: grid;',
      '  width: 480px;',
      '  padding: 32px;',
      '  gap: 16px;',
      '  border-radius: 12px;',
      '}',
      '',
      '.login-panel input {',
      '  min-width: 240px;',
      '  height: 36px;',
      '}',
      '</style>'
    ].join('\n')
    const modified = original
      .replace('width: 480px;', 'width: min(480px, 100%);')
      .replace('padding: 32px;', 'padding: clamp(16px, 4vw, 32px);\n  margin-inline: auto;\n  box-sizing: border-box;')
      .replace('min-width: 240px;', 'min-width: 0;\n  width: 100%;')
    window.requests = []
    window.fileterm = {
      platform: 'win32',
      isDesktop: true,
      svnCli: async (install) => {
        if (!install) return window.svnManager || 'installed'
        window.installs = (window.installs || 0) + 1
        if (window.installs === 1) throw new Error('Cancelled')
        return 'installed'
      },
      selectLocalDirectory: async () => 'D:/Projects/Atlas',
      versionControl: async (target, kind, request) => {
        window.requests.push({ target, kind, ...request })
        if (request.action === 'locate') {
          if (target.workingCopy === 'D:/Users/demo') {
            throw new Error('No Git repository or SVN working copy found in this directory.')
          }
          return {
            workingCopy: target.workingCopy.replace(/\/src$/, ''),
            kind: target.workingCopy.includes('SVN') ? 'svn' : 'git'
          }
        }
        if (request.action === 'status') {
          const base = changes.map((item, index) => ({
            ...item,
            staged: index === 0 || index === 2,
            unstaged: index !== 2
          }))
          if (kind === 'git' && window.extraStaged) {
            base.push({
              path: 'src/components/AutoRefresh.tsx',
              status: 'added',
              conflicted: false,
              staged: true,
              stagedStatus: 'added',
              unstaged: false
            })
          }
          return kind === 'git'
            ? {
                branch: 'feature/adaptive-login',
                upstream: 'origin/feature/adaptive-login',
                changes: base
              }
            : { changes }
        }
        if (request.action === 'compare') return { original, modified }
        if (request.action === 'diff')
          return {
            output: [
              ...(kind === 'git'
                ? [
                    'diff --git a/src/views/Login.vue b/src/views/Login.vue',
                    'index 63fa13d..ae29c82 100644',
                    '--- a/src/views/Login.vue',
                    '+++ b/src/views/Login.vue'
                  ]
                : [
                    'Index: src/views/Login.vue',
                    '=================================================',
                    '--- src/views/Login.vue   (revision 283)',
                    '+++ src/views/Login.vue   (working copy)'
                  ]),
              '@@ -38,8 +38,11 @@',
              ' .login-panel {',
              '   display: grid;',
              '-  width: 480px;',
              '-  padding: 32px;',
              '+  width: min(480px, 100%);',
              '+  padding: clamp(16px, 4vw, 32px);',
              '+  margin-inline: auto;',
              '+  box-sizing: border-box;',
              ' }',
              '',
              ' .login-panel input {',
              '-  min-width: 240px;',
              '+  min-width: 0;',
              '+  width: 100%;',
              ' }'
            ].join('\n')
          }
        if (request.action === 'log') {
          if (kind === 'svn') {
            return { logs: logs.map((item) => ({ ...item, revision: String(item.revision) })) }
          }
          const gitCommits = [
            {
              hash: '12f7ea4400000000000000000000000000000001',
              revision: '12f7ea4',
              parents: ['881e6fab00000000000000000000000000000002'],
              refs: [{ kind: 'remote', remote: 'origin', name: 'feat/remote-preview' }],
              author: 'mira',
              date: '2026-12-29T19:36:00+08:00',
              message: 'feat(preview): add remote branch preview lane'
            },
            {
              hash: '881e6fab00000000000000000000000000000002',
              revision: '881e6fa',
              parents: ['c888e4f800000000000000000000000000000003', '151235f600000000000000000000000000000004'],
              refs: [
                { kind: 'head', name: 'feature/adaptive-login' },
                { kind: 'branch', name: 'main' },
                { kind: 'remote', remote: 'origin', name: 'main' }
              ],
              author: 'lin',
              date: '2026-12-29T16:01:00+08:00',
              message: 'Merge pull request #495 from feat/adaptive-login\n\n支持窄窗口自适应登录布局'
            },
            {
              hash: '151235f600000000000000000000000000000004',
              revision: '151235f',
              parents: ['9d94149c00000000000000000000000000000005'],
              refs: [
                { kind: 'branch', name: 'feat/login-ui' },
                { kind: 'remote', remote: 'origin', name: 'feat/login-ui' }
              ],
              author: 'alex',
              date: '2026-12-29T15:38:00+08:00',
              message: 'feat(login): refine responsive spacing and theme tokens'
            },
            {
              hash: 'c888e4f800000000000000000000000000000003',
              revision: 'c888e4f',
              parents: ['9d94149c00000000000000000000000000000005'],
              refs: [],
              author: 'lin',
              date: '2026-12-29T14:10:00+08:00',
              message: 'chore(build): update deployment scripts and docs'
            },
            {
              hash: '9d94149c00000000000000000000000000000005',
              revision: '9d94149',
              parents: ['8ed3010900000000000000000000000000000006'],
              refs: [{ kind: 'tag', name: 'v2.4.0-rc.1' }],
              author: 'mira',
              date: '2026-12-28T09:38:00+08:00',
              message: 'chore(release): prepare v2.4.0-rc.1'
            },
            {
              hash: '8ed3010900000000000000000000000000000006',
              revision: '8ed3010',
              parents: ['7aa0000100000000000000000000000000000007'],
              refs: [],
              author: 'alex',
              date: '2026-12-27T08:51:00+08:00',
              message: 'chore: initialize repository'
            }
          ]
          const olderCommits = [
            {
              hash: '7aa0000100000000000000000000000000000007',
              revision: '7aa0000',
              parents: ['6bb0000200000000000000000000000000000008'],
              refs: [],
              author: 'lin',
              date: '2026-12-26T10:15:00+08:00',
              message: 'chore: seed older history commit'
            },
            {
              hash: '6bb0000200000000000000000000000000000008',
              revision: '6bb0000',
              parents: [],
              refs: [],
              author: 'mira',
              date: '2026-12-25T09:00:00+08:00',
              message: 'chore: root commit'
            }
          ]
          if (request.skip > 0) return { logs: olderCommits, hasMore: false }
          return { logs: gitCommits, hasMore: true }
        }
        return { output: 'OK' }
      },
      svn: async (tab, request) => {
        window.requests.push({ tab, ...request })
        if (request.action === 'list')
          return {
            entries: (request.path
              ? ['Login.vue']
              : [
                  'assets',
                  'config',
                  'docs',
                  'scripts',
                  'src',
                  'tests',
                  '.editorconfig',
                  'CHANGELOG.md',
                  'LICENSE',
                  'package.json',
                  'README.md',
                  '报告.xlsx',
                  'tsconfig.json',
                  'vite.config.ts'
                ]
            ).map((name, index) => ({
              ...logs[index % 7],
              name,
              kind: name.includes('.') || name === 'LICENSE' ? 'file' : 'dir',
              size: index >= 6 ? index * 312 : undefined
            }))
          }
        if (request.path === '报告.xlsx') {
          if (request.action === 'cat') return { external: true }
          if (request.action === 'log')
            await new Promise((resolve) => {
              window.finishLog = resolve
            })
        }
        if (request.action === 'log') return { logs }
        if (request.action === 'cat') return { output: 'Atlas • r' + (request.revision ?? 284) }
        if (request.action === 'status') {
          if (window.failRefresh) throw new Error('Status unavailable')
          return { changes }
        }
        if (request.action === 'commit') return { output: 'Committed revision 285.' }
        if (request.action === 'compare') return { original, modified }
        if (request.action === 'diff')
          return {
            output: [
              'Index: src/views/Login.vue',
              '=================================================',
              '--- src/views/Login.vue   (revision 283)',
              '+++ src/views/Login.vue   (working copy)',
              '@@ -38,8 +38,11 @@',
              ' .login-panel {',
              '   display: grid;',
              '-  width: 480px;',
              '-  padding: 32px;',
              '+  width: min(480px, 100%);',
              '+  padding: clamp(16px, 4vw, 32px);',
              '+  margin-inline: auto;',
              '+  box-sizing: border-box;',
              ' }'
            ].join('\n')
          }
        return { output: 'OK' }
      }
    }
  })
  await page.goto(server.resolvedUrls.local[0])
  const button = (name) => page.getByRole('button', { name, exact: true })
  const screenshot = async (name) => {
    if (!shots) return
    await page.evaluate(() => document.fonts.ready)
    await page.waitForTimeout(350)
    await page.screenshot({ path: join(shots, 'svn-' + name + '.png') })
  }
  await page.getByText('README.md', { exact: true }).waitFor()
  await screenshot('repository')
  await page.evaluate(() => {
    window.address = 'https://svn.example.org/%E7%A0%94%20A%2FB%25/%ff'
    window.show('workspace')
  })
  const url = page.locator('.svn-header .svn-location')
  await page.getByText('https://svn.example.org/研 A%2FB%25/%ff').waitFor()
  assert.equal(await url.getAttribute('title'), 'https://svn.example.org/研 A%2FB%25/%ff')
  await page.evaluate(() => {
    window.mask = true
    window.show('workspace')
  })
  await page.locator('.svn-header .svn-location:not([title])').waitFor()
  assert.equal(await url.innerText(), 'Atlas')
  assert.equal(await url.getAttribute('title'), null)
  await page.evaluate(() => {
    window.mask = false
    window.show('workspace')
  })
  await page.getByText('README.md', { exact: true }).click()
  await page.getByText('Atlas • r284').waitFor()
  await button('提交历史').click()
  await page.locator('.svn-log').nth(1).click()
  await page.getByText('Atlas • r283').waitFor()
  await button('导出').click()
  await button('选择目录').click()
  await page.getByRole('dialog').getByRole('button', { name: '导出' }).click()
  const last = () => page.evaluate(() => window.requests.at(-1))
  assert.deepEqual(await last(), {
    tab: 'tab',
    action: 'export',
    path: 'README.md',
    destination: 'D:/Projects/Atlas/README.md',
    revision: 283
  })
  await page.getByText('报告.xlsx', { exact: true }).dblclick()
  await page.getByText('双击文件，用默认应用打开只读副本。').waitFor()
  await screenshot('document')
  await page.waitForFunction(() => !!window.finishLog)
  assert.equal((await last()).action, 'log')
  await page.evaluate(() => {
    window.finishLog()
  })
  await page.waitForFunction(() => window.requests.at(-1)?.action === 'open')
  assert.deepEqual(await last(), { tab: 'tab', action: 'open', path: '报告.xlsx', revision: 283 })
  assert.equal(await page.evaluate(() => window.requests.filter((r) => r.action === 'open').length), 1)
  await page.getByText('README.md', { exact: true }).click()
  await page.getByText('Atlas • r283').waitFor()
  await button('返回最新版本').click()
  await page.getByText('src', { exact: true }).click()
  await page.getByText('Login.vue', { exact: true }).waitFor()
  await button('上级目录').click()
  await button('检出').click()
  await button('选择目录').click()
  await button('检出工作副本').click()
  await button('src/views/Login.vue').click()
  const check = (path) => page.getByRole('checkbox', { name: path, exact: true })
  await check('src/views/Login.vue').check()
  await check('src/theme/layout.css').check()
  await page.getByRole('textbox', { name: '填写提交说明' }).fill('调整登录页布局，适配窄窗口')
  await page.locator('.vc-change-diff .monaco-diff-editor .view-lines').first().waitFor()
  await page.locator('.vc-added').waitFor()
  assert.equal(await page.locator('.vc-added').textContent(), '+6')
  await button('查看补丁').click()
  assert.equal(await page.locator('[data-diff=added]').count(), 4)
  await button('src/views/Login.vue').click()
  await page.locator('.vc-added').waitFor()
  await page.evaluate(() => window.show('workspace', 'dark'))
  await screenshot('changes')
  await button('提交').click()
  await screenshot('confirm')
  await page.getByRole('dialog').getByRole('button', { name: '取消' }).click()
  assert.equal(await page.evaluate(() => window.requests.some((x) => x.action === 'commit')), false)
  await button('提交').click()
  await page.evaluate(() => {
    window.failRefresh = true
  })
  await page.getByRole('dialog').getByRole('button', { name: '提交' }).click()
  await page.getByRole('alert').filter({ hasText: 'Committed revision 285.' }).waitFor()
  const requests = await page.evaluate(() => window.requests)
  assert.deepEqual(requests.find((x) => x.action === 'commit').paths, ['src/views/Login.vue', 'src/theme/layout.css'])
  assert.equal(requests.find((x) => x.action === 'checkout').path, '')
  assert.equal(requests.at(-1).action, 'status')
  await page.evaluate(() => {
    window.failRefresh = false
  })
  await button('刷新').click()
  await check('docs/notes.md').check()
  assert.equal(await button('加入版本控制').isEnabled(), true)
  await page.getByRole('textbox', { name: '填写提交说明' }).fill('draft')
  assert.equal(await button('提交').isEnabled(), false)
  await page.getByText('仓库', { exact: true }).click()
  await page.getByRole('radiogroup', { name: 'SVN' }).getByText('工作副本', { exact: true }).click()
  assert.equal(await page.getByRole('textbox', { name: '填写提交说明' }).inputValue(), 'draft')
  await page.setViewportSize({ width: 680, height: 680 })
  await page.evaluate(() => window.show('workspace', 'light', 'enUS'))
  await button('Update').waitFor()
  assert.ok(await page.locator('.svn-workspace').evaluate((el) => el.scrollWidth <= el.clientWidth))
  await page.setViewportSize({ width: 1040, height: 810 })
  await page.evaluate(() => window.show('form'))
  await page.locator('#connection-username').waitFor()
  await screenshot('connection')
  assert.equal(await page.locator('.svn-cli-installer').count(), 0)
  assert.equal(await page.locator('#connection-username').inputValue(), 'lin')
  const password = page.locator('#connection-password')
  await password.fill('not-a-real-secret')
  await page.getByPlaceholder('https://example.com/svn/project/trunk').fill('https://other.example.org/repo')
  assert.equal(await password.inputValue(), '')
  await page.evaluate(() => {
    window.svnManager = 'WinGet'
    window.show('missing')
  })
  await page.getByText('未找到本机 SVN 命令行工具。').waitFor()
  const install = button('安装 SVN 命令行工具 · Slik SVN (WinGet)')
  await install.waitFor()
  await screenshot('missing-cli')
  await install.click()
  await page.getByRole('alert').filter({ hasText: '安装未完成' }).waitFor()
  await page.evaluate(() => window.show('form', 'dark'))
  await page.locator('#connection-username').waitFor()
  await install.waitFor()
  await screenshot('install-cli')
  await install.click()
  await page.getByText('SVN 命令行工具已安装。').waitFor()
  assert.equal(await page.evaluate(() => window.installs), 2)
  await page.setViewportSize({ width: 1220, height: 716 })
  await page.evaluate(() => window.localStorage.clear())
  for (const kind of ['localGit', 'localSvn', 'sshGit', 'sshSvn']) {
    const remote = kind.startsWith('ssh')
    const git = kind.endsWith('Git')
    await page.evaluate((kind) => {
      window.requests = []
      window.show(kind, kind === 'sshSvn' || kind === 'localGit' ? 'dark' : 'light')
    }, kind)
    const root = (remote ? '/srv/projects/' : 'D:/Projects/') + (git ? 'Atlas' : 'Atlas-SVN')
    const target = remote
      ? { workingCopy: root, tabId: 'ssh-7', expectedSessionRevision: 'rev-7' }
      : { workingCopy: root }
    await page.waitForFunction(() => window.requests.at(-1)?.action === 'compare')
    await page.locator('.vc-group').first().waitFor()
    assert.equal(await page.locator('.vc-workspace .pane-path-bar input').inputValue(), root)
    assert.deepEqual((await last()).target, target)
    const search = page.getByRole('textbox', { name: '筛选文件...' })
    await search.fill('layout.css')
    assert.equal(await page.locator('.vc-file').count(), 1)
    assert.equal(await page.locator('.vc-file-dir').first().textContent(), 'src/theme')
    await button('树形视图').click()
    const folder = page.locator('.vc-dir').first()
    await folder.click()
    assert.equal(await page.locator('.vc-file').count(), 0)
    await folder.click()
    await button('src/theme/layout.css').waitFor()
    const monoFolder = page.locator('.vc-dir svg.ft-file-icon').first()
    const monoFile = page.locator('.vc-file svg.ft-file-icon').first()
    const color = (icon) => icon.evaluate((el) => window.getComputedStyle(el).color)
    assert.equal(await color(monoFolder), await color(monoFile))
    assert.notEqual(await color(monoFolder), await color(page.locator('.vc-file [data-status=modified]').first()))
    await button('树形视图').click()
    await search.press('Escape')
    assert.equal(await page.locator('.vc-file').count(), git ? 6 : 5)
    if (git) {
      await page.locator('.vc-group').last().getByRole('button', { name: 'src/views/Login.vue' }).click()
      await page.waitForFunction(() => window.requests.findLast((x) => x.action === 'compare')?.staged === false)
      await page.locator('.vc-group').first().getByRole('button', { name: 'src/views/Login.vue' }).click()
      await page.waitForFunction(() => window.requests.findLast((x) => x.action === 'compare')?.staged === true)
      await check('未暂存 · src/theme/layout.css').check()
      assert.ok(await button('暂存').isEnabled())
      assert.equal(await button('取消暂存').count(), 0)
    } else {
      await button('src/views/Login.vue').click()
      await check('src/views/Login.vue').check()
      await check('src/theme/layout.css').check()
    }
    await page.getByRole('textbox', { name: '填写提交说明' }).fill('调整登录表单布局，适配窄窗口')
    await page.locator('.vc-added').waitFor()
    if (kind === 'sshSvn' || kind === 'localGit') await button('并排对比').click()
    await page.locator('.monaco-diff-editor .view-lines').first().waitFor()
    await page.mouse.move(0, 0)
    await page.locator('.vc-review-path strong').click()
    if (kind === 'sshGit') {
      await page.evaluate(() => {
        document.documentElement.dataset.buttonShape = 'pill'
      })
      const radius = await button('并排对比').evaluate((el) =>
        Number.parseFloat(window.getComputedStyle(el).borderRadius)
      )
      assert.ok(radius <= 6, 'compact diff toolbar button must stay rounded-square in pill mode, got ' + radius)
      await page.evaluate(() => {
        delete document.documentElement.dataset.buttonShape
      })
    }
    await screenshot(kind)
    const theme = kind === 'sshSvn' || kind === 'localGit' ? 'dark' : 'light'
    const nameBefore = await page.locator('.vc-review-path strong').textContent()
    const locateCountBefore = await page.evaluate(() => window.requests.filter((x) => x.action === 'locate').length)
    await page.evaluate(([kind, theme]) => window.show(kind, theme, 'zhCN', 'jetbrains'), [kind, theme])
    await page.locator('.vc-review-path img.ft-file-icon').waitFor()
    const icons = page.locator('.vc-nav img.ft-file-icon')
    assert.ok((await icons.count()) >= 6)
    await icons.evaluateAll((nodes) => Promise.all(nodes.map((node) => node.decode())))
    assert.equal(await page.locator('.vc-review-path strong').textContent(), nameBefore)
    await screenshot(kind + '-jetbrains')
    await page.evaluate(([kind, theme]) => window.show(kind, theme), [kind, theme])
    await page.locator('.vc-file svg.ft-file-icon').first().waitFor()
    assert.equal(
      await page.evaluate(() => window.requests.filter((x) => x.action === 'locate').length),
      locateCountBefore
    )
    const grip = page.getByRole('separator', { name: '调整侧栏宽度' })
    await grip.press('ArrowRight')
    assert.equal(await grip.getAttribute('aria-valuenow'), '316')
    await grip.press('ArrowLeft')
    await button('自动换行').click()
    assert.equal(await button('自动换行').getAttribute('aria-pressed'), 'false')
    await button('自动换行').click()
    const commit = git ? '提交暂存区' : '提交'
    await button(commit).click()
    const dialog = page.getByRole('dialog')
    assert.ok((await dialog.textContent()).includes(root))
    if (remote) assert.ok((await dialog.textContent()).includes('lin@dev.example.org:22'))
    if (kind === 'sshGit') await screenshot('ssh-confirm')
    await dialog.getByRole('button', { name: commit }).click()
    await page.locator('.svn-footer').getByText('OK', { exact: true }).waitFor()
    const actions = await page.evaluate(() => window.requests)
    const sent = actions.find((item) => item.action === 'commit')
    assert.deepEqual(sent.target, target)
    assert.equal(sent.kind, git ? 'git' : 'svn')
    assert.deepEqual(
      sent.paths,
      git ? ['src/views/Login.vue', 'tests/login.spec.ts'] : ['src/views/Login.vue', 'src/theme/layout.css']
    )
    await button('提交历史').click()
    await page.locator('.svn-log').first().waitFor()
    if (kind === 'sshGit') {
      assert.equal(await button('回到首页').count(), 0)
      assert.ok((await page.locator('.vc-file .ft-checkbox').count()) >= 1)
      await page.locator('.vc-graph-svg').first().waitFor()
      assert.equal(await page.locator('.vc-graph-toolbar .ft-checkbox').count(), 1)
      await page.locator('.vc-graph-row--uncommitted').waitFor()
      assert.ok((await page.locator('.vc-ref-remote').filter({ hasText: 'origin' }).count()) >= 1)
      assert.ok(
        (await page.locator('.vc-ref-badge--remote').filter({ hasText: 'origin/feat/remote-preview' }).count()) >= 1
      )
      assert.ok((await page.locator('.vc-ref-badge--tag').filter({ hasText: 'v2.4.0-rc.1' }).count()) >= 1)
      const badgeMetrics = await page.locator('.vc-ref-main > span, .vc-ref-remote').evaluateAll((nodes) =>
        nodes.map((node) => {
          const style = window.getComputedStyle(node)
          return {
            text: node.textContent,
            fontSize: Number.parseFloat(style.fontSize),
            lineHeight: Number.parseFloat(style.lineHeight),
            scrollHeight: node.scrollHeight,
            clientHeight: node.clientHeight
          }
        })
      )
      assert.ok(badgeMetrics.length >= 4)
      for (const item of badgeMetrics) {
        assert.ok(
          item.lineHeight >= item.fontSize * 1.35,
          `ref badge line-height too tight for descenders: ${JSON.stringify(item)}`
        )
        assert.ok(item.scrollHeight <= item.clientHeight + 1, `ref badge vertically clipped: ${JSON.stringify(item)}`)
      }
      await page.locator('.svn-log .vc-graph-row').nth(1).click()
      await page.locator('.vc-graph-detail').waitFor()
      assert.ok((await page.locator('.vc-graph-detail-hash').textContent()).includes('881e6fab'))
      await page.getByRole('button', { name: '复制提交哈希' }).waitFor()
      await button('加载更多提交').waitFor()
      await screenshot('sshGit-history')
      await button('加载更多提交').click()
      await page.getByText('chore: seed older history commit').waitFor()
      await page.getByText('chore: root commit').waitFor()
      assert.equal(await button('加载更多提交').count(), 0)
      const loadMoreReq = await page.evaluate(() =>
        window.requests.find((item) => item.action === 'log' && item.skip === 6)
      )
      assert.deepEqual(loadMoreReq, { target, kind: 'git', action: 'log', limit: 200, skip: 6 })
      await page.setViewportSize({ width: 655, height: 690 })
      assert.ok(await page.locator('.vc-workspace').evaluate((el) => el.scrollWidth <= el.clientWidth))
      await page.setViewportSize({ width: 1220, height: 716 })
      await page.locator('.svn-log .vc-graph-row').nth(1).click()
    }
    if (kind === 'sshSvn') await screenshot('ssh-history')
    const path = page.locator('.vc-workspace .pane-path-bar input')
    await path.fill('/some/other-path')
    assert.ok(await button('刷新').isDisabled())
    await button('取消').click()
    assert.equal(await path.inputValue(), root)
    if (git) assert.doesNotMatch(await page.locator('.vc-source').innerText(), /SVN/i)
    if (kind === 'localSvn') {
      await button('新建 SVN 仓库连接').click()
      assert.ok(await page.evaluate(() => window.newSvn))
      await page.locator('.vc-svn-list').click()
      await page.getByText('Projects / Atlas', { exact: true }).click()
      assert.equal(await page.evaluate(() => window.openSvn), 'app')
    }
    if (git) {
      await button('推送').click()
      assert.ok((await dialog.textContent()).includes('origin/feature/adaptive-login'))
      await dialog.getByRole('button', { name: '取消' }).click()
      assert.equal(await page.evaluate(() => window.requests.some((x) => x.action === 'push')), false)
      await button('推送').click()
      await dialog.getByRole('button', { name: '推送' }).click()
      await page.waitForFunction(
        () => window.requests.some((item) => item.action === 'push') && window.requests.at(-1)?.action === 'status'
      )
      const push = await page.evaluate(() => window.requests.find((item) => item.action === 'push'))
      assert.deepEqual(push, {
        target,
        kind: 'git',
        action: 'push',
        branch: 'feature/adaptive-login',
        upstream: 'origin/feature/adaptive-login'
      })
    }
    if (kind === 'sshGit') {
      await page.setViewportSize({ width: 655, height: 690 })
      await page.evaluate(() => {
        window.mask = true
        window.show('sshGit', 'dark', 'enUS')
      })
      await button('Push').waitFor()
      assert.ok(!(await page.locator('.vc-workspace').textContent()).includes('dev.example.org'))
      assert.ok(await page.locator('.vc-workspace').evaluate((el) => el.scrollWidth <= el.clientWidth))
      await page.setViewportSize({ width: 1220, height: 716 })
      await page.evaluate(() => {
        window.mask = false
        window.disconnected = true
        window.show('sshGit')
      })
      await page.getByRole('alert').filter({ hasText: 'SSH 会话已结束' }).waitFor()
      assert.equal(await button('推送').count(), 0)
      await page.evaluate(() => {
        window.disconnected = false
      })
    }
  }
  // The old SSH locate must not be adopted after disconnect and reconnect.
  await page.evaluate(() => {
    window.show('workspace')
    window.requests = []
    const original = window.fileterm.versionControl
    window.originalVersionControl = original
    window.fileterm.versionControl = async (target, kind, request) => {
      if (request.action === 'locate' && !window.releaseLocate) {
        window.requests.push({ target, kind, ...request })
        return new Promise((resolve) => {
          window.releaseLocate = resolve
        })
      }
      return original(target, kind, request)
    }
    window.show('sshGit')
  })
  await page.waitForFunction(() => Boolean(window.releaseLocate))
  await page.evaluate(() => {
    window.disconnected = true
    window.show('sshGit')
  })
  await page.getByRole('alert').filter({ hasText: 'SSH 会话已结束' }).waitFor()
  await page.evaluate(() => {
    window.disconnected = false
    window.show('sshGit')
  })
  await page.getByRole('alert').filter({ hasText: 'SSH 会话已结束' }).waitFor({ state: 'hidden' })
  await page.evaluate(() => window.releaseLocate({ workingCopy: '/stale', kind: 'git' }))
  await page.waitForFunction(() => window.requests.filter((item) => item.action === 'locate').length === 2)
  await page.waitForFunction(() => document.querySelector('.vc-workspace input')?.value === '/srv/projects/Atlas')
  assert.ok(!(await page.locator('.vc-workspace').textContent()).includes('/stale'))
  await page.evaluate(() => {
    window.fileterm.versionControl = window.originalVersionControl
    delete window.releaseLocate
  })
  await page.evaluate(() => {
    window.requests = []
    window.show('localEmpty', 'dark')
  })
  await page.locator('.vc-recent-card').waitFor()
  assert.equal(await page.locator('.vc-workspace [role="alert"]').count(), 0)
  await button('回到首页').waitFor()
  const recentItems = page.locator('.vc-recent-card .vc-recent-item')
  assert.equal(await recentItems.count(), 2)
  assert.ok((await recentItems.nth(0).textContent()).includes('Atlas-SVN'))
  await page.locator('.vc-recent-card .vc-recent-item').nth(1).getByRole('button', { name: '置顶常用路径' }).click()
  assert.ok((await recentItems.nth(0).textContent()).includes('Atlas'))
  assert.ok(!(await recentItems.nth(0).textContent()).includes('Atlas-SVN'))
  await screenshot('local-recent')
  await button('回到首页').click()
  assert.equal(await page.evaluate(() => window.backedHome), true)
  await page.locator('.vc-recent-card .vc-recent-item').nth(0).locator('.vc-recent-open').click()
  await page.locator('.vc-added').waitFor()
  await page.locator('.vc-recent-trigger').click()
  await page.locator('.vc-recent-popover').waitFor()
  await page.locator('.vc-recent-popover .vc-recent-item').nth(1).getByRole('button', { name: '从记录中移除' }).click()
  assert.equal(await page.locator('.vc-recent-popover .vc-recent-item').count(), 1)
  await page.keyboard.press('Escape')
  assert.equal(await page.locator('.vc-recent-popover').count(), 0)
  await page.evaluate(() => {
    window.extraStaged = false
    window.requests = []
    window.show('localGit', 'dark', 'zhCN', 'fileterm', null)
  })
  await page.locator('.vc-nav img.ft-file-icon').first().waitFor()
  await page.locator('.vc-review-path img.ft-file-icon').waitFor()
  assert.equal(await page.locator('.vc-file svg.ft-file-icon').count(), 0)
  await check('未暂存 · src/theme/layout.css').check()
  assert.equal(await check('未暂存 · src/theme/layout.css').isChecked(), true)
  await page.evaluate(() => {
    window.extraStaged = true
    window.dispatchEvent(new Event('focus'))
  })
  await page.locator('.vc-group').first().getByRole('button', { name: 'src/components/AutoRefresh.tsx' }).waitFor()
  assert.equal(await check('未暂存 · src/theme/layout.css').isChecked(), true)
  assert.equal(await page.locator('.vc-workspace [role="alert"]').count(), 0)
  await page.evaluate(() => {
    window.extraStaged = false
  })
  await page.evaluate(() => window.show('files'))
  const launch = button('版本控制')
  await launch.waitFor()
  assert.equal((await launch.textContent()).trim(), '')
  for (const width of [1024, 780, 660]) {
    await page.setViewportSize({ width, height: 640 })
    assert.ok(
      await launch.evaluate((node) => {
        const bounds = node.getBoundingClientRect()
        return (
          bounds.left >= 0 &&
          bounds.right <= window.innerWidth &&
          node.contains(document.elementFromPoint((bounds.left + bounds.right) / 2, (bounds.top + bounds.bottom) / 2))
        )
      }),
      'version control launcher must remain clickable at ' + width
    )
  }
  await launch.click()
  await page.locator('.vc-added').waitFor()
  assert.equal((await last()).target.tabId, 'ssh-7')
  assert.deepEqual(errors, [])
  console.log(
    'Local and SSH Git/SVN, session binding, staging, history, commit selection, masking, disconnection and narrow layouts passed'
  )
  console.log('SVN connection, preview, historical export, checkout, diff, commit selection and narrow layout passed')
} finally {
  await browser?.close()
  await server?.close()
  rmSync(directory, { recursive: true, force: true })
}
