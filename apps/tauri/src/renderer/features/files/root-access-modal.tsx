import { Input } from '../../components/common/input/input'
import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { MaterialIcon } from '../../components/common/material-icon/material-icon'
import { useEffect, useState } from 'react'
import { CloseButton } from '../common/close-button'
import { DropdownSelect } from '../common/dropdown-select'
import { StableButtonLabel } from '../common/stable-button-content'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'
import './root-access-modal.css'

const SAVED_PASSWORD_MASK = '••••••••••••'

export function RootAccessModal({
  containerSudo = false,
  defaultSshUser,
  defaultRootAccessMethod,
  defaultSudoUser,
  errorMessage,
  hasSavedSudoPassword = false,
  hasSavedSuPassword = false,
  isSubmitting = false,
  onClose,
  onSubmit
}: {
  containerSudo?: boolean
  defaultSshUser?: string
  defaultRootAccessMethod?: 'sudo' | 'su'
  defaultSudoUser?: string
  errorMessage?: string | null
  hasSavedSudoPassword?: boolean
  hasSavedSuPassword?: boolean
  isSubmitting?: boolean
  onClose(): void
  onSubmit(
    input: { rootAccessMethod: 'sudo' | 'su'; sudoUser: string; sudoPassword: string },
    useSavedPassword: boolean
  ): void
}) {
  const [rootAccessMethod, setRootAccessMethod] = useState<'sudo' | 'su'>(defaultRootAccessMethod || 'sudo')
  const [sudoUser, setSudoUser] = useState(defaultSudoUser || 'root')
  const [sudoPassword, setSudoPassword] = useState('')
  const [usesSavedPassword, setUsesSavedPassword] = useState(false)

  const hasSavedPassword = rootAccessMethod === 'sudo' ? hasSavedSudoPassword : hasSavedSuPassword

  useEffect(() => {
    setRootAccessMethod(defaultRootAccessMethod || 'sudo')
    setSudoUser(defaultSudoUser || 'root')
    setSudoPassword('')
  }, [defaultRootAccessMethod, defaultSudoUser])

  useEffect(() => {
    setUsesSavedPassword(hasSavedPassword)
    setSudoPassword(hasSavedPassword ? SAVED_PASSWORD_MASK : '')
  }, [hasSavedPassword])

  const submit = () =>
    onSubmit(
      {
        rootAccessMethod,
        sudoUser,
        // An untouched mask selects the saved password for the chosen method.
        sudoPassword: usesSavedPassword ? '' : sudoPassword
      },
      usesSavedPassword
    )

  const startPasswordReplacement = () => {
    if (!usesSavedPassword) return
    setUsesSavedPassword(false)
    setSudoPassword('')
  }

  return (
    <div className="modal-backdrop">
      <div className="modal-card root-access-modal root-access-entry-modal">
        <div className="root-access-modal__header">
          <span className="root-access-modal__title">
            <MaterialIcon name="admin_panel_settings" aria-hidden="true" className="material-symbols-outlined" />
            <span>{containerSudo ? t.hostToolsSudoTitle : t.fileRootAccessTitle}</span>
          </span>
          <CloseButton className="root-access-modal__close" disabled={isSubmitting} onClick={onClose} />
        </div>

        <div className="root-access-modal__body">
          <fieldset className="ssh-fieldset root-access-fieldset">
            <legend>{t.general}</legend>
            <div className="root-access-description">
              {containerSudo ? t.hostToolsSudoDescription : t.fileRootAccessDescription}
            </div>

            <div className="root-access-meta">
              <span>{t.fileRootAccessLoginUser}</span>
              <strong>{defaultSshUser || '-'}</strong>
            </div>
          </fieldset>

          <fieldset className="ssh-fieldset root-access-fieldset" disabled={isSubmitting}>
            <legend>{t.auth}</legend>
            {!containerSudo && (
              <>
                <label className="file-action-field">
                  <span>{t.fileRootAccessMethod}</span>
                  <DropdownSelect
                    className="root-access-method-select"
                    disabled={isSubmitting}
                    value={rootAccessMethod}
                    options={[
                      { value: 'sudo', label: t.fileRootAccessMethodSudo },
                      { value: 'su', label: t.fileRootAccessMethodSu }
                    ]}
                    onChange={(value) => setRootAccessMethod(value as 'sudo' | 'su')}
                  />
                  <div className="file-action-hint root-access-method-hint">{t.fileRootAccessMethodHint}</div>
                </label>

                <label className="file-action-field">
                  <span>{t.fileRootAccessTargetUser}</span>
                  <Input
                    sizeVariant="embedded"
                    value={sudoUser}
                    onChange={(event) => setSudoUser(event.target.value)}
                    onKeyDown={(event) => {
                      if (event.key === 'Enter' && !isSubmitting) {
                        submit()
                      }
                    }}
                  />
                </label>
              </>
            )}

            <label className="file-action-field">
              <span>{t.fileRootAccessPassword}</span>
              <Input
                sizeVariant="embedded"
                autoFocus={!hasSavedPassword}
                readOnly={usesSavedPassword}
                type="password"
                value={sudoPassword}
                onFocus={startPasswordReplacement}
                onChange={(event) => setSudoPassword(event.target.value)}
                onKeyDown={(event) => {
                  if (event.key === 'Enter' && !isSubmitting) {
                    submit()
                  }
                }}
              />
            </label>
          </fieldset>

          <div className="root-access-note" role="note">
            <div className="root-access-note-title">{t.fileRootAccessPasswordHint}</div>
            <div className="root-access-note-body">
              {containerSudo ? t.hostToolsSudoPasswordHint : t.fileRootAccessPasswordHintDetail}
            </div>
          </div>
          {errorMessage ? (
            <InlineNotice tone="error" className="modal-error" role="alert">
              {errorMessage}
            </InlineNotice>
          ) : null}
        </div>

        <div className="form-actions root-access-modal__actions">
          <Button variant="secondary" disabled={isSubmitting} onClick={onClose} type="button">
            {t.cancel}
          </Button>
          <Button
            loading={isSubmitting}
            reserveLoadingSpace
            variant="primary"
            disabled={isSubmitting}
            onClick={submit}
            type="button"
          >
            <StableButtonLabel label={containerSudo ? t.hostToolsSudoTitle : t.fileRootAccessConfirm} />
          </Button>
        </div>
      </div>
    </div>
  )
}
