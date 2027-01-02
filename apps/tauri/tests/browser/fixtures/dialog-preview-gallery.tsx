import { SerialTransferPanel } from '../../../src/renderer/features/serial/serial-transfer-panel'
import { SerialQuickSendPanel } from '../../../src/renderer/features/serial/serial-quick-send-panel'
import React from 'react'
import { DropdownSelect } from '../../../src/renderer/components/common/dropdown-select/dropdown-select'
import { DesktopPreview } from './desktop-preview'
import { version } from '../../../../../package.json'
import { HomeWorkspace } from '../../../src/renderer/features/workspace/home-workspace'
import { SessionLockScreen } from '../../../src/renderer/features/security/session-lock-screen'
import { ServerPreview, serverApi, updatePreviews } from './server-preview'
import { ToolPreview } from './tool-preview'
import { VersionPreview, versionApi, svnProfile } from './version-preview'
import { WorkspacePreview, fileMenuScenes, workspaceApi } from './workspace-preview'
import { withParentRow } from '../../../src/renderer/app/app-utils'
import { FileManager } from '../../../src/renderer/features/files/file-manager'
import proxyRegions from '../../../../gpui/src/visual/proxy_regions.json'
import keyRegions from '../../../../gpui/src/visual/key_regions.json'
import backgroundRegions from '../../../../gpui/src/visual/background_regions.json'
import approvalRegions from '../../../../gpui/src/visual/approval_regions.json'
import importPlan from '../../../../gpui/src/visual/import_regions.json'
import managerRegions from '../../../../gpui/src/visual/manager_regions.json'
import callEntries from '../../../../gpui/src/visual/record_regions.json'
import agentSetup from '../../../../gpui/src/visual/agent_regions.json'
import sessionRegions from '../../../../gpui/src/visual/session_regions.json'
import sessionFixture from '../../../../gpui/src/session/fixture.json'
import { createRoot } from 'react-dom/client'
import { flushSync } from 'react-dom'
import { applyThemeVariables } from '../../../src/renderer/app/theme-config.ts'
import { formatAppError } from '../../../src/renderer/app/app-error-utils'
import { DEFAULT_SSH_CONNECTION_DEFAULTS } from '@fileterm/core'
import editorRegions from '../../../../gpui/src/visual/editor_regions.json'
import authRegions from '../../../../gpui/src/visual/auth_regions.json'
import { defaultForm, profileToForm } from '../../../src/renderer/app/app-data.ts'
import { createDefaultThemeConfig } from '../../../../../packages/core/src/index.ts'
import { setLocale, t } from '../../../src/renderer/i18n.ts'
import '../../../src/renderer/styles/index.css'

import { ConfirmActionDialog } from '../../../src/renderer/components/common/confirm-action-dialog/confirm-action-dialog.tsx'
import { SensitiveInputDialog } from '../../../src/renderer/components/common/sensitive-input-dialog/sensitive-input-dialog.tsx'
import { RootAccessModal } from '../../../src/renderer/features/files/root-access-modal.tsx'
import { FileActionModal } from '../../../src/renderer/features/files/file-action-modal.tsx'
import { FilePermissionModal } from '../../../src/renderer/features/files/file-permission-modal.tsx'
import { ConflictResolutionModal } from '../../../src/renderer/features/files/conflict-resolution-modal.tsx'
import { CloseButton } from '../../../src/renderer/features/common/close-button'
import { FileEditorReadError } from '../../../src/renderer/features/files/file-editor-read-error'
import { FileEditorModal } from '../../../src/renderer/features/files/file-editor-modal.tsx'
import { SmbCredentialsModal } from '../../../src/renderer/features/files/smb-credentials-modal.tsx'
import { SmbSharePickerModal } from '../../../src/renderer/features/files/smb-share-picker-modal.tsx'
import { PathBookmarksButton } from '../../../src/renderer/features/files/path-bookmarks-button.tsx'
import { LoginPreview, loginApi } from './login-preview'
import { SshKeyboardInteractiveModal } from '../../../src/renderer/features/connections/ssh-keyboard-interactive-modal.tsx'
import { SshHostVerificationModal } from '../../../src/renderer/features/connections/ssh-host-verification-modal.tsx'
import { SshKeyPassphraseModal } from '../../../src/renderer/features/connections/ssh-key-passphrase-modal.tsx'
import { SudoPasswordPromptModal } from '../../../src/renderer/features/connections/sudo-password-prompt-modal.tsx'
import { BackupPasswordModal } from '../../../src/renderer/features/connections/backup-password-modal.tsx'
import { ConnectionModal } from '../../../src/renderer/features/connections/connection-modal.tsx'
import { ConnectionImportPreviewModal } from '../../../src/renderer/features/connections/connection-import-preview-modal.tsx'
import { ConnectionManagerModal } from '../../../src/renderer/features/connections/connection-manager-modal.tsx'
import { ProxyEditDialog } from '../../../src/renderer/features/proxies/proxy-edit-dialog.tsx'
import { TunnelEditDialog } from '../../../src/renderer/features/tunnels/tunnel-edit-dialog.tsx'
import { SshTunnelPanel } from '../../../src/renderer/features/workspace/ssh-tunnel-panel.tsx'
import { CommandEditorModal } from '../../../src/renderer/features/commands/command-editor-modal.tsx'
import { CommandManagerModal } from '../../../src/renderer/features/commands/command-manager-modal.tsx'
import { SshKeyNoteDialog } from '../../../src/renderer/features/ssh-keys/ssh-key-note-dialog.tsx'
import { ExternalOperationConfirmation } from '../../../src/renderer/features/connections/external-operation-confirmation.tsx'
import { PortableUpdateDialog } from '../../../src/renderer/features/common/portable-update-dialog.tsx'
import { ErrorBoundary } from '../../../src/renderer/features/common/error-boundary.tsx'
import { FeedbackBubbleViewport } from '../../../src/renderer/components/common/feedback-bubble/feedback-bubble'
import { SettingsModal } from '../../../src/renderer/features/settings/settings-modal/index.tsx'
import { ProcessWorkspace } from '../../../src/renderer/features/system/process-workspace.tsx'
import socketRows from '../../../../gpui/src/visual/socket_rows.json'
import processRows from '../../../../gpui/src/visual/process_rows.json'
import { NetworkConnectionsWorkspace } from '../../../src/renderer/features/system/network-connections-workspace.tsx'
import { AiCopilotComposer } from '../../../src/renderer/features/ai/ai-copilot-composer.tsx'
import { McpCallLogPage } from '../../../src/renderer/features/workspace/mcp-call-log-page.tsx'
import { ServerCommandBatchDialog } from '../../../src/renderer/features/server-management/server-command-batch-dialog.tsx'

