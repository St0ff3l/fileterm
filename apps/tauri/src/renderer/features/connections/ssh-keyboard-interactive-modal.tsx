import { Input } from '../../components/common/input/input'
import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { FormDialogBody } from '../../components/common/dialog/form-dialog-body'
import { useEffect, useState } from 'react'
import type { SshKeyboardInteractiveRequest } from '@fileterm/core'
import { CloseButton } from '../common/close-button'
import { StableButtonLabel } from '../common/stable-button-content'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'
import { sshInteractionConnectionLabel } from './ssh-interaction-labels'

export function SshKeyboardInteractiveModal({
  request,
  errorMessage,
  isSubmitting = false,
  onCancel,
  onSubmit
}: {
  request: SshKeyboardInteractiveRequest
  errorMessage?: string | null
  isSubmitting?: boolean
  onCancel(): void
  onSubmit(answers: string[]): void
}) {
  const [answers, setAnswers] = useState<string[]>(() => request.prompts.map(() => ''))
  useEffect(() => setAnswers(request.prompts.map(() => '')), [request])
  const canSubmit =
    answers.length === request.prompts.length &&
    answers.every((answer, index) => request.prompts[index]?.echo || answer.length > 0)
  return (
    <div className="modal-backdrop">
      <div className="modal-card form-dialog ssh-interaction-modal">
        <div className="modal-header">
          <span>{t.sshKeyboardInteractiveTitle}</span>
          <CloseButton disabled={isSubmitting} onClick={onCancel} />
        </div>
        <FormDialogBody>
          <fieldset className="ssh-fieldset">
            <legend>{t.general}</legend>
            {request.name ? <div className="root-access-description">{request.name}</div> : null}
            {request.instructions ? <div className="root-access-description">{request.instructions}</div> : null}
            <div className="root-access-meta">
              <span>{t.sshKeyboardInteractiveConnection}</span>
              <strong>{sshInteractionConnectionLabel(request.authenticationTarget, request.connectionName)}</strong>
            </div>
            <div className="root-access-meta">
              <span>{t.host}</span>
              <strong>{`${request.host}:${request.port}`}</strong>
            </div>
            <div className="root-access-meta">
              <span>{t.sshKeyboardInteractiveRound.replace('{round}', String(request.round))}</span>
            </div>
            {request.prompts.map((prompt, index) => (
              <label className="file-action-field" key={`${index}-${prompt.prompt}`}>
                <span>{prompt.prompt || `Challenge ${index + 1}`}</span>
                <Input
                  sizeVariant="embedded"
                  autoFocus={index === 0}
                  disabled={isSubmitting}
                  type={prompt.echo ? 'text' : 'password'}
                  value={answers[index] ?? ''}
                  onChange={(event) =>
                    setAnswers((current) =>
                      current.map((value, itemIndex) => (itemIndex === index ? event.target.value : value))
                    )
                  }
                  onKeyDown={(event) => {
                    if (event.key === 'Enter' && canSubmit) onSubmit(answers)
                  }}
                />
              </label>
            ))}
            {errorMessage ? (
              <InlineNotice tone="error" className="modal-error">
                {errorMessage}
              </InlineNotice>
            ) : null}
          </fieldset>
        </FormDialogBody>
        <div className="form-actions">
          <Button variant="secondary" disabled={isSubmitting} onClick={onCancel} type="button">
            {t.cancel}
          </Button>
          <Button
            loading={isSubmitting}
            reserveLoadingSpace
            variant="primary"
            disabled={!canSubmit || isSubmitting}
            onClick={() => onSubmit(answers)}
            type="button"
          >
            <StableButtonLabel label={t.sshAuthPromptConfirm} />
          </Button>
        </div>
      </div>
    </div>
  )
}
