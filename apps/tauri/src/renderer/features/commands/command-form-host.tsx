import { useState } from 'react'
import type { CommandFolder, CommandTemplate, CommandTemplateInput } from '@fileterm/core'
import { Button } from '../../components/common/button/button'
import { InlineNotice } from '../../components/common/inline-notice/inline-notice'
import { t } from '../../i18n'
import { WorkspaceLoadingState } from '../common/workspace-loading-state'
import { CommandEditorModal, emptyCommandForm, toCommandTemplateInput } from './command-editor-modal'

type Props = {
  mode: 'create' | 'edit'
  commandId?: string | null
  templates: CommandTemplate[]
  folders: CommandFolder[]
  loaded: boolean
  initialValue?: CommandTemplateInput
  isSubmitting?: boolean
  standalone?: boolean
  closeOnSuccess?: boolean
  onClose(): void
  onSave(
    id: string | null,
    input: CommandTemplateInput,
    expected?: CommandTemplate
  ): Promise<boolean | void> | boolean | void
}

export function CommandFormHost(props: Props) {
  if (!props.loaded) return <WorkspaceLoadingState />
  return <LoadedCommandForm {...props} />
}

function LoadedCommandForm({
  mode,
  commandId,
  templates,
  folders,
  initialValue = emptyCommandForm,
  isSubmitting,
  standalone,
  closeOnSuccess = true,
  onClose,
  onSave
}: Props) {
  const [source] = useState(() => {
    const row = mode === 'edit' ? templates.find((item) => item.id === commandId) : undefined
    return row ? (JSON.parse(JSON.stringify(row)) as CommandTemplate) : null
  })
  if (mode === 'edit' && !source) {
    return (
      <div className="command-editor-page">
        <InlineNotice tone="error" role="alert">
          {t.commandTemplateUnavailable}
        </InlineNotice>
        <Button onClick={onClose}>{t.cancel}</Button>
      </div>
    )
  }
  return (
    <CommandEditorModal
      folders={folders}
      initialValue={source ? toCommandTemplateInput(source) : initialValue}
      mode={mode}
      isSubmitting={isSubmitting}
      standalone={standalone}
      onClose={onClose}
      onSubmit={async (input) => {
        const saved = await onSave(source?.id ?? null, input, source ?? undefined)
        if (saved !== false && closeOnSuccess) onClose()
        return saved
      }}
    />
  )
}
