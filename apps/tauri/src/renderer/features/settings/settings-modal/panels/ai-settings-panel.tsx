import { Input } from '../../../../components/common/input/input'
import { InlineNotice } from '../../../../components/common/inline-notice/inline-notice'
import { AlignedLabel } from '../../../../components/common/icon-label/icon-label'
import { FeedbackBubble } from '../../../../components/common/feedback-bubble/feedback-bubble'
import { MaterialIcon } from '../../../../components/common/material-icon/material-icon'
import { useRef, useState, type Dispatch, type KeyboardEvent, type SetStateAction } from 'react'
import type { AiProviderDraft, AiProviderKind, AiProviderSummary, FileTermDesktopApi } from '@fileterm/core'
import { AppIcon } from '../../../common/app-icon'
import { ConfirmActionDialog } from '../../../common/confirm-action-dialog'
import { DropdownSelect } from '../../../common/dropdown-select'
import { SelectionControl } from '../../../common/selection-control'
import { usePointerSortFallback, type PointerSortTarget } from '../../../../hooks/use-pointer-sort-fallback'
import { type LocaleMessages } from '../../../../i18n'
import { useSettingsModalContext } from '../context'
import { AI_PROVIDER_PRESETS, isAiManualCapabilityProvider, type AiFeedback, type AiProviderPreset } from '../constants'
import type { AiModelDropPosition } from '../controller/model-order'
import { AiModelCapabilityEditor } from './ai-model-capability-editor'

type AiSettingsPanelContext = {
  t: LocaleMessages
  desktopApi: FileTermDesktopApi | undefined
  selectedAiProvider: AiProviderSummary | undefined
  aiProviders: AiProviderSummary[]
  aiDraft: AiProviderDraft
  candidateModelOptions: string[]
  configuredModels: string[]
  selectedCandidateModel: string
  setSelectedCandidateModel: Dispatch<SetStateAction<string>>
  isCustomInput: boolean
  setIsCustomInput: Dispatch<SetStateAction<boolean>>
  customModelText: string
  setCustomModelText: Dispatch<SetStateAction<string>>
  aiApiKey: string
  setAiApiKey: Dispatch<SetStateAction<string>>
  clearAiApiKey: boolean
  setClearAiApiKey: Dispatch<SetStateAction<boolean>>
  aiMessage: AiFeedback | null
  aiOperation: 'load' | 'models' | 'save' | 'test' | 'delete' | null
  aiRequestUrlPreview: string | null
  applyAiPreset(preset: AiProviderPreset): void
  selectAiProvider(provider: AiProviderSummary | undefined): void
  patchAiDraft(patch: Partial<AiProviderDraft>): void
  patchAiModelCapabilities(
    modelName: string,
    capabilities: NonNullable<AiProviderDraft['modelCapabilities']>[string]
  ): void
  refreshAiModelChoices(): Promise<void>
  addSelectedModelToProvider(): void
  removeConfiguredModel(modelName: string): void
  reorderConfiguredModels(source: string, target: string, position: AiModelDropPosition): void
  saveAiProvider(): Promise<void>
  testAiProvider(): Promise<void>
  showDeleteAiProviderConfirm: boolean
  setShowDeleteAiProviderConfirm: Dispatch<SetStateAction<boolean>>
  deleteAiProvider(): Promise<void>
}