const rootElement = document.getElementById('root')!
const reactRoot = createRoot(rootElement)
const noop = () => {}
const asyncNoop = async () => undefined
const bookmarks = [
  { id: 'configs', scope: 'local', path: '/srv/config', name: 'config', type: 'folder' },
  { id: 'backups', scope: 'local', path: '/srv/backups', name: 'backups', type: 'folder' }
]
const networkSnapshot = {
  source: 'ss',
  truncated: false,
  sockets: [
    {
      pid: 1942,
      process: 'nginx',
      protocol: 'tcp',
      localAddress: '0.0.0.0',
      localPort: 443,
      remoteAddress: '0.0.0.0',
      remotePort: 0,
      bytesSent: 148921,
      bytesReceived: 70422,
      listening: true,
      peerCount: 3,
      peers: ['10.0.0.12', '10.0.0.18', '10.0.0.21']
    },
    {
      pid: 2681,
      process: 'sshd',
      protocol: 'tcp6',
      localAddress: '::',
      localPort: 22,
      remoteAddress: '::',
      remotePort: 0,
      bytesSent: 1204,
      bytesReceived: 2482,
      listening: true,
      peerCount: 0,
      peers: []
    }
  ]
}

const previewFileterm = {
  platform: 'browser',
  getUiStateItem: async () => null,
  setUiStateItem: async () => undefined,
  getPathBookmarks: async () => window.__previewBookmarks ?? bookmarks,
  updatePathBookmark: async (_scope, action, item) => {
    const current = [...(window.__previewBookmarks ?? bookmarks)]
    if (action === 'add') current.push({ ...item, id: 'added' })
    window.__previewBookmarks = current
    return current
  },
  listSshTunnels: async () => [],
  listCommandBatches: async () => [
    {
      id: 'history-preview',
      templateId: 'docker-ps',
      templateName: 'docker ps',
      command: 'docker ps',
      startedAt: '2026-11-21T02:27:06.000Z',
      results: [
        {
          profileId: 'nas',
          name: '群晖',
          status: 'failed',
          exitCode: 127,
          output: '',
          outputTruncated: false
        }
      ]
    }
  ],
  getNetworkConnections: async () => networkSnapshot,
  readMcpCallLog: async () => ({ items: [callEntries[0]], total: 1, hasMore: false, nextCursor: null }),
  deleteSshTunnel: async () => [],
  createSshTunnel: async () => [],
  logRendererError: async () => undefined
}
window.fileterm = previewFileterm

function shared() {
  return {
    isSubmitting: false,
    errorMessage: null,
    onClose: noop,
    onConfirm: noop
  }
}

function settings(theme, initialTab, inline = false, preferences = {}) {
  return (
    <SettingsModal
      theme={theme}
      themeConfig={createDefaultThemeConfig(theme.endsWith('light') ? 'light' : 'dark')}
      customThemes={[]}
      locale="zhCN"
      inline={inline}
      workspaceMode={inline ? 'server-management' : 'standard'}
      uiPreferences={initialTab === 'local-terminal' ? { localTerminalShells: { win32: 'pwsh.exe' } } : preferences}
      initialTab={initialTab}
      onLaunchLocalAgent={initialTab === 'agent' ? noop : undefined}
      onSetTheme={noop}
      onSetThemeConfig={noop}
      onSetCustomThemes={noop}
      onSetLocale={noop}
      onOpenLogsDirectory={noop}
      onClose={noop}
    />
  )
}

function AuthPreview({ id }) {
  const type = id.split('-')[1]
  const profile = {
    ...authRegions.base,
    ...authRegions[type],
    ...authRegions.overrides[id === 'auth-vnc-forward' ? 'proxy' : id.split('-')[2]],
    type
  }
  const [form, setForm] = React.useState(() => profileToForm(profile))
  const [busy, setBusy] = React.useState(false)
  return (
    <ConnectionModal
      standalone
      mode="edit"
      groupOptions={[t.defaultGroup]}
      profiles={id.startsWith('auth-vnc-') ? [profile, authRegions.jump] : [profile]}
      editingProfileId={profile.id}
      form={form}
      setForm={setForm}
      connectionDefaults={DEFAULT_SSH_CONNECTION_DEFAULTS}
      defaultTransferSidebarCollapsedByDefault={false}
      hasSavedPassword={profile.hasSavedPassword}
      hasSavedSudoPassword={profile.hasSavedSudoPassword}
      hasSavedSuPassword={profile.hasSavedSuPassword}
      hasSavedOtpSecret={profile.hasSavedOtpSecret}
      isSubmitting={busy}
      onClearHostFingerprint={() => {
        setForm((old) => ({ ...old, trustedHostFingerprint: '' }))
        setBusy(id === 'auth-ssh-busy')
      }}
      onClose={noop}
      onSubmit={asyncNoop}
      onTestConnection={async () => true}
    />
  )
}

function ProfilePreview({ id }) {
  const [form, setForm] = React.useState({
    ...defaultForm,
    ...editorRegions.fields,
    group: t.defaultGroup,
    ...(id === 'profile-interface-import' ? { sshNetworkInterface: editorRegions.binding } : {})
  })
  return (
    <ConnectionModal
      standalone
      mode="create"
      groupOptions={[t.defaultGroup]}
      profiles={
        id.startsWith('profile-jump-') ? editorRegions.jumpHosts : [{ ...svnProfile, tags: editorRegions.tags }]
      }
      form={form}
      setForm={setForm}
      connectionDefaults={DEFAULT_SSH_CONNECTION_DEFAULTS}
      defaultTransferSidebarCollapsedByDefault={false}
      hasSavedPassword={false}
      onClose={noop}
      onSubmit={async (event) => {
        event.preventDefault()
        return false
      }}
      onTestConnection={async () => true}
    />
  )
}

