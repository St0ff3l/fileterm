import type { ComponentProps } from 'react'
import type { ConfigInputRequest } from '@fileterm/core'
import { SensitiveInputDialog } from '../../components/common/sensitive-input-dialog/sensitive-input-dialog'
import { formatMessage, t } from '../../i18n'

type Props = Omit<ComponentProps<typeof SensitiveInputDialog>, 'request' | 'submitLabel'> & {
  request: ConfigInputRequest
}

export function ConfigInputPromptModal({ request, ...dialogProps }: Props) {
  const labels = {
    ipAddress: t.configInputIp,
    username: t.username,
    apiKey: t.configInputApiKey,
    token: t.configInputToken,
    password: t.password,
    secret: t.configInputSecret
  }

  const context = formatMessage(t.configInputPurpose, {
    service: request.service,
    position: request.position,
    total: request.total
  })
  const formats = { raw: '.env', json: 'JSON', text: t.configInputTextFormat }
  return (
    <SensitiveInputDialog
      {...dialogProps}
      submitLabel={request.position < request.total ? t.configInputContinue : undefined}
      request={{
        id: request.requestId,
        title: request.title ?? t.sensitiveInputTitle,
        purpose: request.purpose ? `${context} · ${request.purpose}` : context,
        target: request.root ? request.host + ' · root' : request.host,
        details: [
          { label: t.path, value: request.path },
          { label: t.configInputVariable, value: request.field },
          ...(request.format ? [{ label: t.configInputFormat, value: formats[request.format] }] : [])
        ],
        privacyHint: request.overwrite ? t.configInputOverwrite : t.configInputPrivacy,
        label: labels[request.fieldKind],
        plainText: request.fieldKind === 'ipAddress' || request.fieldKind === 'username'
      }}
    />
  )
}
