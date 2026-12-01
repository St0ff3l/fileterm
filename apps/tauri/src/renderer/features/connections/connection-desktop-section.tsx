import type { CreateProfileInput } from '@fileterm/core'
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
  return (
    <div className="ssh-grid">
      {rdp && (
        <>
          <label>
            {t.desktopUsername}
            <input
              autoComplete="off"
              value={form.username}
              onChange={(event) => setForm((prev) => ({ ...prev, username: event.target.value }))}
            />
          </label>
          <label>
            {t.desktopDomain}
            <input
              autoComplete="off"
              value={form.rdpDomain ?? ''}
              onChange={(event) => setForm((prev) => ({ ...prev, rdpDomain: event.target.value }))}
            />
          </label>
          <label className="span-2">
            {t.desktopRdpSecurity}
            <DropdownSelect
              value={form.rdpTlsOnly ? 'tls' : 'nla'}
              options={[
                { value: 'nla', label: 'NLA (CredSSP)' },
                { value: 'tls', label: 'TLS' }
              ]}
              onChange={(value) => setForm((prev) => ({ ...prev, rdpTlsOnly: value === 'tls' }))}
            />
          </label>
          <label className="span-2">
            {t.desktopFingerprint}
            <input
              spellCheck={false}
              autoComplete="off"
              value={form.rdpFingerprint ?? ''}
              onChange={(event) => setForm((prev) => ({ ...prev, rdpFingerprint: event.target.value }))}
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
        optional={!rdp}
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