function SessionPreview({ id }) {
  const { tabs, sessions, localFiles, localPath } = sessionFixture
  const [activeTab, setActiveTab] = React.useState(tabs[0])
  React.useEffect(() => {
    if (id !== 'session-temporary') return
    const change = () => setActiveTab((current) => ({ ...current, id: 'other-pane' }))
    window.addEventListener('preview-switch-history-tab', change)
    return () => window.removeEventListener('preview-switch-history-tab', change)
  }, [id])
  return (
    <div
      className="session-preview-region session-bottom-panel"
      style={{ width: 1048, height: 427, display: 'flex', flexDirection: 'column' }}
    >
      <FileManager
        activeSession={sessions['terminal-demo']}
        activeTab={activeTab}
        activeView={id.startsWith('session-tunnel') ? 'tunnel' : id === 'session-files' ? 'file' : 'command'}
        localItems={withParentRow(localPath, localFiles)}
        localPath={localPath}
        localPanePath={localPath}
        localCutPaths={[]}
        remoteCutPaths={[]}
        remoteFileAccessMode="user"
        filePaneMode="local"
        commandPaneWidth={300}
        commandFolders={id.startsWith('session-command-') ? sessionRegions.folders : []}
        commandTemplates={
          id === 'session-command-param-blocked'
            ? [...sessionRegions.params, sessionRegions.blocked]
            : id.startsWith('session-command-param')
              ? sessionRegions.params
              : id === 'session-command-list'
                ? sessionRegions.templates
                : []
        }
        sendTargets={[{ tabId: activeTab.id, index: 2, title: activeTab.title }]}
        onSendTerminalCommand={async (command) => {
          if (id === 'session-temporary')
            await new Promise<void>((resolve) =>
              window.addEventListener(`preview-send-complete:${command}`, () => resolve(), { once: true })
            )
        }}
        onCommandPaneWidthChange={noop}
      />
    </div>
  )
}

