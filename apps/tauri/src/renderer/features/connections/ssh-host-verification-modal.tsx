import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { FormDialogBody } from '../../components/common/dialog/form-dialog-body'
import type { SshHostVerificationRequest } from '@fileterm/core'
import { CloseButton } from '../common/close-button'
import { StableButtonLabel } from '../common/stable-button-content'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'
import { isTemporarySshTab } from '../../hooks/workspace-tabs-utils'
import { sshInteractionConnectionLabel } from './ssh-interaction-labels'

export function SshHostVerificationModal({
  isSubmitting = false,
  request,
  onAcceptAndSave,
  onAcceptOnce,
  onReject
}: {
  isSubmitting?: boolean
  request: SshHostVerificationRequest
  onAcceptAndSave(): void
  onAcceptOnce(): void
  onReject(): void
}) {
  const rdp = request.protocol === 'rdp'
  const temporary = isTemporarySshTab(request.tabId)
  const fingerprintLabel = rdp ? t.desktopFingerprint : t.sshHostFingerprintLabel
  return (
    <div className="modal-backdrop">
      <div className="modal-card form-dialog ssh-interaction-modal ssh-host-verification-modal">
        <div className="modal-header">
          <span>{rdp ? t.rdpCertificatePromptTitle : t.sshHostVerificationTitle}</span>
          <CloseButton disabled={isSubmitting} onClick={onReject} />
        </div>
        <FormDialogBody>
          <fieldset className="ssh-fieldset ssh-verification-fieldset">
            <legend>{t.general}</legend>
            <div className="root-access-description">
              {rdp ? t.rdpCertificatePromptDescription : t.sshHostVerificationDescription}
            </div>

            <div className="root-access-meta">
              <span>{t.sshKeyboardInteractiveConnection}</span>
              <strong>{sshInteractionConnectionLabel(request.authenticationTarget, request.connectionName)}</strong>
            </div>

            <div className="root-access-meta">
              <span>{t.host}</span>
              <strong>{`${request.host}:${request.port}`}</strong>
            </div>
          </fieldset>

          {request.knownFingerprint ? (
            <InlineNotice tone="error" className="modal-error">
              {t.sshHostVerificationChanged}
            </InlineNotice>
          ) : null}

          <fieldset className="ssh-fieldset ssh-verification-fieldset">
            <legend>{fingerprintLabel}</legend>
            <div className="ssh-verification-box">
              <span>{fingerprintLabel}</span>
              <strong>{request.fingerprint}</strong>
            </div>

            {request.knownFingerprint ? (
              <div className="ssh-verification-box">
                <span>{t.sshHostKnownFingerprintLabel}</span>
                <strong>{request.knownFingerprint}</strong>
              </div>
            ) : null}
          </fieldset>
        </FormDialogBody>
        <div className="form-actions ssh-verification-actions">
          <Button variant="secondary" disabled={isSubmitting} onClick={onReject} type="button">
            {t.sshHostReject}
          </Button>
          <Button
            variant={temporary ? 'primary' : 'secondary'}
            disabled={isSubmitting}
            onClick={onAcceptOnce}
            type="button"
          >
            {t.sshHostAcceptOnce}
          </Button>
          {!temporary && (
            <Button
              loading={isSubmitting}
              reserveLoadingSpace
              variant="primary"
              disabled={isSubmitting}
              onClick={onAcceptAndSave}
              type="button"
            >
              <StableButtonLabel label={t.sshHostAcceptAndSave} />
            </Button>
          )}
        </div>
      </div>
    </div>
  )
}
