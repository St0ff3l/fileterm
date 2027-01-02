import { Input } from '../../components/common/input/input'
import type { CreateProfileInput } from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { t } from '../../i18n'
import { SelectionControl } from '../common/selection-control'
import { DropdownSelect } from '../common/dropdown-select'
import { ConnectionSecretField } from './connection-secret-field'
import type { ConnectionFormSetter } from './connection-modal-utils'

export function ConnectionDesktopSection({
  form,
  setForm,
  hasSavedPassword
}: {
  form: CreateProfileInput
  setForm: ConnectionFormSetter
  hasSavedPassword: boolean
}) {
  const rdp = form.type === 'rdp'
  if (rdp && form.rdpStandardSecurity) return <p className="ssh-field-hint">{t.rdpStandardHint}</p>
  return (
    <div className="ssh-grid">
      {rdp && (
        <>
          <label>
            {t.desktopUsername}
            <Input
              sizeVariant="embedded"
              autoComplete="off"
              value={form.username}
              onChange={(event) => setForm((prev) => ({ ...prev, username: event.target.value }))}
            />
          </label>
          <label>
            {t.desktopDomain}
            <Input
              sizeVariant="embedded"
              autoComplete="off"
              value={form.rdpDomain ?? ''}
              onChange={(event) => setForm((prev) => ({ ...prev, rdpDomain: event.target.value }))}
            />
          </label>
        </>
      )}
      <ConnectionSecretField
        fullWidth
        inline
        id="desktop-password"
        label={t.password}
        value={form.password}
        hasSavedValue={hasSavedPassword}
        canClear
        optional={!rdp || Boolean(form.rdpTlsOnly && form.rdpPromptForLogin)}
        onChange={(password) => setForm((prev) => ({ ...prev, password }))}
        onClear={() => setForm((prev) => ({ ...prev, password: null }))}
        onUndo={() => setForm((prev) => ({ ...prev, password: '' }))}
      />
      <label className="span-2">
        <SelectionControl
          type="checkbox"
          checked={Boolean(form.desktopClipboard)}
          onChange={(event) => setForm((prev) => ({ ...prev, desktopClipboard: event.target.checked }))}
        />
        {t.desktopClipboard}
      </label>
      <p className="span-2 ssh-field-hint">{rdp ? t.desktopRdpTrustHint : t.desktopVncTrustHint}</p>
    </div>
  )
}

export function ConnectionRdpAdvancedSection({
  form,
  setForm
}: {
  form: CreateProfileInput
  setForm: ConnectionFormSetter
}) {
  const mode = form.rdpStandardSecurity
    ? 'standard'
    : form.rdpTlsOnly
      ? form.rdpPromptForLogin
        ? 'tls-prompt'
        : 'tls'
      : form.rdpTlsOnly === false
        ? 'nla'
        : 'auto'
  return (
    <div className="ssh-form-page">
      <fieldset className="ssh-fieldset">
        <legend>{t.desktopRdpSecurity}</legend>
        <DropdownSelect
          ariaLabel={t.desktopRdpSecurity}
          value={mode}
          options={[
            { value: 'auto', label: t.desktopRdpSecurityAuto },
            { value: 'nla', label: 'NLA (CredSSP)' },
            { value: 'tls', label: 'TLS' },
            { value: 'tls-prompt', label: t.desktopRdpTlsPromptForLogin },
            { value: 'standard', label: t.rdpStandard, disabled: Boolean(form.rdpFingerprint) }
          ]}
          onChange={(value) =>
            setForm((prev) => ({
              ...prev,
              rdpStandardSecurity: value === 'standard' ? true : undefined,
              rdpTlsOnly: value === 'auto' || value === 'standard' ? undefined : value !== 'nla',
              rdpPromptForLogin: value === 'tls-prompt' ? true : undefined
            }))
          }
        />
        {mode === 'standard' && <p className="ssh-field-hint">{t.rdpStandardHint}</p>}
        {form.rdpFingerprint && <p className="ssh-field-hint">{t.rdpStandardPinConflict}</p>}
      </fieldset>
      {(mode !== 'standard' || form.rdpFingerprint) && (
        <fieldset className="ssh-fieldset ssh-verification-fieldset">
          <legend>{t.rdpCertificateSettings}</legend>
          {form.rdpFingerprint ? (
            <>
              <div className="ssh-verification-box">
                <span>{t.desktopFingerprint}</span>
                <strong>{form.rdpFingerprint}</strong>
              </div>
              <p className="ssh-field-hint">{t.rdpClearFingerprintHint}</p>
              <Button onClick={() => setForm((prev) => ({ ...prev, rdpFingerprint: '' }))}>
                {t.clearSavedFingerprint}
              </Button>
            </>
          ) : (
            <p className="ssh-field-hint">{t.desktopRdpTrustHint}</p>
          )}
        </fieldset>
      )}
    </div>
  )
}
