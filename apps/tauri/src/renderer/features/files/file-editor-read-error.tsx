import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { t } from '../../i18n'
import { DropdownSelect } from '../common/dropdown-select'
import { EDITOR_ENCODINGS, getEditorEncodingLabel } from './file-editor-config'

export function FileEditorReadError({
  message,
  busy,
  retry
}: {
  message: string
  busy: boolean
  retry(encoding: string): void
}) {
  return (
    <InlineNotice tone="error" className="modal-error file-editor-error">
      <div role="alert">{message}</div>
      <DropdownSelect
        ariaLabel={t.fileEditorReloadEncoding}
        placeholder={t.fileEditorReloadEncoding}
        value=""
        disabled={busy}
        onChange={retry}
        options={[
          { value: '', label: t.fileEditorReloadEncoding, disabled: true },
          ...EDITOR_ENCODINGS.map(({ value }) => ({ value, label: getEditorEncodingLabel(value) }))
        ]}
      />
    </InlineNotice>
  )
}