function renderContent(id, theme) {
  if (id === 'dropdown-last-visible') {
    return (
      <div className="dropdown-preview" style={{ position: 'fixed', inset: 0, background: 'var(--bg-main)' }}>
        <div style={{ position: 'absolute', bottom: 12, right: 12, width: 180 }}>
          <DropdownSelect
            id="long-menu"
            value="1"
            forceCustomMenu
            menuPlacement="auto"
            options={Array.from({ length: 40 }, (_, i) => ({ value: String(i), label: 'Option ' + i }))}
            onChange={() => {}}
          />
        </div>
      </div>
    )
  }
  if (id.startsWith('desktop-')) return <DesktopPreview key={id} id={id} />
  if (authRegions.scenes.includes(id)) return <AuthPreview id={id} />
  if (editorRegions.scenes.includes(id)) return <ProfilePreview id={id} />
  if (id.startsWith('tool-') || id.startsWith('tasks-')) return <ToolPreview id={id} />
  if (id.startsWith('home-')) {
    const background = id.startsWith('home-background')
    return (
      <div className="fs-shell is-home-active">
        <div style={{ gridArea: '1 / 1 / -1 / -1', minHeight: 0 }}>
          <HomeWorkspace
            maskConnectionAddresses={id === 'home-call-masked'}
            profiles={
              id === 'home-overview' || id === 'home-card-hover'
                ? [...sessionFixture.profiles, { ...svnProfile, lastUsedAt: 122 }]
                : background
                  ? backgroundRegions.profiles
                  : id.startsWith('home-proxy-')
                    ? proxyRegions.profiles
                    : []
            }
            backgroundTabs={background ? backgroundRegions.tabs : []}
            sessions={background ? backgroundRegions.sessions : {}}
            onAttachBackgroundSession={noop}
            onCloseBackgroundSession={noop}
            onReconnectBackgroundSession={noop}
            theme={theme}
            locale="zhCN"
            overviewShowStats
            overviewShowRecent
            overviewShowAllConnections
            overviewShowQuickActions
            overviewSectionOrder={[]}
            isWorkspaceActive
            onOpenVersionControl={noop}
            tabBarProps={{
              activeHomeTabId: 'home',
              orderedTabs: [{ kind: 'local', id: 'home', key: 'home', tabKind: 'home', title: '新建标签' }]
            }}
          />
          {id.startsWith('home-approval-') ? (
            <ExternalOperationConfirmation
              request={id === 'home-approval-cli' ? approvalRegions.cli : approvalRegions.mcp}
              isSubmitting={id === 'home-approval-busy'}
              riskAcknowledged={id !== 'home-approval-pending'}
              onRiskAcknowledged={noop}
              onResolve={noop}
            />
          ) : null}
        </div>
      </div>
    )
  }
  if (id.startsWith('version-')) return <VersionPreview id={id} variant={theme.endsWith('light') ? 'light' : 'dark'} />
  if (id.startsWith('security-lock-')) return <SessionLockScreen mode="locked" onUnlock={async () => false} />
  if (id === 'custom-lock') return <SessionLockScreen mode="locked" />
  if (id.startsWith('server-'))
    return (
      <ServerPreview
        id={id}
        settings={settings(
          theme,
          updatePreviews[id] ? 'updates' : id === 'server-security' ? 'security' : 'local-terminal',
          true
        )}
      />
    )
  if (/^(workspace|tools|copilot)-/.test(id)) return <WorkspacePreview id={id} />
  if (id.startsWith('session-')) return <SessionPreview id={id} />
  const base = shared()
  if (id === 'smb-credentials')
    return <SmbCredentialsModal {...base} path="smb://nas.example/team" onCancel={noop} onSubmit={noop} />
  if (id === 'smb-shares')
    return (
      <SmbSharePickerModal
        {...base}
        path="smb://nas.example"
        shares={['team', 'archives', 'engineering']}
        onCancel={noop}
        onChangeCredentials={noop}
        onSubmit={noop}
      />
    )
  if (id === 'container-sudo') return <RootAccessModal {...base} containerSudo defaultSshUser="demo" onSubmit={noop} />
  if (id === 'root-access') return <RootAccessModal {...base} defaultSshUser="deploy" onSubmit={noop} />
  if (id === 'sudo-password')
    return (
      <SudoPasswordPromptModal
        {...base}
        request={{
          requestId: 'sudo-preview',
          kind: 'sudo',
          shellUser: 'deploy',
          host: 'server.example',
          cwd: '/srv/app',
          command: 'systemctl restart fileterm-agent'
        }}
        onCancel={noop}
        onSubmit={noop}
      />
    )
  if (id === 'sensitive-input-single' || id === 'sensitive-input') {
    const multiple = id === 'sensitive-input'
    return (
      <SensitiveInputDialog
        request={{
          id,
          title: '连接凭据',
          purpose: '为当前 MCP 操作补充所需的凭据。',
          target: 'Production · server.example',
          details: multiple
            ? [
                { label: '目标路径', value: '/srv/config/credentials.json' },
                { label: '字段', value: 'username、password、token' },
                { label: '写入格式', value: 'JSON 对象' }
              ]
            : [{ label: '服务', value: 'OpenAI · API Key' }],
          label: multiple ? 'JSON 凭据' : 'API Key',
          plainText: !multiple,
          multiline: multiple,
          privacyHint: '内容仅用于本次请求，不会保存到连接配置。'
        }}
        submitLabel={multiple ? '继续' : '确定'}
        onCancel={noop}
        onSubmit={noop}
      />
    )
  }
  if (id.startsWith('ssh-login')) return <LoginPreview id={id} />
  if (id === 'ssh-keyboard')
    return (
      <SshKeyboardInteractiveModal
        {...base}
        request={{
          requestId: 'keyboard-preview',
          host: 'server.example',
          port: 22,
          connectionName: 'Production',
          round: 2,
          prompts: [{ prompt: 'Verification code', echo: false }]
        }}
        onCancel={noop}
        onSubmit={noop}
      />
    )
  if (id === 'host-verification' || id === 'host-changed')
    return (
      <SshHostVerificationModal
        {...base}
        request={{
          requestId: `host-${id}`,
          host: 'server.example',
          port: 22,
          connectionName: 'Production',
          fingerprint: 'SHA256:Kj8rWQ...8V0uJw',
          knownFingerprint: id === 'host-changed' ? 'SHA256:Previous...Fingerprint' : undefined
        }}
        onReject={noop}
        onAcceptOnce={noop}
        onAcceptAndSave={noop}
      />
    )
  if (id === 'key-passphrase')
    return (
      <SshKeyPassphraseModal
        {...base}
        request={{
          requestId: 'passphrase-preview',
          connectionName: 'Production',
          keyName: 'id_ed25519',
          reason: 'required'
        }}
        onCancel={noop}
        onSubmit={noop}
      />
    )
  if (id === 'backup-password')
    return (
      <BackupPasswordModal
        {...base}
        request={{ requestId: 'backup-preview', operation: 'upload', provider: 'WebDAV' }}
        onCancel={noop}
        onSubmit={noop}
      />
    )
  if (id === 'new-file' || id === 'rename-file')
    return (
      <FileActionModal
        confirmLabel={id === 'new-file' ? t.create : t.rename}
        inputLabel={t.fileName}
        initialValue={id === 'rename-file' ? 'production.yaml' : ''}
        onClose={noop}
        onConfirm={noop}
        title={id === 'new-file' ? t.newFile : t.rename}
      />
    )
  if (id === 'file-permissions')
    return (
      <FilePermissionModal
        {...base}
        fileName="deploy.sh"
        fileType="file"
        initialPermission="-rwxr-xr--"
        ownerGroup="deploy:ops"
        supportsRecursive={false}
        targetPath="/srv/app/bin/deploy.sh"
        onSubmit={noop}
      />
    )
  if (id === 'file-conflict') return <ConflictResolutionModal name="production.yaml" onClose={noop} onResolve={noop} />
  if (id === 'bookmarks' || id === 'bookmarks-saved' || id.startsWith('bookmarks-remove-'))
    return (
      <div className="preview-bookmark-host">
        <PathBookmarksButton
          scope="local"
          path={id === 'bookmarks-saved' ? '/srv/config' : '/srv/projects'}
          onOpen={noop}
        />
      </div>
    )
  if (id === 'runtime-tunnel') return <SshTunnelPanel tabId="preview-tab" />
  if (id === 'proxy-profile' || id === 'proxy-standalone' || id === 'proxy-test-target')
    return (
      <ProxyEditDialog
        key={id === 'proxy-test-target' ? (window.__previewProxy?.id ?? 'new') : id}
        initialProxy={id === 'proxy-test-target' ? window.__previewProxy : undefined}
        isOpen
        isSubmitting={false}
        standalone={id === 'proxy-standalone'}
        onClose={noop}
        onSave={asyncNoop}
        onTest={async (input) => {
          window.__previewProxyTest = input
          return { success: true, latencyMs: 12 }
        }}
      />
    )
  if (id === 'tunnel-profile' || id === 'tunnel-standalone')
    return (
      <TunnelEditDialog
        isOpen
        isSubmitting={false}
        standalone={id === 'tunnel-standalone'}
        onClose={noop}
        onSave={asyncNoop}
      />
    )
  if (id === 'command-editor' || id === 'command-standalone' || id === 'command-draft-no-cr')
    return (
      <CommandEditorModal
        folders={[{ id: 'ops', name: 'Operations', type: 'command-folder', parentId: undefined, order: 0 }]}
        initialValue={
          id === 'command-draft-no-cr'
            ? {
                name: '',
                description: '',
                command: "printf 'a&b=中'",
                appendCarriageReturn: false
              }
            : {
                name: 'Restart service',
                description: 'Restart a system service on the remote host.',
                command: 'sudo systemctl restart [p#1]',
                parentId: 'ops',
                appendCarriageReturn: true
              }
        }
        mode="create"
        standalone={id === 'command-standalone' || id === 'command-draft-no-cr'}
        onClose={noop}
        onSubmit={asyncNoop}
      />
    )
  if (id === 'batch-command')
    return (
      <ServerCommandBatchDialog
        mode={{
          type: 'prepare',
          message: t.serverBatchConnectFirst,
          connect: { label: '连接 群晖', onConnect: noop }
        }}
        folders={[]}
        templates={[]}
        onClose={noop}
      />
    )
  if (id === 'batch-preview-resolved')
    return (
      <ServerCommandBatchDialog
        mode={{
          type: 'run',
          targets: [{ profileId: 'p', tabId: 't', sessionRevision: 'rev', name: 'Host', address: 'masked' }]
        }}
        folders={[]}
        templates={[
          {
            id: 'template',
            name: 'Example',
            type: 'command-template',
            command: 'echo [p#3]|[p#1]|[p#0]|[p#3]',
            order: 0,
            appendCarriageReturn: true
          }
        ]}
        onClose={noop}
      />
    )
  if (id === 'batch-history')
    return <ServerCommandBatchDialog mode={{ type: 'history' }} folders={[]} templates={[]} onClose={noop} />
  if (
    [
      'connection-editor',
      'connection-network',
      'connection-standalone',
      'connection-svn',
      'connection-svn-edit',
      'connection-saved',
      'connection-test-error',
      'connection-confirmation-timeout'
    ].includes(id)
  ) {
    const svn = id.startsWith('connection-svn')
    const editing = id === 'connection-svn-edit'
    return (
      <ConnectionModal
        errorMessage={
          id === 'connection-confirmation-timeout'
            ? formatAppError('测试连接', new Error('连接确认未能及时完成，请重试。'), 'zhCN')
            : id === 'connection-test-error'
              ? formatAppError(
                  '测试连接',
                  'command error: SSH hop 1 (Production): SSH connect failed: Connection refused',
                  'zhCN'
                )
              : null
        }
        groupOptions={svn ? [t.defaultGroup] : ['Production', 'Staging']}
        connectionDefaults={{}}
        defaultTransferSidebarCollapsedByDefault={false}
        mode={editing ? 'edit' : 'create'}
        profiles={editing ? [{ ...svnProfile, hasSavedPassword: true }] : []}
        hasSavedPassword={editing}
        editingProfileId={editing ? svnProfile.id : null}
        standalone={
          svn ||
          id === 'connection-standalone' ||
          id === 'connection-test-error' ||
          id === 'connection-confirmation-timeout' ||
          id === 'connection-saved'
        }
        form={
          svn
            ? {
                ...defaultForm,
                ...svnProfile,
                group: t.defaultGroup,
                localPath: '/work/docs',
                remotePath: editing ? 'https://svn.example.com/manual' : svnProfile.remotePath
              }
            : { ...defaultForm, name: 'Production', host: 'server.example', username: 'deploy' }
        }
        setForm={noop}
        onClose={noop}
        onSubmit={async (event) => {
          event.preventDefault()
          return id === 'connection-saved'
        }}
        onTestConnection={async () => true}
      />
    )
  }
  if (id === 'key-import' || id === 'key-note')
    return (
      <SshKeyNoteDialog
        folders={[{ id: 'servers', name: 'Servers' }]}
        initialFolderId="servers"
        initialNote="production-api"
        initialSourcePath={id === 'key-import' ? '/Users/demo/.ssh/id_ed25519' : undefined}
        isSubmitting={false}
        mode={id === 'key-import' ? 'import' : 'edit'}
        onClose={noop}
        onSubmit={noop}
      />
    )
  if (id === 'call-detail') return <McpCallLogPage onTotalChange={noop} />
  if (id === 'mcp-approval')
    return (
      <ExternalOperationConfirmation
        isSubmitting={false}
        riskAcknowledged
        onRiskAcknowledged={noop}
        onResolve={noop}
        request={approvalRegions.mcp}
      />
    )
  if (id === 'delete-confirm' || id.startsWith('close-confirm')) {
    const close = id.startsWith('close-confirm')
    return (
      <ConfirmActionDialog
        cancelLabel={t.cancel}
        confirmLabel={close ? '退出应用' : '删除'}
        confirmVariant="danger"
        description={close ? '未保存的更改将会丢失。' : '此操作无法撤销。'}
        onClose={noop}
        onConfirm={noop}
        title={close ? '确认退出 FileTerm？' : '删除此连接？'}
      />
    )
  }
  if (id === 'portable-update') return <PortableUpdateDialog onClose={noop} onOpenReleasePage={noop} />
  if (id.startsWith('file-editor-read-')) {
    return (
      <div aria-busy={false} className="standalone-shell file-editor-window">
        <div className={`modal-card file-editor-modal ${theme === 'dark' ? 'file-editor-modal--dark' : ''} standalone`}>
          <header className="file-editor-header" data-tauri-drag-region="deep">
            <div className="file-editor-title">
              <strong>app.yaml</strong>
            </div>
            <div className="file-editor-header-actions">
              <CloseButton onClick={noop} size="compact" />
            </div>
          </header>
          <FileEditorReadError message="读取文件失败" busy={id.endsWith('-busy')} retry={noop} />
        </div>
      </div>
    )
  }
  if (id.startsWith('file-editor')) {
    const pending = id.endsWith('-saving')
    const failed = id.endsWith('-failure')
    return (
      <>
        <FileEditorModal
          standalone={id !== 'file-editor'}
          errorMessage={failed ? '保存失败' : null}
          file={{
            path: '/srv/config/app.yaml',
            name: 'app.yaml',
            source: 'remote',
            encoding: 'utf-8',
            content: 'server:\n  host: 0.0.0.0\n  port: 8080\n\nlogging:\n  level: info\n'
          }}
          isBusy={pending}
          isDirty={id !== 'file-editor'}
          isSaving={pending}
          themeMode={theme}
          onClose={noop}
          onReloadWithEncoding={noop}
          onSave={noop}
        />
        {id.endsWith('-discard') && (
          <ConfirmActionDialog
            title={t.fileEditorDiscardChangesTitle}
            description={t.fileEditorDiscardChangesDescription}
            confirmLabel={t.fileEditorDiscardChanges}
            onConfirm={noop}
            onClose={noop}
          />
        )}
      </>
    )
  }
  const deleteManagerItem = id.endsWith('-deleting')
    ? () => new Promise<never>(noop)
    : id.endsWith('-failure')
      ? () => Promise.reject(new Error('项目已更改，请重新核对。'))
      : asyncNoop
  if (id.startsWith('connection-import')) {
    const items = id.endsWith('-invalid')
      ? importPlan.items.slice(-1)
      : id.endsWith('-scroll')
        ? Array.from({ length: 18 }, (_, i) => ({
            ...importPlan.items[i % 3],
            id: String(i),
            name: 'Server ' + (i + 1)
          }))
        : importPlan.items
    return (
      <>
        {renderContent('connection-manager', theme)}
        <ConnectionImportPreviewModal
          plan={{ id: importPlan.id, items }}
          onClose={noop}
          onCommit={id.endsWith('-busy') ? () => new Promise<never>(noop) : asyncNoop}
        />
      </>
    )
  }
  if (id === 'connection-manager' || id.startsWith('manage-connection-'))
    return (
      <ConnectionManagerModal
        standalone
        profiles={managerRegions.profiles}
        folders={managerRegions.folders}
        onClose={noop}
        onCreate={noop}
        onDeleteProfile={deleteManagerItem}
        onEditProfile={asyncNoop}
        onOpenProfile={noop}
        onCreateFolder={asyncNoop}
        onDeleteFolder={asyncNoop}
        onUpdateFolder={asyncNoop}
        onUpdateOrder={asyncNoop}
        onImportConnections={noop}
        onExportConnections={noop}
      />
    )
  if (id === 'command-manager' || id.startsWith('manage-command-'))
    return (
      <CommandManagerModal
        standalone
        commandFolders={managerRegions.commandFolders}
        commandTemplates={managerRegions.commandTemplates}
        onClose={noop}
        onCreateFolder={asyncNoop}
        onDeleteFolder={asyncNoop}
        onUpdateFolder={asyncNoop}
        onUpdateOrder={asyncNoop}
        onCreateCommand={asyncNoop}
        onUpdateCommand={asyncNoop}
        onDeleteCommand={deleteManagerItem}
      />
    )
  if (id === 'settings' || id.startsWith('settings-file-icons')) return settings(theme, 'interface')
  if (id === 'settings-local-terminal') return settings(theme, 'local-terminal')
  if (id.startsWith('settings-security')) return settings(theme, 'security')
  if (id === 'settings-sync-conflict') {
    return (
      <>
        {settings(theme, 'sync')}
        <FeedbackBubbleViewport />
      </>
    )
  }
  if (id.startsWith('settings-sync')) return settings(theme, 'sync')
  if (id === 'settings-update-route-remove')
    return settings(theme, 'updates', false, {
      updateRoutes: { selected: 'github', builtins: ['https://gh-proxy.com'], custom: [] }
    })
  if (id === 'settings-updates') return settings(theme, 'updates')
  if (id.startsWith('settings-agent')) {
    const mcpAgent =
      id === 'settings-agent-full'
        ? { operationPolicy: 'full-access' }
        : id === 'settings-agent-profiles'
          ? { connectionScope: 'selected-connections', allowedProfileIds: ['agent-ssh'] }
          : {}
    return settings(theme, 'agent', false, { mcpAgent })
  }
  if (id.startsWith('settings-ai')) return settings(theme, 'ai')
  if (id === 'serial-transfer-picker')
    return (
      <div className="serial-toolbar" style={{ width: 900, padding: 8 }}>
        <SerialTransferPanel tabId="preview" revision="preview" connected />
      </div>
    )
  if (id === 'serial-quick-loop')
    return (
      <div className="serial-toolbar" style={{ width: 900, padding: 8 }}>
        <SerialQuickSendPanel profileId="preview" tabId="preview" revision="preview" connected />
      </div>
    )
  if (id === 'error-dialog')
    return (
      <ErrorBoundary key={id}>
        <ThrowPreviewError />
      </ErrorBoundary>
    )
  if (id.startsWith('process-')) {
    const state = id.slice('process-'.length)
    const session = {
      connected: state !== 'disconnected',
      capabilities: { resourceMonitoring: state !== 'unsupported' },
      monitoring: { phase: ['starting', 'stopped', 'delayed'].includes(state) ? state : 'healthy' },
      systemMetrics: { topProcesses: processRows }
    }
    return (
      <div style={{ width: '100vw', height: '100vh' }}>
        <ProcessWorkspace
          session={session as unknown as import('@fileterm/core').SessionSnapshot}
          initialPid={['selected', 'narrow'].includes(state) ? 218 : undefined}
        />
      </div>
    )
  }
  if (id.startsWith('sockets-'))
    return (
      <div style={{ width: '100vw', height: '100vh' }}>
        <NetworkConnectionsWorkspace
          tabId="preview-tab"
          connected={id !== 'sockets-disconnected'}
          isActive
          maskConnectionAddresses={id === 'sockets-masked'}
          accessMode="user"
          accessUser="deploy"
          privilegeBusy={false}
          onToggleAccessMode={noop}
        />
      </div>
    )
  if (id === 'network-toolbar' || id === 'network-toolbar-hover')
    return (
      <NetworkConnectionsWorkspace
        tabId="preview-tab"
        connected
        isActive
        maskConnectionAddresses={false}
        accessMode="user"
        accessUser="deploy"
        privilegeBusy={false}
        onToggleAccessMode={noop}
      />
    )
  if (id === 'ai-composer') {
    const provider = {
      id: 'openai',
      name: 'OpenAI',
      kind: 'openai-responses',
      baseUrl: 'https://api.openai.com/v1',
      model: 'gpt-5.6',
      models: ['gpt-5.6', 'gpt-5.6-mini'],
      enabled: true,
      hasApiKey: true,
      usable: true,
      isDefault: true,
      allowNoAuth: false,
      allowInsecureHttp: false
    }
    return (
      <div
        className="ai-preview-shell"
        style={{
          display: 'grid',
          width: 1200,
          height: 700,
          gridTemplateRows: '52px minmax(0, 1fr) auto',
          background: 'var(--surface-panel)',
          color: 'var(--text-primary)'
        }}
      >
        <header
          className="ai-preview-header"
          style={{ padding: '16px 20px', borderBottom: '1px solid var(--border-subtle)' }}
        >
          AI Copilot <span>Conversation</span>
        </header>
        <div className="ai-preview-empty" style={{ display: 'grid', placeItems: 'center', color: 'var(--text-muted)' }}>
          Ask a question about your current workspace.
        </div>
        <AiCopilotComposer
          canChat
          copilotMode="pure-conversation"
          copilotModeDescription={() => 'Chat with context from the current terminal.'}
          copilotModeIconName={() => 'message'}
          currentProvider={provider}
          draft="Summarize the latest service logs and suggest next steps."
          isContextPreviewing={false}
          isStreaming={false}
          isTerminalTarget
          onComposerKeyDown={noop}
          providers={[provider]}
          referenceTerminal
          reasoningEffort="medium"
          requiresTerminalContext={false}
          selectCopilotMode={noop}
          selectModel={noop}
          selectProvider={noop}
          selectReasoningEffort={noop}
          selectedModel="gpt-5.6"
          selectedProviderId="openai"
          send={asyncNoop}
          setDraft={noop}
          stop={asyncNoop}
          toggleTerminalReference={noop}
          composerCompositionRef={{ current: false }}
        />
      </div>
    )
  }
  return <div />
}