export function AiSettingsPanel() {
  const {
    t,
    desktopApi,
    selectedAiProvider,
    aiProviders,
    aiDraft,
    candidateModelOptions,
    configuredModels,
    selectedCandidateModel,
    setSelectedCandidateModel,
    isCustomInput,
    setIsCustomInput,
    customModelText,
    setCustomModelText,
    aiApiKey,
    setAiApiKey,
    clearAiApiKey,
    setClearAiApiKey,
    aiMessage,
    aiOperation,
    aiRequestUrlPreview,
    applyAiPreset,
    selectAiProvider,
    patchAiDraft,
    patchAiModelCapabilities,
    refreshAiModelChoices,
    addSelectedModelToProvider,
    removeConfiguredModel,
    reorderConfiguredModels,
    saveAiProvider,
    testAiProvider,
    showDeleteAiProviderConfirm,
    setShowDeleteAiProviderConfirm,
    deleteAiProvider
  } = useSettingsModalContext<AiSettingsPanelContext>()

  const [draggingModel, setDraggingModel] = useState<string | null>(null)
  const [dragOverModel, setDragOverModel] = useState<string | null>(null)
  const [modelDropPosition, setModelDropPosition] = useState<AiModelDropPosition | null>(null)
  const suppressModelClickRef = useRef(false)

  const clearModelDragState = () => {
    setDraggingModel(null)
    setDragOverModel(null)
    setModelDropPosition(null)
    window.setTimeout(() => {
      suppressModelClickRef.current = false
    }, 0)
  }

  const positionForModelTarget = (target: PointerSortTarget, clientX: number): AiModelDropPosition => {
    const { left, width } = target.element.getBoundingClientRect()
    return clientX < left + width / 2 ? 'before' : 'after'
  }

  const handleModelPointerDown = usePointerSortFallback<string>({
    onStart: (modelName) => {
      suppressModelClickRef.current = true
      setDraggingModel(modelName)
    },
    onTarget: (source, target, _clientY, clientX) => {
      if (target.kind !== 'ai-provider-model') return
      if (source === target.id) {
        setDragOverModel(null)
        setModelDropPosition(null)
        return
      }
      setDragOverModel(target.id)
      setModelDropPosition(positionForModelTarget(target, clientX))
    },
    onDrop: (source, target, _clientY, clientX) => {
      if (target && target.kind === 'ai-provider-model' && source !== target.id) {
        reorderConfiguredModels(source, target.id, positionForModelTarget(target, clientX))
      }
      clearModelDragState()
    },
    onCancel: clearModelDragState
  })

  const handleModelReorderKeyDown = (event: KeyboardEvent<HTMLButtonElement>, modelName: string) => {
    const index = configuredModels.indexOf(modelName)
    if (event.key === 'ArrowLeft' && index > 0) {
      event.preventDefault()
      reorderConfiguredModels(modelName, configuredModels[index - 1], 'before')
    } else if (event.key === 'ArrowRight' && index < configuredModels.length - 1) {
      event.preventDefault()
      reorderConfiguredModels(modelName, configuredModels[index + 1], 'after')
    }
  }

  const showManualCapabilities = isAiManualCapabilityProvider(aiDraft)
  const activeModel = aiDraft.model || configuredModels[0] || ''

  return (
    <div className="settings-panel settings-ai-panel">
      <section aria-busy={aiOperation !== null} className="settings-section">
        <h3>{t.aiSettingsProvider}</h3>
        <p className="settings-tools-hint">{t.aiSettingsProviderDescription}</p>

        <div className="ai-settings-provider-card">
          <MaterialIcon name="auto_awesome" aria-hidden="true" className="material-symbols-outlined" />
          <div>
            <strong>
              {selectedAiProvider?.usable
                ? t.aiSettingsProviderReady
                : selectedAiProvider
                  ? t.aiSettingsProviderNeedsAttention
                  : t.aiSettingsNotConfigured}
            </strong>
            <p>
              {aiRequestUrlPreview
                ? `${t.aiSettingsRequestUrlPreview} · ${aiRequestUrlPreview}`
                : selectedAiProvider
                  ? selectedAiProvider.baseUrl
                  : t.aiSettingsPreviewHint}
            </p>
          </div>
          <span className={`ai-settings-preview-tag ${selectedAiProvider?.hasApiKey ? 'is-key-saved' : ''}`}>
            {selectedAiProvider?.hasApiKey ? t.aiSettingsApiKeySaved : t.aiCopilotPreview}
          </span>
        </div>

        <div aria-busy={aiOperation !== null} className="ai-settings-provider-picker" inert={aiOperation !== null}>
          <label>
            <span>{t.aiSettingsConfiguredProviders}</span>
            <DropdownSelect
              disabled={!desktopApi}
              value={aiDraft.id ?? '__new__'}
              options={[
                ...aiProviders.map((provider) => ({ value: provider.id, label: provider.name })),
                { value: '__new__', label: t.aiSettingsAddProvider }
              ]}
              onChange={(providerId) => {
                selectAiProvider(
                  providerId === '__new__' ? undefined : aiProviders.find((provider) => provider.id === providerId)
                )
              }}
            />
          </label>
          <button
            className="ai-settings-secondary-button"
            disabled={!desktopApi}
            type="button"
            onClick={() => selectAiProvider(undefined)}
          >
            <AppIcon name="plus" size={14} />
            <AlignedLabel alignTo="button">{t.aiSettingsAddProvider}</AlignedLabel>
          </button>
        </div>

        {!aiDraft.id && (
          <div aria-busy={aiOperation !== null} className="ai-settings-preset-picker" inert={aiOperation !== null}>
            <span className="ai-settings-preset-label">{t.aiSettingsPresetLabel}</span>
            <DropdownSelect
              className="ai-settings-preset-select"
              disabled={!desktopApi}
              value="__none__"
              placeholder={t.aiSettingsPresetPlaceholder}
              options={[
                { value: '__none__', label: t.aiSettingsCustomProvider },
                ...AI_PROVIDER_PRESETS.map((preset) => ({
                  value: preset.id,
                  label: String(t[preset.labelKey])
                }))
              ]}
              onChange={(value) => {
                const preset = AI_PROVIDER_PRESETS.find((item) => item.id === value)
                if (preset) {
                  applyAiPreset(preset)
                }
              }}
            />
            <p className="ai-settings-preset-hint">{t.aiSettingsPresetHint}</p>
          </div>
        )}

        <fieldset
          aria-busy={aiOperation !== null}
          className="ai-settings-provider-fields"
          disabled={!desktopApi}
          inert={aiOperation !== null}
        >
          <div className="ai-settings-form">
            <label>
              <span>{t.aiSettingsProviderName}</span>
              <Input
                sizeVariant="embedded"
                placeholder={t.aiSettingsProviderNamePlaceholder}
                value={aiDraft.name}
                onChange={(event) => patchAiDraft({ name: event.target.value })}
              />
            </label>
            <label>
              <span>{t.aiSettingsProviderType}</span>
              <DropdownSelect
                disabled={!desktopApi}
                value={aiDraft.kind}
                options={[
                  { value: 'openai-compatible-chat', label: 'OpenAI-compatible Chat (OpenAI 兼容对话协议)' },
                  { value: 'openai-responses', label: 'OpenAI Responses (OpenAI 官方结构化响应协议)' },
                  { value: 'anthropic-messages', label: 'Anthropic Messages (Claude 官方消息协议)' }
                ]}
                onChange={(value) => patchAiDraft({ kind: value as AiProviderKind })}
              />
            </label>
            <div className="ai-settings-model-field">
              <div className="ai-settings-model-header">
                <span>{t.aiSettingsModel}</span>
                <small className="ai-settings-model-picker-hint">{t.aiSettingsModelAddHint}</small>
              </div>
              <div className="ai-settings-model-container">
                <div className="ai-settings-model-left">
                  {isCustomInput ? (
                    <div className="ai-settings-model-add-row">
                      <Input
                        sizeVariant="embedded"
                        aria-label={t.aiSettingsModel}
                        autoFocus
                        className="ai-settings-model-add-input"
                        placeholder={t.aiSettingsModelManualPlaceholder}
                        value={customModelText}
                        onChange={(event) => setCustomModelText(event.target.value)}
                        onKeyDown={(event) => {
                          if (event.key === 'Enter') {
                            event.preventDefault()
                            addSelectedModelToProvider()
                          } else if (event.key === 'Escape') {
                            setIsCustomInput(false)
                            setCustomModelText('')
                          }
                        }}
                      />
                      <button
                        className="ai-settings-secondary-button ai-settings-add-model-btn"
                        disabled={!desktopApi || !customModelText.trim()}
                        type="button"
                        onClick={addSelectedModelToProvider}
                        title={t.aiSettingsModelManualInput}
                      >
                        <AppIcon name="plus" size={14} />
                      </button>
                      <button
                        className="ai-settings-secondary-button ai-settings-model-cancel-btn"
                        type="button"
                        onClick={() => {
                          setIsCustomInput(false)
                          setCustomModelText('')
                        }}
                        title={t.cancel}
                      >
                        <AlignedLabel alignTo="button">{t.cancel}</AlignedLabel>
                      </button>
                    </div>
                  ) : (
                    <div className="ai-settings-model-picker-row">
                      <DropdownSelect
                        ariaLabel={t.aiSettingsModelSuggestionsPlaceholder}
                        className="ai-settings-model-select"
                        disabled={!desktopApi}
                        value={selectedCandidateModel || '__none__'}
                        options={[
                          { value: '__none__', label: t.aiSettingsModelSuggestionsPlaceholder },
                          ...candidateModelOptions.map((model: string) => ({
                            value: model,
                            label: model
                          })),
                          { value: '__manual__', label: t.aiSettingsModelManualInput }
                        ]}
                        onChange={(value) => {
                          if (value === '__manual__') {
                            setIsCustomInput(true)
                            setSelectedCandidateModel('')
                            setCustomModelText('')
                          } else if (value === '__none__') {
                            setSelectedCandidateModel('')
                          } else {
                            setSelectedCandidateModel(value)
                            setCustomModelText('')
                          }
                        }}
                      />
                      <button
                        className="ai-settings-secondary-button ai-settings-add-model-btn"
                        disabled={!desktopApi || !selectedCandidateModel}
                        type="button"
                        onClick={addSelectedModelToProvider}
                        title={t.aiSettingsModelAddHint}
                      >
                        <AppIcon name="plus" size={14} />
                      </button>
                      <button
                        aria-busy={aiOperation === 'models'}
                        className="ai-settings-secondary-button ai-settings-refresh-models-btn"
                        disabled={!desktopApi}
                        type="button"
                        onClick={() => void refreshAiModelChoices()}
                        title={t.aiSettingsRefreshModelsHint}
                      >
                        <AppIcon name="refresh" size={14} />
                        <AlignedLabel alignTo="button">
                          {aiOperation === 'models' ? t.aiSettingsRefreshingModels : t.aiSettingsRefreshModels}
                        </AlignedLabel>
                      </button>
                    </div>
                  )}
                </div>
                <div className="ai-settings-model-right">
                  <span className="ai-settings-model-right-title">{t.aiSettingsConfiguredModelsTitle}</span>
                  {configuredModels.length > 0 ? (
                    <>
                      <div className="ai-settings-model-tags">
                        {configuredModels.map((modelName) => {
                          const isActive = aiDraft.model === modelName
                          const isDragging = draggingModel === modelName
                          const isDragOver = dragOverModel === modelName
                          return (
                            <div
                              key={modelName}
                              className={`ai-settings-model-tag ${isActive ? 'is-active' : ''} ${isDragging ? 'is-dragging' : ''} ${isDragOver && modelDropPosition ? `drop-${modelDropPosition}` : ''}`}
                              data-fileterm-sort-id={modelName}
                              data-fileterm-sort-kind="ai-provider-model"
                              draggable={false}
                              onClickCapture={(event) => {
                                if (suppressModelClickRef.current) {
                                  event.preventDefault()
                                  event.stopPropagation()
                                }
                              }}
                              onPointerDown={(event) => handleModelPointerDown(event, modelName)}
                            >
                              <button
                                aria-pressed={isActive}
                                className="ai-settings-model-tag-select"
                                data-fileterm-sort-handle
                                onKeyDown={(event) => handleModelReorderKeyDown(event, modelName)}
                                onClick={() => patchAiDraft({ model: modelName })}
                                title={isActive ? '当前生效模型' : `点击作为当前生效模型 (${modelName})`}
                                type="button"
                              >
                                <AlignedLabel alignTo="button" className="ai-settings-model-tag-text">
                                  {modelName}
                                </AlignedLabel>
                              </button>
                              <button
                                type="button"
                                className="ai-settings-model-tag-remove"
                                onClick={(e) => {
                                  e.stopPropagation()
                                  removeConfiguredModel(modelName)
                                }}
                                title="从此 Provider 移除该模型"
                              >
                                <AppIcon name="close" size={10} />
                              </button>
                            </div>
                          )
                        })}
                      </div>
                      <small className="ai-settings-model-default-hint">{t.aiSettingsModelDefaultHint}</small>
                    </>
                  ) : (
                    <div className="ai-settings-model-empty-hint">{t.aiSettingsModelEmptyHint}</div>
                  )}
                </div>
              </div>
            </div>
            {showManualCapabilities && activeModel ? (
              <AiModelCapabilityEditor
                capabilities={aiDraft.modelCapabilities?.[activeModel]}
                modelName={activeModel}
                onChange={(capabilities) => patchAiModelCapabilities(activeModel, capabilities)}
                provider={aiDraft}
                t={t}
              />
            ) : !showManualCapabilities ? (
              <small className="ai-settings-model-capability-auto-hint">{t.aiSettingsModelCapabilitiesAutoHint}</small>
            ) : null}
            <label className="ai-settings-form-span-two">
              <span>{t.aiSettingsEndpoint}</span>
              <Input
                sizeVariant="embedded"
                placeholder={t.aiSettingsEndpointPlaceholder}
                value={aiDraft.baseUrl}
                onChange={(event) => patchAiDraft({ baseUrl: event.target.value })}
              />
            </label>
            <div className="ai-settings-form-span-two ai-settings-form-field">
              <div className="ai-settings-api-key-header">
                <span>{t.aiSettingsApiKey}</span>
                {selectedAiProvider?.hasApiKey && !clearAiApiKey ? (
                  <button
                    type="button"
                    className="ai-settings-clear-key-btn"
                    onClick={(event) => {
                      event.preventDefault()
                      event.stopPropagation()
                      setClearAiApiKey(true)
                      setAiApiKey('')
                    }}
                    title={t.aiSettingsClearApiKeyHint}
                  >
                    <AppIcon name="trash" size={13} />
                    <AlignedLabel alignTo="button">{t.aiSettingsClearApiKey}</AlignedLabel>
                  </button>
                ) : clearAiApiKey ? (
                  <span className="ai-settings-key-cleared-tag">
                    保存时将清除 Key
                    <button
                      type="button"
                      className="ai-settings-undo-clear-btn"
                      onClick={(event) => {
                        event.preventDefault()
                        event.stopPropagation()
                        setClearAiApiKey(false)
                      }}
                    >
                      <AlignedLabel alignTo="button">撤销</AlignedLabel>
                    </button>
                  </span>
                ) : null}
              </div>
              <Input
                sizeVariant="embedded"
                autoComplete="off"
                disabled={clearAiApiKey}
                placeholder={
                  clearAiApiKey
                    ? '已标记保存时清除已保存的 API Key'
                    : selectedAiProvider?.hasApiKey
                      ? t.aiSettingsApiKeyReplacePlaceholder
                      : t.aiSettingsApiKeyPlaceholder
                }
                type="password"
                value={aiApiKey}
                onChange={(event) => {
                  setAiApiKey(event.target.value)
                  setClearAiApiKey(false)
                }}
              />
            </div>
          </div>

          <div className="ai-settings-toggle-list">
            <label className="ai-settings-toggle-row ssh-checkbox">
              <SelectionControl
                checked={aiDraft.enabled}
                type="checkbox"
                onChange={(event) => patchAiDraft({ enabled: event.target.checked })}
              />
              <span>
                <strong>{t.aiSettingsEnabled}</strong>
                <small>{t.aiSettingsEnabledHint}</small>
              </span>
            </label>
            <label className="ai-settings-toggle-row ssh-checkbox">
              <SelectionControl
                checked={aiDraft.isDefault}
                type="checkbox"
                onChange={(event) => patchAiDraft({ isDefault: event.target.checked })}
              />
              <span>
                <strong>{t.aiSettingsDefaultProvider}</strong>
                <small>{t.aiSettingsDefaultProviderHint}</small>
              </span>
            </label>
            <label className="ai-settings-toggle-row ssh-checkbox">
              <SelectionControl
                checked={aiDraft.allowNoAuth}
                type="checkbox"
                onChange={(event) => patchAiDraft({ allowNoAuth: event.target.checked })}
              />
              <span>
                <strong>{t.aiSettingsAllowNoAuth}</strong>
                <small>{t.aiSettingsAllowNoAuthHint}</small>
              </span>
            </label>
            <label className="ai-settings-toggle-row ssh-checkbox">
              <SelectionControl
                checked={aiDraft.allowInsecureHttp}
                type="checkbox"
                onChange={(event) => patchAiDraft({ allowInsecureHttp: event.target.checked })}
              />
              <span>
                <strong>{t.aiSettingsAllowInsecureHttp}</strong>
                <small>{t.aiSettingsAllowInsecureHttpHint}</small>
              </span>
            </label>
          </div>
        </fieldset>

        {aiDraft.allowInsecureHttp ? (
          <InlineNotice as="p" tone="warning" className="ai-settings-warning" role="alert">
            {t.aiSettingsInsecureHttpWarning}
          </InlineNotice>
        ) : null}

        <div className="ai-settings-privacy-card">
          <AppIcon name="key" size={16} />
          <div>
            <strong>{t.aiSettingsPrivacyTitle}</strong>
            <p>{t.aiSettingsPrivacyDescription}</p>
          </div>
        </div>

        <div className="ai-settings-footer">
          <small>{t.aiSettingsConnectionTestHint}</small>
          <FeedbackBubble message={aiMessage?.message} sourceKey="settings.ai" tone={aiMessage?.kind} />
          <div className="ai-settings-footer-actions">
            {aiDraft.id ? (
              <button
                aria-busy={aiOperation === 'delete'}
                className="ai-settings-danger-button"
                disabled={!desktopApi}
                type="button"
                onClick={() => setShowDeleteAiProviderConfirm(true)}
              >
                <AppIcon name="trash" size={14} />
                <AlignedLabel alignTo="button">
                  {aiOperation === 'delete' ? t.aiSettingsDeleting : t.aiSettingsDelete}
                </AlignedLabel>
              </button>
            ) : null}
            <button
              aria-busy={aiOperation === 'test'}
              className="ai-settings-secondary-button"
              disabled={!desktopApi}
              type="button"
              onClick={() => void testAiProvider()}
            >
              <AppIcon name="flash" size={14} />
              <span className="ai-settings-action-label">
                <AlignedLabel alignTo="button">
                  {aiOperation === 'test' ? t.aiSettingsTesting : t.aiSettingsTestConnection}
                </AlignedLabel>
                <span aria-hidden="true" className="ai-settings-action-label-reserve">
                  {t.aiSettingsTestConnection}
                </span>
                <span aria-hidden="true" className="ai-settings-action-label-reserve">
                  {t.aiSettingsTesting}
                </span>
              </span>
            </button>
            <button
              aria-busy={aiOperation === 'save'}
              className="primary-button compact"
              disabled={!desktopApi}
              type="button"
              onClick={() => void saveAiProvider()}
            >
              <AppIcon name="save" size={14} />
              <span className="ai-settings-action-label">
                <AlignedLabel alignTo="button">
                  {aiOperation === 'save' ? t.aiSettingsSaving : t.aiSettingsSave}
                </AlignedLabel>
                <span aria-hidden="true" className="ai-settings-action-label-reserve">
                  {t.aiSettingsSave}
                </span>
                <span aria-hidden="true" className="ai-settings-action-label-reserve">
                  {t.aiSettingsSaving}
                </span>
              </span>
            </button>
          </div>
        </div>
        {showDeleteAiProviderConfirm ? (
          <ConfirmActionDialog
            confirmLabel={t.delete}
            confirmVariant="danger"
            description={`确定要删除 Provider "${aiDraft.name || aiDraft.id}" 吗？删除后不可恢复。`}
            isSubmitting={aiOperation === 'delete'}
            onClose={() => {
              if (aiOperation !== 'delete') {
                setShowDeleteAiProviderConfirm(false)
              }
            }}
            onConfirm={() => void deleteAiProvider()}
            title="删除 Provider 确认"
          />
        ) : null}
      </section>
    </div>
  )
}
