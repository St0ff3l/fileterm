import { Input, Textarea } from '../input/input'
import { InlineNotice } from '../inline-notice/inline-notice'
import { useEffect, useId, useState } from 'react'
import { AppIcon } from '../../../features/common/app-icon'
import { CloseButton } from '../../../features/common/close-button'
import { t } from '../../../i18n'
import { Button } from '../button/button'
import { FormDialogBody } from '../dialog/form-dialog-body'
import './sensitive-input-dialog.css'

export function SensitiveInputDialog({
  request,
  submitLabel,
  isSubmitting = false,
  errorMessage,
  onCancel,
  onSubmit
}: {
  request: {
    id: string
    title?: string
    purpose: string
    target: string
    label: string
    details?: { label: string; value: string }[]
    privacyHint?: string
    plainText?: boolean
    multiline?: boolean
  }
  submitLabel?: string
  isSubmitting?: boolean
  errorMessage?: string | null
  onCancel(): void
  onSubmit(value: string): void
}) {
  const titleId = useId()
  const hintId = useId()
  const [value, setValue] = useState('')
  const title = request.title ?? t.sensitiveInputTitle

  useEffect(() => {
    setValue('')
  }, [request.id])

  const inputProps = {
    autoFocus: true,
    autoComplete: 'off',
    spellCheck: false,
    'aria-describedby': hintId,
    value
  }

  return (
    <div className="modal-backdrop">
      <form
        aria-labelledby={titleId}
        aria-modal="true"
        className="modal-card form-dialog sensitive-input-dialog"
        role="dialog"
        onSubmit={(event) => {
          event.preventDefault()
          if (isSubmitting || !value.trim()) return
          setValue('')
          onSubmit(value)
        }}
      >
        <div className="modal-header">
          <h2 id={titleId}>
            <AppIcon name="shield-check" size={16} />
            <span title={title}>{title}</span>
          </h2>
          <CloseButton disabled={isSubmitting} onClick={onCancel} />
        </div>

        <FormDialogBody>
          <fieldset className="ssh-fieldset">
            <legend>{t.general}</legend>
            <p className="file-action-description">{request.purpose}</p>
            {[{ label: t.actionApprovalTarget, value: request.target }, ...(request.details ?? [])].map(
              ({ label, value }) => (
                <div className="root-access-meta" key={label}>
                  <span>{label}</span>
                  <strong>{value}</strong>
                </div>
              )
            )}
          </fieldset>
          <fieldset className="ssh-fieldset" disabled={isSubmitting}>
            <legend>{t.auth}</legend>
            <label className="file-action-field">
              <span>{request.label}</span>
              {request.multiline ? (
                <Textarea {...inputProps} rows={4} onChange={(event) => setValue(event.target.value)} />
              ) : (
                <Input
                  sizeVariant="embedded"
                  {...inputProps}
                  type={request.plainText ? 'text' : 'password'}
                  onChange={(event) => setValue(event.target.value)}
                />
              )}
            </label>
            <p id={hintId} className="file-action-hint">
              {request.privacyHint ?? t.sensitiveInputPrivacy}
            </p>
          </fieldset>
          {errorMessage ? (
            <InlineNotice tone="error" className="modal-error" role="alert">
              {errorMessage}
            </InlineNotice>
          ) : null}
        </FormDialogBody>

        <div className="form-actions">
          <Button disabled={isSubmitting} onClick={onCancel}>
            {t.cancel}
          </Button>
          <Button variant="primary" type="submit" loading={isSubmitting} reserveLoadingSpace disabled={!value.trim()}>
            {submitLabel ?? t.confirm}
          </Button>
        </div>
      </form>
    </div>
  )
}