function ThrowPreviewError() {
  throw new Error('The renderer could not load this view.')
}

window.renderPreview = (id, mode, shape) => {
  const theme = mode === 'light' ? 'fileterm-light' : 'fileterm-dark'
  document.documentElement.dataset.buttonShape = shape === 'classic' ? 'classic' : 'pill'
  setLocale(id === 'workspace-close-active-en' ? 'enUS' : 'zhCN')
  window.__previewBookmarks = id === 'bookmarks-saved' ? bookmarks : undefined
  previewFileterm.listSshTunnels = async () =>
    id === 'session-tunnel-list' || id.startsWith('session-tunnel-delete-') ? sessionRegions.tunnels : []
  window.fileterm =
    id.startsWith('server-') ||
    id.startsWith('settings-ai') ||
    id.startsWith('settings-agent') ||
    id.startsWith('settings-file-icons') ||
    id.startsWith('settings-security') ||
    id.startsWith('settings-sync') ||
    ['settings-local-terminal', 'settings-updates', 'settings-update-route-remove'].includes(id)
      ? {
          ...previewFileterm,
          ...serverApi,
          // macOS presents an OS-owned select outside the captured DOM.
          platform:
            id.startsWith('settings-file-icons') && id.endsWith('-open')
              ? 'linux'
              : id.startsWith('settings-file-icons') || id.startsWith('settings-agent')
                ? 'darwin'
                : serverApi.platform,
          getUiPreferences: async () => ({
            ...(await serverApi.getUiPreferences()),
            ...(id === 'settings-update-route-remove'
              ? { updateRoutes: { selected: 'github', builtins: ['https://gh-proxy.com'], custom: [] } }
              : {})
          }),
          onUpdateStatus: (listener) => {
            if (id === 'settings-update-route-remove') listener({ state: 'idle', updateMode: 'in-app' })
            return noop
          },
          getMcpAgentSetup: async () => agentSetup,
          setUiPreferences: async (patch) => patch,
          writeClipboardText: async () => {},
          getConnectionLibrary: async () => ({
            profiles:
              id === 'settings-agent-profiles'
                ? [
                    {
                      id: 'agent-ssh',
                      name: 'Demo SSH',
                      type: 'ssh',
                      host: 'demo.example',
                      port: 22,
                      hasSavedPassword: true
                    },
                    {
                      id: 'agent-ftp',
                      name: 'Archive FTP',
                      type: 'ftp',
                      host: 'archive.example',
                      port: 2121,
                      hasSavedPassword: false
                    }
                  ]
                : [],
            folders: []
          }),
          ...(id === 'settings-sync-conflict'
            ? {
                uploadWebDavSync: async () => {
                  throw new Error('WebDAV ETag 冲突：远端文件已被其他设备修改')
                }
              }
            : {}),
          ...(id === 'settings-sync-s3-busy' ? { testWebDavSync: () => new Promise<never>(() => {}) } : {}),
          getWebDavSyncConfig: async () => ({
            enabled: true,
            url: 'https://dav.example.invalid',
            remotePath: 'fileterm-connections.json',
            lastSyncedAt: '2026-08-19T15:09:53Z'
          }),
          getS3BackupConfig: async () => ({
            enabled: false,
            provider: 'custom',
            remotePath: 'fileterm-connections.json'
          }),
          getUpdateStatus: async () =>
            updatePreviews[id] ?? {
              state: 'idle',
              updateMode: id === 'settings-update-route-remove' ? 'in-app' : 'release-page'
            }
        }
      : id.startsWith('settings')
        ? undefined
        : /^(workspace|tools|copilot)-/.test(id)
          ? { ...previewFileterm, ...workspaceApi }
          : previewFileterm
  if (id.startsWith('tool-') || id.startsWith('tasks-'))
    window.fileterm = {
      ...previewFileterm,
      ...versionApi('version-empty'),
      onTransferUpdate: () => noop,
      pauseTransfer: () => new Promise(noop),
      resumeTransfer: () => new Promise(noop),
      clearTransfers: () => new Promise(noop),
      discardTransfer: () => new Promise(noop),
      listLocalDirectory: async () => ({ path: 'fixture', items: [] }),
      browseTransferDirectory: async () =>
        id.startsWith('tool-transfer-copy-')
          ? [
              {
                name: 'production.yaml',
                path: '/home/demo/production.yaml',
                type: 'file',
                size: '128 B',
                modified: '-',
                permission: '-',
                ownerGroup: '-'
              }
            ]
          : [],
      downloadRemotePath: () => new Promise(noop)
    }
  if (id.startsWith('sockets-')) {
    window.fileterm = {
      ...previewFileterm,
      getNetworkConnections: async () => {
        if (id === 'sockets-loading') return new Promise(noop)
        if (id === 'sockets-denied') throw new Error('SS_REQUIRED')
        if (id === 'sockets-unsupported') throw new Error('PLATFORM_UNSUPPORTED')
        if (id === 'sockets-failure') throw new Error('NETWORK_SESSION_UNAVAILABLE')
        if (id === 'sockets-netstat')
          return {
            source: 'netstat',
            truncated: true,
            sockets: socketRows.map((row) => ({ ...row, rxBytes: null, txBytes: null }))
          }
        return {
          source: 'ss',
          truncated: false,
          sockets: socketRows.map((row) => ({ ...row, txBytesSource: 'acked' }))
        }
      }
    }
  }
  if (id.startsWith('tools-tmux-attach') || /^tools-\w+-filter$/.test(id))
    window.fileterm = {
      ...previewFileterm,
      ...workspaceApi,
      platform: 'darwin',
      writeTerminal: async () => {
        if (id.endsWith('-error')) throw '主机工具查询失败'
        return new Promise(noop)
      }
    }
  let samples = 0
  if (
    id.startsWith('tools-containers-output-') ||
    id === 'tools-containers-logs' ||
    id.startsWith('tools-containers-list-') ||
    id.startsWith('tools-containers-auth-') ||
    id === 'tools-tmux-list-missing'
  )
    window.fileterm = {
      ...previewFileterm,
      ...workspaceApi,
      platform: 'darwin',
      queryHostTool: async (tab, revision, query, elevated) => {
        if (elevated) {
          if (id.endsWith('-busy')) return new Promise(noop)
          return { exitCode: 1, output: 'permission denied docker.sock' }
        }
        if (id.endsWith('-list-missing') && ['tmux', 'containers'].includes(query.kind))
          return {
            exitCode: 127,
            output: query.kind === 'tmux' ? 'HOST_TOOLS_TMUX_UNAVAILABLE' : 'HOST_TOOLS_DOCKER_UNAVAILABLE'
          }
        if (id.endsWith('-list-denied') && query.kind === 'containers')
          return { exitCode: 1, output: 'permission denied docker.sock' }
        if (id.endsWith('-list-stats') && query.kind === 'containerStats' && ++samples > 1)
          return { exitCode: 0, output: 'partial', outputTruncated: true }
        if (query.kind !== 'containerDetails') return workspaceApi.queryHostTool(tab, revision, query)
        if (id.endsWith('-busy')) return new Promise(noop)
        if (id.endsWith('-failure')) throw '主机工具查询失败'
        const result = await workspaceApi.queryHostTool(tab, revision, query)
        if (id.endsWith('-empty')) result.output = ''
        if (id.endsWith('-truncated')) result.outputTruncated = true
        return result
      }
    }
  if (id.startsWith('session-tunnel-delete-')) {
    window.fileterm = {
      ...previewFileterm,
      platform: 'darwin',
      deleteSshTunnel: async () => {
        if (id.endsWith('-busy')) return new Promise(noop)
        throw new Error('删除隧道失败，请重试。')
      }
    }
  }
  if (id.startsWith('settings-ai')) {
    const capability =
      id === 'settings-ai-budget'
        ? {
            first: {
              inputModalities: ['text', 'image'],
              reasoning: {
                mode: 'budget',
                parameter: 'thinking-budget',
                efforts: ['low', 'high'],
                budgets: { low: 512, high: 4096 }
              }
            }
          }
        : {}
    const preset =
      id === 'settings-ai-auto'
        ? { name: 'OpenAI Responses', kind: 'openai-responses', baseUrl: 'https://api.openai.com/v1' }
        : {}
    window.fileterm = {
      ...window.fileterm,
      platform: 'darwin',
      listAiProviders: async () =>
        (await workspaceApi.listAiProviders()).map((p) => ({
          ...p,
          ...preset,
          modelCapabilities: capability,
          hasApiKey: true
        })),
      testAiProvider: () => new Promise(() => {}),
      deleteAiProvider: () => new Promise(() => {})
    }
  }
  if (id.startsWith('ssh-login')) window.fileterm = { ...previewFileterm, ...loginApi(id) }
  if (id.startsWith('version-')) window.fileterm = { ...previewFileterm, ...versionApi(id) }

  if (fileMenuScenes.includes(id) || /^workspace-(find|paste|pane)-/.test(id))
    window.fileterm = { ...previewFileterm, ...workspaceApi, isDesktop: true, platform: 'darwin' }
  if (
    id.startsWith('connection-import') ||
    id.startsWith('connection-svn') ||
    id === 'connection-saved' ||
    id === 'connection-test-error' ||
    id === 'connection-confirmation-timeout'
  ) {
    window.fileterm = { ...previewFileterm, platform: 'darwin' }
  }
  if (editorRegions.scenes.includes(id) || authRegions.scenes.includes(id)) {
    window.fileterm = {
      ...previewFileterm,
      platform: 'darwin',
      isDesktop: true,
      listSerialPorts: async () => {
        if (id === 'auth-serial-scanning') return new Promise(() => {})
        if (id === 'auth-serial-failure') throw new Error('Device busy')
        return ['auth-serial-identified', 'auth-serial-anonymous', 'auth-serial-manual'].includes(id)
          ? authRegions.ports
          : []
      },
      onSerialPortsChanged: () => noop,
      listSshKeys: async () => [],
      onSshKeysChanged: () => noop,
      listSshConfigHosts: async () => editorRegions.aliases
    }
  }
  if (id.startsWith('home-')) {
    window.fileterm = {
      ...previewFileterm,
      ...serverApi,
      platform: 'darwin',
      appVersion: version,
      ...(id.startsWith('home-proxy-')
        ? {
            listProxyProfiles: async () => proxyRegions.proxies,
            assignSshProxy: async () => id === 'home-proxy-saved',
            listTunnelProfiles: async () =>
              id === 'home-proxy-stopping' || id === 'home-proxy-failed'
                ? proxyRegions.tunnels.map((t) =>
                    t.id === 't'
                      ? {
                          ...t,
                          standaloneStatus:
                            id === 'home-proxy-failed'
                              ? { status: 'error', error: '隧道启动失败，请检查监听端口。' }
                              : { status: 'stopping' }
                        }
                      : t
                  )
                : proxyRegions.tunnels,
            setStandaloneTunnelRunning: async () => {
              if (id === 'home-proxy-pending') return new Promise(noop)
              throw new Error('停止隧道失败，请重试。')
            },
            deleteProxyProfile: async () => {
              throw new Error('代理仍有关联连接，请先解绑。')
            },
            onProxiesChanged: () => noop,
            onTunnelsChanged: () => noop,
            getUiStateItem: async () => null
          }
        : {}),
      ...(id.startsWith('home-keys-')
        ? {
            listSshKeys: async () => keyRegions.keys,
            selectSshKeyFile: async () => ({
              sourcePath: '/fixture/id_ed25519',
              fileName: 'id_ed25519',
              existingKey: keyRegions.keys[0]
            }),
            deleteSshKey: async () => {
              throw new Error(t.keyStillReferenced)
            },
            onSshKeysChanged: () => noop,
            getUiStateItem: async (key) =>
              key === 'ssh-key-manager-ui'
                ? JSON.stringify(id === 'home-keys-empty' ? { ...keyRegions.state, assignments: {} } : keyRegions.state)
                : null,
            setUiStateItem: async (key) => {
              if (key === 'ssh-key-manager-ui' && id === 'home-keys-conflict')
                throw new Error('文件夹已变化，请刷新后重试')
            },
            compareAndSetUiStateItem: async (key) => {
              if (key === 'ssh-key-manager-ui' && id === 'home-keys-conflict')
                throw new Error('文件夹已变化，请刷新后重试')
              return true
            }
          }
        : {}),
      readMcpCallLog: async () => ({ items: callEntries, total: callEntries.length, hasMore: false, nextCursor: null }),
      getUpdateStatus: async () => ({ state: 'idle' })
    }
  }
  // Set the platform before resolving fonts, even when reusing the previous scene's document.
  if (id.startsWith('tool-') || id.startsWith('tasks-')) document.documentElement.dataset.runtime = 'tauri'
  else delete document.documentElement.dataset.runtime
  if (id === 'server-topology-proxy-error') {
    window.fileterm = {
      ...window.fileterm,
      listProxyProfiles: async () => {
        throw new Error('Synthetic proxy library failure')
      }
    }
  }
  if (id === 'settings-sync-password') {
    window.fileterm = {
      ...window.fileterm,
      getSecuritySettings: async () => ({ ...(await serverApi.getSecuritySettings()), hasBackupPassword: false })
    }
  }
  if (id.startsWith('settings-security-remove') || id.startsWith('settings-security-reset')) {
    const rejectOrWait = async () => {
      if (id.endsWith('-busy')) return new Promise<never>(() => {})
      throw new Error('SECURITY_CURRENT_LOCK_PASSWORD_INVALID')
    }
    window.fileterm = {
      ...window.fileterm,
      setSecuritySettings: rejectOrWait,
      resetSecurityBackupPassword: rejectOrWait
    }
  }
  if (id === 'serial-quick-loop') window.fileterm = { ...window.fileterm, writeTerminal: () => new Promise(() => {}) }
  if (id.startsWith('bookmarks-remove-')) {
    window.fileterm = {
      ...window.fileterm,
      updatePathBookmark: async () => {
        if (id.endsWith('-busy')) return new Promise<never>(() => {})
        throw new Error('模拟写入失败')
      }
    }
  }
  if (window.fileterm?.platform === 'darwin') document.documentElement.dataset.platform = 'darwin'
  else delete document.documentElement.dataset.platform
  applyThemeVariables(theme, createDefaultThemeConfig(mode === 'light' ? 'light' : 'dark'))
  flushSync(() => reactRoot.render(<React.Fragment key={`${id}-${mode}`}>{renderContent(id, theme)}</React.Fragment>))
}
