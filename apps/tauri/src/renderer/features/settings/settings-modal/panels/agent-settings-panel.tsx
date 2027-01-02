import { Input } from '../../../../components/common/input/input'
import { InlineNotice } from '../../../../components/common/inline-notice/inline-notice'
import { AlignedLabel } from '../../../../components/common/icon-label/icon-label'
import type { Dispatch, SetStateAction } from 'react'
import type {
  ConnectionProfile,
  FileTermDesktopApi,
  McpAgentClientStatus,
  McpAgentPreferences,
  McpAgentSetup
} from '@fileterm/core'
import { SubtabBar } from '../../../../components/common/subtab-bar/subtab-bar'
import { AppIcon } from '../../../common/app-icon'
import { RadioCardGroup } from '../../../common/radio-card-group'
import { SelectionControl } from '../../../common/selection-control'
import { formatMessage, type LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
import { agentProfileTarget, FILETERM_CLI_SKILL_URL } from '../constants'

type McpPolicyOption = {
  value: McpAgentPreferences['operationPolicy']
  label: string
  description: string
}

type McpConnectionScopeOption = {
  value: McpAgentPreferences['connectionScope']
  label: string
  description: string
}

type McpCapabilityRow = {
  label: string
  readOnly: boolean
  basicSafe: boolean
  full: boolean
}

type AgentSettingsPanelContext = {
  t: LocaleMessages
  desktopApi: FileTermDesktopApi | undefined
  mcpAgentPreferences: McpAgentPreferences
  mcpAgentOperation: 'load' | 'save' | null
  mcpExecutionPolicyOptions: McpPolicyOption[]
  mcpConnectionScopeOptions: McpConnectionScopeOption[]
  mcpCapabilityRows: McpCapabilityRow[]
  selectedMcpAgentProfileCount: number
  mcpAgentProfiles: ConnectionProfile[]
  mcpAgentProfileSearch: string
  setMcpAgentProfileSearch: Dispatch<SetStateAction<string>>
  filteredMcpAgentProfiles: ConnectionProfile[]
  saveMcpAgentPreferences(patch: Partial<McpAgentPreferences>): void
  agentSubTab: 'mcp' | 'cli'
  setAgentSubTab: Dispatch<SetStateAction<'mcp' | 'cli'>>
  mcpAgentSetup: McpAgentSetup | null
  copyMcpAgentCommand(command: string, successMessage: string): void
  launchMcpAgentInLocalTerminal(client: McpAgentClientStatus): void
  onLaunchLocalAgent?: (client: McpAgentClientStatus) => void
  mcpAgentMessage: string | null
}

export function AgentSettingsPanel() {
  const {
    t,
    desktopApi,
    mcpAgentPreferences,
    mcpAgentOperation,
    mcpExecutionPolicyOptions,
    mcpConnectionScopeOptions,
    mcpCapabilityRows,
    selectedMcpAgentProfileCount,
    mcpAgentProfiles,
    mcpAgentProfileSearch,
    setMcpAgentProfileSearch,
    filteredMcpAgentProfiles,
    saveMcpAgentPreferences,
    agentSubTab,
    setAgentSubTab,
    mcpAgentSetup,
    copyMcpAgentCommand,
    launchMcpAgentInLocalTerminal,
    onLaunchLocalAgent,
    mcpAgentMessage
  } = useSettingsModalContext<AgentSettingsPanelContext>()
  const mcpLaunchCommand = mcpAgentSetup ? `${mcpAgentSetup.filetermCommand} mcp` : null

  return (
    <div className="settings-panel settings-agent-mcp-panel">
      <section className="settings-section">
        <h3>{t.agentMcpSettings}</h3>
        <p className="settings-tools-hint">{t.agentMcpDescription}</p>

        <div
          aria-busy={mcpAgentOperation !== null}
          className="agent-mcp-policy-stack agent-mcp-shared-policy"
          inert={mcpAgentOperation !== null}
        >
          <section className="agent-mcp-policy-card" aria-labelledby="agent-mcp-execution-policy-title">
            <div className="agent-mcp-policy-heading">
              <div>
                <h4 id="agent-mcp-execution-policy-title">{t.agentMcpExecutionPolicyTitle}</h4>
                <p>{t.agentMcpExecutionPolicyDescription}</p>
              </div>
            </div>
            <RadioCardGroup
              ariaLabel={t.agentMcpExecutionPolicyTitle}
              className="agent-mcp-policy-options"
              disabled={!desktopApi}
              name="agent-mcp-execution-policy"
              options={mcpExecutionPolicyOptions}
              value={mcpAgentPreferences.operationPolicy}
              onChange={(value) => saveMcpAgentPreferences({ operationPolicy: value })}
            />
            <InlineNotice
              as="p"
              tone={mcpAgentPreferences.operationPolicy === 'full-access' ? 'warning' : 'info'}
              className={`agent-mcp-policy-notice ${
                mcpAgentPreferences.operationPolicy === 'full-access' ? 'is-warning' : ''
              }`}
            >
              <AppIcon
                name={mcpAgentPreferences.operationPolicy === 'full-access' ? 'shield' : 'shield-check'}
                size={14}
                strokeWidth={2}
              />
              <span>
                {mcpAgentPreferences.operationPolicy === 'full-access'
                  ? t.agentMcpExecutionFullWarning
                  : t.agentMcpExecutionBoundary}
              </span>
            </InlineNotice>
            <div className="agent-mcp-capability">
              <h5>{t.agentMcpCapabilityTitle}</h5>
              <div aria-label={t.agentMcpCapabilityTitle} className="agent-mcp-capability-table" role="table">
                <div className="agent-mcp-capability-row is-header" role="row">
                  <span role="columnheader">{t.agentMcpCapabilityHeader}</span>
                  <span role="columnheader">{t.agentMcpCapabilityReadOnly}</span>
                  <span role="columnheader">{t.agentMcpCapabilityBasicSafe}</span>
                  <span role="columnheader">{t.agentMcpCapabilityFull}</span>
                </div>
                {mcpCapabilityRows.map((row) => (
                  <div key={row.label} className="agent-mcp-capability-row" role="row">
                    <span role="cell">{row.label}</span>
                    {[row.readOnly, row.basicSafe, row.full].map((allowed, index) => (
                      <span
                        key={`${row.label}-${index}`}
                        aria-label={allowed ? t.agentMcpCapabilityAllowed : t.agentMcpCapabilityDenied}
                        className={`agent-mcp-capability-value ${allowed ? 'is-allowed' : 'is-denied'}`}
                        role="cell"
                      >
                        <AppIcon name={allowed ? 'check' : 'close'} size={13} strokeWidth={2.2} />
                      </span>
                    ))}
                  </div>
                ))}
              </div>
            </div>
          </section>

          <section className="agent-mcp-policy-card" aria-labelledby="agent-mcp-allowed-connections-title">
            <div className="agent-mcp-policy-heading agent-mcp-connections-heading">
              <div>
                <h4 id="agent-mcp-allowed-connections-title">{t.agentMcpAllowedConnectionsTitle}</h4>
                <p>{t.agentMcpAllowedConnectionsDescription}</p>
              </div>
              <span className="agent-mcp-policy-count">
                {mcpAgentPreferences.connectionScope === 'selected-connections'
                  ? formatMessage(t.agentMcpSelectedConnectionCount, {
                      count: selectedMcpAgentProfileCount,
                      total: mcpAgentProfiles.length
                    })
                  : t.agentMcpConnectionModeAllStatus}
              </span>
            </div>
            <RadioCardGroup
              ariaLabel={t.agentMcpAllowedConnectionsTitle}
              className="agent-mcp-policy-options agent-mcp-connection-options"
              disabled={!desktopApi}
              name="agent-mcp-connection-scope"
              options={mcpConnectionScopeOptions}
              value={mcpAgentPreferences.connectionScope}
              onChange={(value) => saveMcpAgentPreferences({ connectionScope: value })}
            />

            {mcpAgentPreferences.connectionScope === 'selected-connections' ? (
              <div className="agent-mcp-selected-connections">
                <div className="agent-mcp-selected-connections-heading">
                  <span>{t.agentMcpSelectedConnections}</span>
                </div>
                <Input
                  sizeVariant="embedded"
                  aria-label={t.agentMcpSelectedConnections}
                  className="agent-mcp-profile-search"
                  disabled={!desktopApi}
                  placeholder={t.agentMcpSelectedConnectionsSearchPlaceholder}
                  type="search"
                  value={mcpAgentProfileSearch}
                  onChange={(event) => setMcpAgentProfileSearch(event.target.value)}
                />
                <div className="agent-mcp-profile-list" role="group">
                  {filteredMcpAgentProfiles.map((profile) => {
                    const selected = mcpAgentPreferences.allowedProfileIds.includes(profile.id)
                    return (
                      <label key={profile.id} className="agent-mcp-profile-option">
                        <SelectionControl
                          checked={selected}
                          disabled={!desktopApi}
                          type="checkbox"
                          onChange={() => {
                            const allowedProfileIds = selected
                              ? mcpAgentPreferences.allowedProfileIds.filter((id) => id !== profile.id)
                              : [...mcpAgentPreferences.allowedProfileIds, profile.id]
                            saveMcpAgentPreferences({ allowedProfileIds })
                          }}
                        />
                        <span className="agent-mcp-profile-copy">
                          <strong>{profile.name || profile.type.toUpperCase()}</strong>
                          <small>
                            {profile.type.toUpperCase()} · {agentProfileTarget(profile)} ·{' '}
                            {profile.hasSavedPassword ? t.agentMcpCredentialSaved : t.agentMcpCredentialPrompt}
                          </small>
                        </span>
                      </label>
                    )
                  })}
                  {!filteredMcpAgentProfiles.length ? (
                    <small className="agent-mcp-profile-empty">{t.agentMcpSelectedConnectionsEmpty}</small>
                  ) : null}
                </div>
                {!selectedMcpAgentProfileCount ? (
                  <small className="agent-mcp-profile-warning">{t.agentMcpSelectedConnectionsNone}</small>
                ) : null}
              </div>
            ) : null}
          </section>
        </div>

        <SubtabBar<'mcp' | 'cli'>
          idPrefix="agent-mcp"
          ariaLabel={t.agentMcpSubTabs}
          value={agentSubTab}
          options={[
            { value: 'mcp', label: t.agentMcpTabMcp },
            { value: 'cli', label: t.agentMcpTabCli }
          ]}
          onChange={setAgentSubTab}
        />

        {agentSubTab === 'mcp' ? (
          <div
            id="agent-mcp-panel-mcp"
            className="agent-mcp-tabpanel"
            role="tabpanel"
            aria-labelledby="agent-mcp-tab-mcp"
          >
            <div className="agent-mcp-runtime-card">
              <span className="agent-mcp-runtime-icon">
                <AppIcon name="terminal-file" size={17} strokeWidth={2} />
              </span>
              <div>
                <strong>{t.agentMcpRuntimeTitle}</strong>
                <p>{t.agentMcpRuntimeDescription}</p>
              </div>
            </div>

            {mcpLaunchCommand ? (
              <article className="agent-mcp-client-card">
                <div className="agent-mcp-client-heading">
                  <div>
                    <strong>{t.agentMcpLaunchCommandTitle}</strong>
                  </div>
                </div>
                <div className="agent-mcp-registration">
                  <code>{mcpLaunchCommand}</code>
                  <button
                    aria-label={t.agentMcpLaunchCommandCopy}
                    className="agent-mcp-copy-button agent-mcp-launch-copy-button"
                    disabled={!desktopApi}
                    title={t.agentMcpLaunchCommandCopy}
                    type="button"
                    onClick={() => copyMcpAgentCommand(mcpLaunchCommand, t.agentMcpLaunchCommandCopied)}
                  >
                    <AppIcon name="copy" size={14} strokeWidth={2} />
                  </button>
                </div>
              </article>
            ) : null}

            <div className="agent-mcp-clients" aria-busy={mcpAgentOperation === 'load'}>
              <h4>{t.agentMcpClients}</h4>
              {mcpAgentSetup?.clients.map((client) => {
                const configFile = {
                  'claude-code': '',
                  'codex-cli': '~/.codex/config.toml',
                  dsh: 'cordis.patch.yml',
                  opencode: 'opencode.json',
                  agy: '~/.gemini/config/mcp_config.json'
                }[client.id]
                const copyLabel = configFile ? t.agentMcpConfigCopy : t.agentMcpRegistration
                return (
                  <article key={client.id} className="agent-mcp-client-card">
                    <div className="agent-mcp-client-heading">
                      <div>
                        <strong>{client.label}</strong>
                        <small>{client.available ? t.agentMcpClientAvailable : t.agentMcpClientUnavailable}</small>
                      </div>
                      <span className={`agent-mcp-client-status ${client.available ? 'is-available' : ''}`}>
                        {client.command}
                      </span>
                    </div>
                    <div className="agent-mcp-registration">
                      <code
                        aria-label={configFile ? t.agentMcpConfigCopy : undefined}
                        className={configFile ? 'agent-mcp-config' : undefined}
                        tabIndex={configFile ? 0 : undefined}
                      >
                        {configFile ? client.setupText.replace(/[ \t]*\r?\n[ \t]*/g, ' ') : client.setupText}
                      </code>
                      <button
                        aria-label={copyLabel}
                        className="copy-icon-button agent-mcp-copy-button"
                        disabled={!desktopApi}
                        title={copyLabel}
                        type="button"
                        onClick={() =>
                          copyMcpAgentCommand(
                            client.setupText,
                            configFile ? t.agentMcpConfigCopied : t.agentMcpCommandCopied
                          )
                        }
                      >
                        <AppIcon name="copy" size={14} strokeWidth={2} />
                      </button>
                    </div>
                    <div className="agent-mcp-client-actions">
                      <small className="agent-mcp-registration-hint">
                        {configFile
                          ? t.agentMcpConfigDescription.replace('{file}', configFile)
                          : t.agentMcpRegistrationDescription}
                      </small>
                      <button
                        className="ai-settings-secondary-button agent-mcp-launch-button"
                        disabled={!client.available || !onLaunchLocalAgent}
                        title={client.available ? t.agentMcpLaunchDescription : t.agentMcpClientUnavailable}
                        type="button"
                        onClick={() => launchMcpAgentInLocalTerminal(client)}
                      >
                        <AppIcon name="terminal-file" size={14} strokeWidth={2} />
                        <AlignedLabel alignTo="button">{t.agentMcpLaunch}</AlignedLabel>
                      </button>
                    </div>
                  </article>
                )
              })}
            </div>

            <div className="agent-mcp-keep-open">
              <AppIcon name="server" size={15} />
              <div>
                <strong>{t.agentMcpKeepOpenTitle}</strong>
                <p>{t.agentMcpKeepOpenDescription}</p>
              </div>
            </div>
            {mcpAgentMessage ? <p className="agent-mcp-operation-message">{mcpAgentMessage}</p> : null}
          </div>
        ) : (
          <div
            id="agent-mcp-panel-cli"
            className="agent-mcp-tabpanel"
            role="tabpanel"
            aria-labelledby="agent-mcp-tab-cli"
          >
            {mcpAgentSetup ? (
              <div className="agent-mcp-direct-cli-card">
                <div>
                  <strong>{t.agentMcpDirectCliTitle}</strong>
                  <p>{t.agentMcpDirectCliDescription}</p>
                </div>
                <div className="agent-mcp-direct-cli-commands">
                  <div className="agent-mcp-direct-cli-command agent-mcp-doc-reference">
                    <small>{t.agentMcpCliSkillPath}</small>
                    <div className="agent-mcp-registration">
                      <code>{FILETERM_CLI_SKILL_URL}</code>
                      <button
                        aria-label={t.agentMcpCliSkillCopy}
                        className="copy-icon-button agent-mcp-copy-button"
                        disabled={!desktopApi}
                        title={t.agentMcpCliSkillCopy}
                        type="button"
                        onClick={() => copyMcpAgentCommand(FILETERM_CLI_SKILL_URL, t.agentMcpCliSkillCopied)}
                      >
                        <AppIcon name="copy" size={14} strokeWidth={2} />
                      </button>
                    </div>
                  </div>
                  <div className="agent-mcp-direct-cli-command agent-mcp-persistent-agent-command">
                    <small>{t.agentMcpPersistentAgentPath}</small>
                    <div className="agent-mcp-registration">
                      <code>{mcpAgentSetup.filetermCommand} cli --jsonl</code>
                      <button
                        aria-label={t.agentMcpPersistentAgentCopy}
                        className="copy-icon-button agent-mcp-copy-button"
                        disabled={!desktopApi}
                        title={t.agentMcpPersistentAgentCopy}
                        type="button"
                        onClick={() =>
                          copyMcpAgentCommand(
                            `${mcpAgentSetup.filetermCommand} cli --jsonl`,
                            t.agentMcpPersistentAgentCopied
                          )
                        }
                      >
                        <AppIcon name="copy" size={14} strokeWidth={2} />
                      </button>
                    </div>
                  </div>
                  <div className="agent-mcp-direct-cli-command">
                    <small>{t.agentMcpDirectCliPath}</small>
                    <div className="agent-mcp-registration">
                      <code>{mcpAgentSetup.filetermCommand} cli --help</code>
                      <button
                        aria-label={t.agentMcpDirectCliCopy}
                        className="copy-icon-button agent-mcp-copy-button"
                        disabled={!desktopApi}
                        title={t.agentMcpDirectCliCopy}
                        type="button"
                        onClick={() =>
                          copyMcpAgentCommand(`${mcpAgentSetup.filetermCommand} cli --help`, t.agentMcpDirectCliCopied)
                        }
                      >
                        <AppIcon name="copy" size={14} strokeWidth={2} />
                      </button>
                    </div>
                  </div>
                </div>
                <div className="agent-mcp-keep-open">
                  <AppIcon name="server" size={15} />
                  <div>
                    <strong>{t.agentMcpProcessModelTitle}</strong>
                    <p>{t.agentMcpProcessModelDescription}</p>
                  </div>
                </div>
              </div>
            ) : null}
            {mcpAgentMessage ? <p className="agent-mcp-operation-message">{mcpAgentMessage}</p> : null}
          </div>
        )}
      </section>
    </div>
  )
}
