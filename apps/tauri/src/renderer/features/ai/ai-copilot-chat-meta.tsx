import { Input } from '../../components/common/input/input'
import { Button } from '../../components/common/button/button'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import type { AiConversation } from '@fileterm/core'
import { t } from '../../i18n'

export function AiCopilotChatMeta({
  commandActionMessage,
  conversation,
  conversationTitleDraft,
  deleteCurrentConversation,
  isDeleteConfirmationOpen,
  isRenamingConversation,
  isStreaming,
  onOpenConversationList,
  saveConversationTitle,
  setConversationTitleDraft,
  setIsDeleteConfirmationOpen,
  setIsRenamingConversation
}: {
  commandActionMessage: string | null
  conversation: AiConversation | null
  conversationTitleDraft: string
  deleteCurrentConversation(): Promise<void>
  isDeleteConfirmationOpen: boolean
  isRenamingConversation: boolean
  isStreaming: boolean
  onOpenConversationList(): void
  saveConversationTitle(): Promise<void>
  setConversationTitleDraft(value: string): void
  setIsDeleteConfirmationOpen(value: boolean): void
  setIsRenamingConversation(value: boolean): void
}) {
  return (
    <div className="ai-copilot-chat-meta">
      <div className="ai-copilot-conversation-page-header">
        <div className="ai-copilot-conversation-page-heading">
          <button
            aria-label={t.aiCopilotConversationBack}
            className="ai-copilot-conversation-back"
            disabled={isStreaming}
            title={t.aiCopilotConversationBack}
            type="button"
            onClick={onOpenConversationList}
          >
            <MaterialIcon name="arrow_back" aria-hidden="true" className="material-symbols-outlined" />
          </button>
          <div className="ai-copilot-conversation-page-title">
            <span>{t.aiCopilotConversationLabel}</span>
            <strong title={conversation?.title ?? t.aiCopilotNewChat}>
              {conversation?.title ?? t.aiCopilotNewChat}
            </strong>
          </div>
        </div>
        <section className="ai-copilot-conversation-actions" aria-label={t.aiCopilotConversationControls}>
          {conversation ? (
            isRenamingConversation ? (
              <form
                onSubmit={(event) => {
                  event.preventDefault()
                  void saveConversationTitle()
                }}
              >
                <Input
                  sizeVariant="embedded"
                  aria-label={t.aiCopilotConversationTitle}
                  autoFocus
                  disabled={isStreaming}
                  maxLength={120}
                  value={conversationTitleDraft}
                  onChange={(event) => setConversationTitleDraft(event.target.value)}
                />
                <Button
                  size="compact"
                  variant="ghost"
                  icon={<MaterialIcon name="check" aria-hidden="true" className="material-symbols-outlined" />}
                  disabled={isStreaming || !conversationTitleDraft.trim()}
                  title={t.save}
                  type="submit"
                >
                  {t.save}
                </Button>
                <Button
                  size="compact"
                  variant="ghost"
                  disabled={isStreaming}
                  icon={<MaterialIcon name="close" aria-hidden="true" className="material-symbols-outlined" />}
                  title={t.cancel}
                  type="button"
                  onClick={() => {
                    setIsRenamingConversation(false)
                    setConversationTitleDraft(conversation.title)
                  }}
                >
                  {t.cancel}
                </Button>
              </form>
            ) : isDeleteConfirmationOpen ? (
              <div className="ai-copilot-conversation-delete-confirm">
                <span>{t.aiCopilotDeleteConversationConfirm}</span>
                <Button
                  size="compact"
                  variant="ghost"
                  className="is-danger"
                  disabled={isStreaming}
                  type="button"
                  onClick={() => void deleteCurrentConversation()}
                >
                  {t.delete}
                </Button>
                <Button
                  size="compact"
                  variant="ghost"
                  disabled={isStreaming}
                  type="button"
                  onClick={() => setIsDeleteConfirmationOpen(false)}
                >
                  {t.cancel}
                </Button>
              </div>
            ) : (
              <div>
                <button
                  aria-label={t.rename}
                  disabled={isStreaming}
                  title={t.rename}
                  type="button"
                  onClick={() => {
                    setConversationTitleDraft(conversation.title)
                    setIsRenamingConversation(true)
                  }}
                >
                  <MaterialIcon name="edit" aria-hidden="true" className="material-symbols-outlined" />
                </button>
                <button
                  aria-label={t.aiCopilotDeleteConversation}
                  className="is-danger"
                  disabled={isStreaming}
                  title={t.aiCopilotDeleteConversation}
                  type="button"
                  onClick={() => setIsDeleteConfirmationOpen(true)}
                >
                  <MaterialIcon name="delete" aria-hidden="true" className="material-symbols-outlined" />
                </button>
              </div>
            )
          ) : null}
        </section>
      </div>
      {commandActionMessage ? (
        <div className="ai-copilot-command-feedback" role="status" aria-live="polite">
          {commandActionMessage}
        </div>
      ) : null}
    </div>
  )
}
