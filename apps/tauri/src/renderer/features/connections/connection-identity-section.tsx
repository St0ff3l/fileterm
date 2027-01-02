import { Input, Textarea } from '../../components/common/input/input'
import { useId } from 'react'
import type { ConnectionDeviceRole, CreateProfileInput } from '@fileterm/core'
import { normalizeConnectionHost } from '@fileterm/shared'
import { TagInput } from '../../components/common/tag-input/tag-input'
import { connectionDeviceRoleOptions } from '../../app/device-role'
import { t } from '../../i18n'
import { DropdownSelect } from '../common/dropdown-select'
import type { ConnectionFormSetter } from './connection-modal-utils'
import { SshConfigHostField } from './ssh-config-host-field'

export function ConnectionIdentitySection({
  form,
  groupOptions,
  tagSuggestions,
  setForm
}: {
  form: CreateProfileInput
  groupOptions: string[]
  tagSuggestions: string[]
  setForm: ConnectionFormSetter
}) {
  const tagsInputId = useId()
  const deviceRoleOptions = connectionDeviceRoleOptions()
  return (
    <fieldset className="ssh-fieldset">
      <legend>{t.general}</legend>
      <div className="ssh-grid ssh-grid-general">
        <label className="span-2">
          {t.name}:
          <Input
            sizeVariant="embedded"
            value={form.name}
            onChange={(event) => setForm((prev) => ({ ...prev, name: event.target.value }))}
          />
        </label>
        <div className="span-2 ssh-general-taxonomy-row">
          <label>
            {t.group}:
            <DropdownSelect
              diagnosticControl="group"
              value={form.group ?? ''}
              options={groupOptions.map((group) => ({ value: group, label: group }))}
              onChange={(value) => setForm((prev) => ({ ...prev, group: value }))}
            />
          </label>
          <label>
            {t.connectionDeviceRole}:
            <DropdownSelect
              diagnosticControl="device"
              ariaLabel={t.connectionDeviceRole}
              value={form.deviceRole ?? 'server'}
              options={deviceRoleOptions}
              onChange={(value) => setForm((prev) => ({ ...prev, deviceRole: value as ConnectionDeviceRole }))}
            />
          </label>
        </div>
        <div className="span-2 ssh-general-tags-row">
          <label className="ssh-general-tags-label" htmlFor={tagsInputId}>
            {t.connectionTags}:
          </label>
          <TagInput
            ariaLabel={t.connectionTags}
            id={tagsInputId}
            suggestions={tagSuggestions}
            value={form.tags ?? []}
            onChange={(tags) => setForm((prev) => ({ ...prev, tags }))}
          />
        </div>
        {form.type !== 'serial' &&
          form.type !== 'svn' &&
          (form.type === 'ssh' && form.authType === 'sshConfig' ? (
            <SshConfigHostField form={form} setForm={setForm} />
          ) : (
            <>
              <label className="span-2">
                {t.host}:
                <Input
                  sizeVariant="embedded"
                  placeholder="example.com / 192.168.1.10 / 2001:db8::10"
                  spellCheck={false}
                  value={form.host}
                  onBlur={(event) => {
                    const normalizedHost = normalizeConnectionHost(event.target.value)
                    if (normalizedHost !== event.target.value) {
                      setForm((prev) => ({ ...prev, host: normalizedHost }))
                    }
                  }}
                  onChange={(event) => setForm((prev) => ({ ...prev, host: event.target.value }))}
                />
              </label>
              <div className="span-2 ssh-field-hint">{t.hostInputHint}</div>
            </>
          ))}
      </div>
    </fieldset>
  )
}

export function ConnectionNoteField({ form, setForm }: { form: CreateProfileInput; setForm: ConnectionFormSetter }) {
  return (
    <div className="ssh-grid">
      <label className="full">
        {t.note}:
        <Textarea
          value={form.note ?? ''}
          onChange={(event) => setForm((prev) => ({ ...prev, note: event.target.value }))}
        />
      </label>
    </div>
  )
}
